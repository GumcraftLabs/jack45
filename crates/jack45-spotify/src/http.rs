//! Transporte HTTP: autenticación, reintentos y traducción de errores.

use std::sync::Arc;
use std::time::Duration;

use jack45_auth::TokenSource;
use jack45_core::Error;
use jack45_core::error::AuthError;
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;

use crate::dto::{ErrorEnvelope, QuotaBody};

pub const API_BASE: &str = "https://api.spotify.com/v1";

/// Un 429 se reintenta solo si la espera es corta; si no, se informa.
const MAX_AUTO_RETRY_AFTER: Duration = Duration::from_secs(5);
const MAX_ATTEMPTS: u32 = 4;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone)]
pub struct Transport {
    http: reqwest::Client,
    base: String,
    tokens: Arc<dyn TokenSource>,
}

impl std::fmt::Debug for Transport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Transport")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

pub struct Request<'a> {
    pub method: Method,
    pub path: &'a str,
    pub query: Vec<(&'a str, String)>,
    pub body: Option<serde_json::Value>,
}

impl<'a> Request<'a> {
    pub fn get(path: &'a str) -> Self {
        Self {
            method: Method::GET,
            path,
            query: Vec::new(),
            body: None,
        }
    }

    pub fn new(method: Method, path: &'a str) -> Self {
        Self {
            method,
            ..Self::get(path)
        }
    }

    pub fn query(mut self, key: &'a str, value: impl ToString) -> Self {
        self.query.push((key, value.to_string()));
        self
    }

    pub fn json(mut self, body: serde_json::Value) -> Self {
        self.body = Some(body);
        self
    }
}

enum Outcome {
    Done(reqwest::Response),
    Retry(Duration),
}

impl Transport {
    pub fn new(
        http: reqwest::Client,
        base: impl Into<String>,
        tokens: Arc<dyn TokenSource>,
    ) -> Self {
        Self {
            http,
            base: base.into(),
            tokens,
        }
    }

    pub async fn json<T: DeserializeOwned>(&self, req: Request<'_>) -> Result<T, Error> {
        let bytes = self.send(req).await?;
        serde_json::from_slice(&bytes).map_err(|e| Error::InvalidData(e.to_string()))
    }

    /// JSON opcional: `None` si el servidor responde sin contenido
    /// (por ejemplo, `GET /me/player` sin reproducción activa).
    pub async fn json_opt<T: DeserializeOwned>(
        &self,
        req: Request<'_>,
    ) -> Result<Option<T>, Error> {
        let bytes = self.send(req).await?;
        if bytes.iter().all(u8::is_ascii_whitespace) {
            return Ok(None);
        }
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| Error::InvalidData(e.to_string()))
    }

    pub async fn empty(&self, req: Request<'_>) -> Result<(), Error> {
        self.send(req).await.map(drop)
    }

    async fn send(&self, req: Request<'_>) -> Result<Vec<u8>, Error> {
        let url = format!("{}{}", self.base, req.path);
        let mut token = self.tokens.access_token().await?;
        let mut refreshed = false;
        let mut attempt = 0;
        loop {
            attempt += 1;
            let mut builder = self
                .http
                .request(req.method.clone(), &url)
                .bearer_auth(&token)
                .timeout(REQUEST_TIMEOUT);
            if !req.query.is_empty() {
                builder = builder.query(&req.query);
            }
            builder = match &req.body {
                Some(body) => builder.json(body),
                // Algunos endpoints exigen Content-Length en PUT/POST sin cuerpo.
                None if req.method != Method::GET && req.method != Method::DELETE => {
                    builder.header(reqwest::header::CONTENT_LENGTH, "0")
                }
                None => builder,
            };
            let response = match builder.send().await {
                Ok(r) => r,
                Err(e) if attempt < MAX_ATTEMPTS && (e.is_timeout() || e.is_connect()) => {
                    tokio::time::sleep(backoff(attempt)).await;
                    continue;
                }
                Err(e) => return Err(Error::Network(e.without_url().to_string())),
            };
            if response.status() == StatusCode::UNAUTHORIZED {
                if refreshed {
                    return Err(AuthError::SessionExpired.into());
                }
                refreshed = true;
                token = self.tokens.refresh_after_rejection(&token).await?;
                continue;
            }
            match classify(response, attempt).await? {
                Outcome::Done(r) => {
                    return r
                        .bytes()
                        .await
                        .map(|b| b.to_vec())
                        .map_err(|e| Error::Network(e.without_url().to_string()));
                }
                Outcome::Retry(wait) => {
                    tracing::debug!(path = req.path, ?wait, attempt, "reintentando");
                    tokio::time::sleep(wait).await;
                }
            }
        }
    }
}

fn backoff(attempt: u32) -> Duration {
    Duration::from_millis(500 * 2u64.pow(attempt.saturating_sub(1).min(4)))
}

fn retry_after(response: &reqwest::Response) -> Duration {
    response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map_or(Duration::from_secs(1), Duration::from_secs)
}

async fn classify(response: reqwest::Response, attempt: u32) -> Result<Outcome, Error> {
    let status = response.status();
    if status.is_success() {
        return Ok(Outcome::Done(response));
    }
    if status == StatusCode::TOO_MANY_REQUESTS {
        let wait = retry_after(&response);
        let body = response.bytes().await.unwrap_or_default();
        let quota = serde_json::from_slice::<QuotaBody>(&body)
            .ok()
            .and_then(|b| b.reason)
            .or_else(|| {
                serde_json::from_slice::<ErrorEnvelope>(&body)
                    .ok()
                    .and_then(|e| e.error.reason)
            })
            .is_some_and(|r| r == "QUOTA_EXCEEDED");
        if quota {
            return Err(Error::QuotaExceeded { retry_after: wait });
        }
        if attempt < MAX_ATTEMPTS && wait <= MAX_AUTO_RETRY_AFTER {
            return Ok(Outcome::Retry(wait));
        }
        return Err(Error::RateLimited { retry_after: wait });
    }
    if status.is_server_error() {
        if attempt < MAX_ATTEMPTS && status != StatusCode::NOT_IMPLEMENTED {
            return Ok(Outcome::Retry(backoff(attempt)));
        }
        return Err(Error::Server {
            status: status.as_u16(),
        });
    }
    let body = response.bytes().await.unwrap_or_default();
    let err = serde_json::from_slice::<ErrorEnvelope>(&body)
        .ok()
        .map(|e| e.error);
    let reason = err.as_ref().and_then(|e| e.reason.as_deref());
    let message = err.as_ref().map(|e| e.message.clone()).unwrap_or_default();
    Err(match status {
        StatusCode::FORBIDDEN if reason == Some("PREMIUM_REQUIRED") => Error::PremiumRequired,
        StatusCode::FORBIDDEN => Error::PermissionDenied(message),
        StatusCode::NOT_FOUND if reason == Some("NO_ACTIVE_DEVICE") => Error::DeviceUnavailable,
        StatusCode::NOT_FOUND => Error::NotFound,
        _ => Error::InvalidData(format!("HTTP {}: {message}", status.as_u16())),
    })
}
