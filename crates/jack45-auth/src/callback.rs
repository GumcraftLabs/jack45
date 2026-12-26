//! Receptor temporal del callback OAuth en loopback.
//!
//! Solo escucha en `127.0.0.1`, acepta una única petición válida a la ruta
//! registrada y responde con texto plano. No sirve ninguna interfaz.

use std::time::Duration;

use jack45_core::error::AuthError;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use url::Url;

pub const CALLBACK_PATH: &str = "/callback";
const MAX_REQUEST: usize = 8 * 1024;

/// Lo que se lee en el navegador al volver de Spotify, en el idioma de la app.
#[derive(Debug, Clone, Copy)]
pub struct CallbackPage {
    pub done: &'static str,
    pub failed: &'static str,
}

#[derive(Debug)]
pub struct CallbackServer {
    listener: TcpListener,
    redirect_uri: String,
}

impl CallbackServer {
    /// Abre el receptor. Con `port = 0` el sistema elige un puerto libre;
    /// Spotify acepta cualquier puerto de loopback con PKCE mientras la
    /// ruta coincida con la URI registrada.
    pub async fn bind(port: u16) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port)).await?;
        let port = listener.local_addr()?.port();
        Ok(Self {
            listener,
            redirect_uri: format!("http://127.0.0.1:{port}{CALLBACK_PATH}"),
        })
    }

    pub fn redirect_uri(&self) -> &str {
        &self.redirect_uri
    }

    /// Espera el callback y devuelve el código de autorización.
    pub async fn wait_for_code(
        self,
        expected_state: &str,
        timeout: Duration,
        page: CallbackPage,
    ) -> Result<String, AuthError> {
        tokio::time::timeout(timeout, self.accept_loop(expected_state, page))
            .await
            .map_err(|_| AuthError::TimedOut)?
    }

    async fn accept_loop(
        self,
        expected_state: &str,
        page: CallbackPage,
    ) -> Result<String, AuthError> {
        loop {
            let Ok((stream, _)) = self.listener.accept().await else {
                continue;
            };
            match handle(stream, expected_state, page).await {
                Handled::Ignored => continue,
                Handled::Done(result) => return result,
            }
        }
    }
}

enum Handled {
    Ignored,
    Done(Result<String, AuthError>),
}

async fn handle(mut stream: TcpStream, expected_state: &str, page: CallbackPage) -> Handled {
    let Some(target) = read_request_target(&mut stream).await else {
        return Handled::Ignored;
    };
    let outcome = parse_callback(&target, expected_state);
    let (status, body) = match &outcome {
        None => ("404 Not Found", ""),
        Some(Ok(_)) => ("200 OK", page.done),
        Some(Err(_)) => ("400 Bad Request", page.failed),
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\n\
         Content-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
    match outcome {
        None => Handled::Ignored,
        Some(result) => Handled::Done(result),
    }
}

async fn read_request_target(stream: &mut TcpStream) -> Option<String> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    let read = async {
        while !buf.windows(4).any(|w| w == b"\r\n\r\n") && buf.len() < MAX_REQUEST {
            let n = stream.read(&mut chunk).await.ok()?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        Some(())
    };
    tokio::time::timeout(Duration::from_secs(5), read)
        .await
        .ok()??;
    let head = String::from_utf8_lossy(&buf);
    let mut parts = head.lines().next()?.split_whitespace();
    match (parts.next(), parts.next()) {
        (Some("GET"), Some(target)) => Some(target.to_owned()),
        _ => None,
    }
}

/// `None` si la petición no es para la ruta del callback.
fn parse_callback(target: &str, expected_state: &str) -> Option<Result<String, AuthError>> {
    let url = Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    if url.path() != CALLBACK_PATH {
        return None;
    }
    let mut code = None;
    let mut state = None;
    let mut error = None;
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "code" => code = Some(v.into_owned()),
            "state" => state = Some(v.into_owned()),
            "error" => error = Some(v.into_owned()),
            _ => {}
        }
    }
    if state.as_deref() != Some(expected_state) {
        return Some(Err(AuthError::StateMismatch));
    }
    Some(match (code, error) {
        (_, Some(e)) => Err(AuthError::Denied(e)),
        (Some(c), None) if !c.is_empty() => Ok(c),
        _ => Err(AuthError::InvalidResponse("callback sin código".into())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_and_invalid_callbacks() {
        assert_eq!(
            parse_callback("/callback?code=abc&state=s1", "s1"),
            Some(Ok("abc".into()))
        );
        assert_eq!(
            parse_callback("/callback?code=abc&state=evil", "s1"),
            Some(Err(AuthError::StateMismatch))
        );
        assert_eq!(
            parse_callback("/callback?error=access_denied&state=s1", "s1"),
            Some(Err(AuthError::Denied("access_denied".into())))
        );
        assert!(matches!(
            parse_callback("/callback?state=s1", "s1"),
            Some(Err(AuthError::InvalidResponse(_)))
        ));
        assert_eq!(parse_callback("/favicon.ico", "s1"), None);
    }

    const PAGE: CallbackPage = CallbackPage {
        done: "listo",
        failed: "no",
    };

    async fn get(port: u16, target: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        s.write_all(format!("GET {target} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes())
            .await
            .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    }

    #[tokio::test]
    async fn serves_one_callback_over_loopback() {
        let server = CallbackServer::bind(0).await.unwrap();
        let port: u16 = server
            .redirect_uri()
            .trim_start_matches("http://127.0.0.1:")
            .trim_end_matches(CALLBACK_PATH)
            .parse()
            .unwrap();
        let wait = tokio::spawn(async move {
            server
                .wait_for_code("st", Duration::from_secs(5), PAGE)
                .await
        });
        let noise = get(port, "/favicon.ico").await;
        assert!(noise.starts_with("HTTP/1.1 404"));
        let ok = get(port, "/callback?code=the-code&state=st").await;
        assert!(ok.starts_with("HTTP/1.1 200"));
        assert!(ok.ends_with("\r\n\r\nlisto"));
        assert_eq!(wait.await.unwrap(), Ok("the-code".into()));
    }

    #[tokio::test]
    async fn times_out_without_callback() {
        let server = CallbackServer::bind(0).await.unwrap();
        let r = server
            .wait_for_code("st", Duration::from_millis(50), PAGE)
            .await;
        assert_eq!(r, Err(AuthError::TimedOut));
    }
}
