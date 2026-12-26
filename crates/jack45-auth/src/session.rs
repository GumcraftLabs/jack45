//! Sesión de Spotify: entrega access tokens vigentes y renueva bajo demanda.
//!
//! Las renovaciones concurrentes se fusionan en una sola petición: todas las
//! tareas esperan el mismo futuro compartido. El mutex interno solo protege
//! datos y nunca se mantiene durante una espera asíncrona.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use futures::FutureExt;
use futures::future::{BoxFuture, Shared};
use jack45_core::Error;
use jack45_core::capabilities::Scopes;
use jack45_core::error::AuthError;

use crate::store::{KEY_SPOTIFY_REFRESH, SecretStore};
use crate::token::{OAuthClient, TokenSet};

/// Fuente de access tokens para el cliente de Web API.
pub trait TokenSource: Send + Sync {
    fn access_token(&self) -> BoxFuture<'_, Result<String, Error>>;
    /// Llamar tras un HTTP 401 con el token rechazado. Si otra tarea ya lo
    /// renovó, devuelve el nuevo sin pedir otro.
    fn refresh_after_rejection<'a>(
        &'a self,
        rejected: &'a str,
    ) -> BoxFuture<'a, Result<String, Error>>;
}

type RefreshFuture = Shared<BoxFuture<'static, Result<TokenSet, Error>>>;

#[derive(Default)]
struct Inner {
    tokens: Option<TokenSet>,
    refreshing: Option<RefreshFuture>,
}

pub struct Session {
    oauth: OAuthClient,
    store: Arc<dyn SecretStore>,
    inner: Mutex<Inner>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("client_id", &self.oauth.client_id())
            .finish_non_exhaustive()
    }
}

impl Session {
    /// Sesión recién autorizada. Guarda el refresh token en el almacén.
    pub async fn from_login(
        oauth: OAuthClient,
        store: Arc<dyn SecretStore>,
        tokens: TokenSet,
    ) -> Result<Self, Error> {
        persist(store.clone(), tokens.refresh_token.clone()).await?;
        Ok(Self {
            oauth,
            store,
            inner: Mutex::new(Inner {
                tokens: Some(tokens),
                refreshing: None,
            }),
        })
    }

