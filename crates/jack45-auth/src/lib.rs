//! Autenticación de Jack45 con Spotify: OAuth 2.0 Authorization Code + PKCE.
//!
//! Jack45 es un cliente público: no contiene Client Secret. El Client ID lo
//! aporta cada persona desde su propia app de Spotify for Developers.

pub mod callback;
pub mod pkce;
pub mod session;
pub mod store;
pub mod token;

use std::time::Duration;

use jack45_core::Error;
use jack45_core::error::AuthError;
use url::Url;

pub use callback::{CallbackPage, CallbackServer};
pub use pkce::Pkce;
pub use session::{Session, TokenSource};
pub use store::{KeyringStore, SecretStore, SessionOnlyStore, StoreError};
pub use token::{OAuthClient, TokenSet};

/// Cliente HTTP compartido por OAuth y Web API (TLS con rustls y
/// aws-lc-rs, con intercambio de claves post-cuántico; sin OpenSSL).
pub fn http_client() -> Result<reqwest::Client, Error> {
    reqwest::Client::builder()
        .user_agent(concat!("Jack45/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .pool_idle_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| Error::Network(e.to_string()))
}

/// Puerto por defecto del callback. La URI que se registra en Spotify for
/// Developers es `http://127.0.0.1:8898/callback`.
pub const DEFAULT_CALLBACK_PORT: u16 = 8898;

/// Autorización en curso: URL para el navegador y receptor del callback.
#[derive(Debug)]
pub struct PendingLogin {
    pub authorize_url: Url,
    server: CallbackServer,
    pkce: Pkce,
    state: String,
}

impl PendingLogin {
    pub async fn begin(client_id: &str, port: u16, scopes: &[&str]) -> Result<Self, Error> {
        if client_id.trim().is_empty() {
            return Err(AuthError::MissingClientId.into());
        }
        let server = CallbackServer::bind(port)
            .await
            .map_err(|e| Error::Network(format!("no se pudo abrir el puerto del callback: {e}")))?;
        let pkce = Pkce::generate();
        let state = pkce::random_state();
        let authorize_url =
            pkce::authorize_url(client_id, server.redirect_uri(), scopes, &pkce, &state);
        Ok(Self {
            authorize_url,
            server,
            pkce,
            state,
        })
    }

    /// Espera el callback, valida `state` e intercambia el código.
    pub async fn complete(
        self,
        oauth: &OAuthClient,
        timeout: Duration,
        page: CallbackPage,
    ) -> Result<TokenSet, Error> {
        let redirect_uri = self.server.redirect_uri().to_owned();
        let code = self
            .server
            .wait_for_code(&self.state, timeout, page)
            .await?;
        oauth
            .exchange_code(&code, self.pkce.verifier(), &redirect_uri)
            .await
    }
}
