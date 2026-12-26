//! Intercambio y renovación de tokens (cliente público, sin Client Secret).

use std::fmt;
use std::time::{Duration, SystemTime};

use jack45_core::Error;
use jack45_core::capabilities::Scopes;
use jack45_core::error::AuthError;
use serde::Deserialize;

pub const TOKEN_URL: &str = "https://accounts.spotify.com/api/token";

/// Margen para renovar antes de que el token expire.
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub struct TokenSet {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: SystemTime,
    pub scopes: Scopes,
}

impl fmt::Debug for TokenSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenSet")
            .field("access_token", &"<redacted>")
            .field("refresh_token", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .field("scopes", &self.scopes)
            .finish()
    }
}

impl TokenSet {
    pub fn is_fresh(&self, now: SystemTime) -> bool {
        now + EXPIRY_MARGIN < self.expires_at
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    expires_in: u64,
    #[serde(default)]
    scope: String,
}

#[derive(Deserialize)]
struct OAuthErrorBody {
    error: String,
    #[serde(default)]
    error_description: Option<String>,
}

/// Cliente del endpoint de tokens.
#[derive(Debug, Clone)]
pub struct OAuthClient {
    http: reqwest::Client,
    client_id: String,
    token_url: String,
}

impl OAuthClient {
    pub fn new(http: reqwest::Client, client_id: impl Into<String>) -> Self {
        Self::with_token_url(http, client_id, TOKEN_URL)
    }

    pub fn with_token_url(
        http: reqwest::Client,
        client_id: impl Into<String>,
        token_url: impl Into<String>,
    ) -> Self {
        Self {
            http,
            client_id: client_id.into(),
            token_url: token_url.into(),
        }
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    pub async fn exchange_code(
        &self,
        code: &str,
        verifier: &str,
        redirect_uri: &str,
    ) -> Result<TokenSet, Error> {
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", &self.client_id),
            ("code_verifier", verifier),
        ];
        self.request(&form, None).await
    }

    /// Renueva el token. Spotify puede devolver o no un refresh token
    /// nuevo; si no lo hace, se conserva el anterior.
    pub async fn refresh(&self, refresh_token: &str) -> Result<TokenSet, Error> {
        let form = [
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", &self.client_id),
        ];
        self.request(&form, Some(refresh_token)).await
    }

    async fn request(
        &self,
        form: &[(&str, &str)],
        previous_refresh: Option<&str>,
    ) -> Result<TokenSet, Error> {
        let response = self
            .http
            .post(&self.token_url)
            .form(form)
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .map_err(|e| Error::Network(e.without_url().to_string()))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|e| Error::Network(e.without_url().to_string()))?;
        if status.is_success() {
            let r: TokenResponse = serde_json::from_slice(&body)
                .map_err(|e| AuthError::InvalidResponse(e.to_string()))?;
            let refresh_token = r
                .refresh_token
                .or_else(|| previous_refresh.map(str::to_owned))
                .ok_or_else(|| AuthError::InvalidResponse("sin refresh token".into()))?;
            return Ok(TokenSet {
                access_token: r.access_token,
                refresh_token,
                expires_at: SystemTime::now() + Duration::from_secs(r.expires_in),
                scopes: Scopes::parse(&r.scope),
            });
        }
        if status.is_server_error() {
            return Err(Error::Server {
                status: status.as_u16(),
            });
        }
        let err: Option<OAuthErrorBody> = serde_json::from_slice(&body).ok();
        Err(match err {
            Some(e) if e.error == "invalid_grant" => AuthError::SessionExpired.into(),
            Some(e) => AuthError::Denied(e.error_description.unwrap_or(e.error)).into(),
            None => AuthError::InvalidResponse(format!("HTTP {}", status.as_u16())).into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use super::*;

    #[test]
    fn debug_never_prints_tokens() {
        let t = TokenSet {
            access_token: "secret-access".into(),
            refresh_token: "secret-refresh".into(),
            expires_at: UNIX_EPOCH,
            scopes: Scopes::default(),
        };
        let shown = format!("{t:?}");
        assert!(!shown.contains("secret-access"));
        assert!(!shown.contains("secret-refresh"));
    }

    #[test]
    fn freshness_respects_margin() {
        let now = SystemTime::now();
        let mut t = TokenSet {
            access_token: String::new(),
            refresh_token: String::new(),
            expires_at: now + Duration::from_secs(3600),
            scopes: Scopes::default(),
        };
        assert!(t.is_fresh(now));
        t.expires_at = now + Duration::from_secs(30);
        assert!(!t.is_fresh(now));
    }
}