    /// Restaura una sesión anterior a partir del refresh token guardado.
    /// El primer acceso renovará el access token.
    pub fn restore(oauth: OAuthClient, store: Arc<dyn SecretStore>, refresh_token: String) -> Self {
        let tokens = TokenSet {
            access_token: String::new(),
            refresh_token,
            expires_at: UNIX_EPOCH,
            scopes: Scopes::default(),
        };
        Self {
            oauth,
            store,
            inner: Mutex::new(Inner {
                tokens: Some(tokens),
                refreshing: None,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // Un pánico con el mutex tomado no deja datos a medias: se recupera.
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn scopes(&self) -> Scopes {
        self.lock()
            .tokens
            .as_ref()
            .map(|t| t.scopes.clone())
            .unwrap_or_default()
    }

    /// Cierra sesión: olvida los tokens y borra el refresh token guardado.
    pub async fn sign_out(&self) -> Result<(), Error> {
        {
            let mut inner = self.lock();
            inner.tokens = None;
            inner.refreshing = None;
        }
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || store.delete(KEY_SPOTIFY_REFRESH))
            .await
            .map_err(|e| Error::Storage(e.to_string()))?
            .map_err(|e| Error::Storage(e.to_string()))
    }

    fn start_refresh(&self, inner: &mut Inner, refresh_token: String) -> RefreshFuture {
        inner
            .refreshing
            .get_or_insert_with(|| {
                let oauth = self.oauth.clone();
                let store = self.store.clone();
                async move {
                    let tokens = oauth.refresh(&refresh_token).await?;
                    if tokens.refresh_token != refresh_token {
                        persist(store, tokens.refresh_token.clone()).await?;
                    }
                    Ok(tokens)
                }
                .boxed()
                .shared()
            })
            .clone()
    }

    async fn await_refresh(&self, fut: RefreshFuture) -> Result<String, Error> {
        let result = fut.clone().await;
        let mut inner = self.lock();
        if inner.refreshing.as_ref().is_some_and(|f| f.ptr_eq(&fut)) {
            inner.refreshing = None;
        }
        match result {
            Ok(tokens) => {
                let access = tokens.access_token.clone();
                inner.tokens = Some(tokens);
                Ok(access)
            }
            Err(Error::Authentication(AuthError::SessionExpired)) => {
                inner.tokens = None;
                Err(AuthError::SessionExpired.into())
            }
            Err(e) => Err(e),
        }
    }
}

async fn persist(store: Arc<dyn SecretStore>, refresh_token: String) -> Result<(), Error> {
    tokio::task::spawn_blocking(move || store.save(KEY_SPOTIFY_REFRESH, &refresh_token))
        .await
        .map_err(|e| Error::Storage(e.to_string()))?
        .map_err(|e| Error::Storage(e.to_string()))
}

impl TokenSource for Session {
    fn access_token(&self) -> BoxFuture<'_, Result<String, Error>> {
        async move {
            let fut = {
                let mut inner = self.lock();
                let refresh = match &inner.tokens {
                    None => return Err(AuthError::NotSignedIn.into()),
                    Some(t) if t.is_fresh(SystemTime::now()) => {
                        return Ok(t.access_token.clone());
                    }
                    Some(t) => t.refresh_token.clone(),
                };
                self.start_refresh(&mut inner, refresh)
            };
            self.await_refresh(fut).await
        }
        .boxed()
    }

    fn refresh_after_rejection<'a>(
        &'a self,
        rejected: &'a str,
    ) -> BoxFuture<'a, Result<String, Error>> {
        async move {
            let fut = {
                let mut inner = self.lock();
                let refresh = match &inner.tokens {
                    None => return Err(AuthError::NotSignedIn.into()),
                    Some(t) if t.access_token != rejected && !t.access_token.is_empty() => {
                        return Ok(t.access_token.clone());
                    }
                    Some(t) => t.refresh_token.clone(),
                };
                self.start_refresh(&mut inner, refresh)
            };
            self.await_refresh(fut).await
        }
        .boxed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::SessionOnlyStore;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Servidor de tokens falso: cuenta peticiones y responde tarde para
    /// provocar concurrencia.
    async fn fake_token_server(hits: Arc<AtomicUsize>, status: u16, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let (mut s, _) = listener.accept().await.unwrap();
                let hits = hits.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let _ = s.read(&mut buf).await;
                    hits.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    let resp = format!(
                        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = s.write_all(resp.as_bytes()).await;
                });
            }
        });
        format!("http://127.0.0.1:{port}/api/token")
    }

    fn session(url: String) -> (Session, Arc<SessionOnlyStore>) {
        let store = Arc::new(SessionOnlyStore::default());
        let oauth = OAuthClient::with_token_url(crate::http_client().unwrap(), "cid", url);
        (
            Session::restore(oauth, store.clone(), "old-refresh".into()),
            store,
        )
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_requests_share_one_refresh() {
        let hits = Arc::new(AtomicUsize::new(0));
        let url = fake_token_server(
            hits.clone(),
            200,
            r#"{"access_token":"new-access","token_type":"Bearer","expires_in":3600,"refresh_token":"new-refresh","scope":"user-library-read"}"#,
        )
        .await;
        let (session, store) = session(url);
        let session = Arc::new(session);
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let s = session.clone();
                tokio::spawn(async move { s.access_token().await })
            })
            .collect();
        for t in tasks {
            assert_eq!(t.await.unwrap().unwrap(), "new-access");
        }
        assert_eq!(hits.load(Ordering::SeqCst), 1, "una sola renovación");
        assert!(session.scopes().has("user-library-read"));
        assert_eq!(
            store.load(KEY_SPOTIFY_REFRESH).unwrap().as_deref(),
            Some("new-refresh")
        );
        // Token vigente: no se vuelve a pedir.
        assert_eq!(session.access_token().await.unwrap(), "new-access");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        // Un 401 con el token vigente fuerza otra renovación.
        session.refresh_after_rejection("new-access").await.unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        // Un 401 con un token ya reemplazado no renueva.
        session.refresh_after_rejection("stale").await.unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn revoked_refresh_token_ends_session() {
        let hits = Arc::new(AtomicUsize::new(0));
        let url = fake_token_server(
            hits,
            400,
            r#"{"error":"invalid_grant","error_description":"Refresh token revoked"}"#,
        )
        .await;
        let (session, _) = session(url);
        assert_eq!(
            session.access_token().await,
            Err(AuthError::SessionExpired.into())
        );
        assert_eq!(
            session.access_token().await,
            Err(AuthError::NotSignedIn.into())
        );
    }

    #[tokio::test]
    async fn sign_out_forgets_tokens() {
        let (session, store) = session("http://127.0.0.1:9/unused".into());
        store.save(KEY_SPOTIFY_REFRESH, "x").unwrap();
        session.sign_out().await.unwrap();
        assert_eq!(
            session.access_token().await,
            Err(AuthError::NotSignedIn.into())
        );
        assert_eq!(store.load(KEY_SPOTIFY_REFRESH).unwrap(), None);
    }
}
