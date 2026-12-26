//! PKCE (RFC 7636) y construcción de la URL de autorización.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::Rng;
use sha2::{Digest, Sha256};
use url::Url;

pub const AUTHORIZE_URL: &str = "https://accounts.spotify.com/authorize";

/// Par verificador/desafío. El verificador nunca sale del proceso salvo en
/// el intercambio del código.
pub struct Pkce {
    verifier: String,
    challenge: String,
}

impl std::fmt::Debug for Pkce {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pkce")
            .field("challenge", &self.challenge)
            .finish_non_exhaustive()
    }
}

impl Pkce {
    pub fn generate() -> Self {
        // 64 bytes aleatorios → 86 caracteres base64url, dentro de 43..=128.
        let mut bytes = [0u8; 64];
        rand::rng().fill_bytes(&mut bytes);
        Self::from_verifier(URL_SAFE_NO_PAD.encode(bytes))
    }

    fn from_verifier(verifier: String) -> Self {
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        Self {
            verifier,
            challenge,
        }
    }

    pub fn verifier(&self) -> &str {
        &self.verifier
    }

    pub fn challenge(&self) -> &str {
        &self.challenge
    }
}

/// Valor `state` aleatorio para proteger el callback contra CSRF.
pub fn random_state() -> String {
    let mut bytes = [0u8; 24];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn authorize_url(
    client_id: &str,
    redirect_uri: &str,
    scopes: &[&str],
    pkce: &Pkce,
    state: &str,
) -> Url {
    let mut url = Url::parse(AUTHORIZE_URL).unwrap_or_else(|_| unreachable!());
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("code_challenge_method", "S256")
        .append_pair("code_challenge", pkce.challenge())
        .append_pair("state", state)
        .append_pair("scope", &scopes.join(" "));
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn challenge_is_base64url_sha256_without_padding() {
        // Valor esperado calculado aparte con Python:
        // base64.urlsafe_b64encode(hashlib.sha256(v).digest()).rstrip(b"=")
        let p = Pkce::from_verifier("dBjftJeZ4CVP-mJ92K1s-pY5f3P6uO6O1Zk0NSZ4pwQ".into());
        assert_eq!(p.challenge(), "CgQMrOzjlyDasaxkAGYo47OeJ34YKtgez5NcAXXcXYc");
    }

    #[test]
    fn generated_verifier_has_valid_length_and_charset() {
        for _ in 0..32 {
            let p = Pkce::generate();
            assert!((43..=128).contains(&p.verifier().len()));
            assert!(
                p.verifier()
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-._~".contains(c))
            );
            assert!(!p.challenge().contains('='));
        }
        assert_ne!(Pkce::generate().verifier(), Pkce::generate().verifier());
        assert_ne!(random_state(), random_state());
    }

    #[test]
    fn authorize_url_carries_every_parameter() {
        let p = Pkce::from_verifier("v".repeat(50));
        let url = authorize_url(
            "cid",
            "http://127.0.0.1:8898/callback",
            &["a", "b"],
            &p,
            "st",
        );
        let pairs: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(pairs["client_id"], "cid");
        assert_eq!(pairs["response_type"], "code");
        assert_eq!(pairs["redirect_uri"], "http://127.0.0.1:8898/callback");
        assert_eq!(pairs["code_challenge_method"], "S256");
        assert_eq!(pairs["code_challenge"], p.challenge());
        assert_eq!(pairs["state"], "st");
        assert_eq!(pairs["scope"], "a b");
        assert!(!url.as_str().contains(p.verifier()));
    }
}
