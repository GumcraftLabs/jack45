//! Direcciones de Spotify, con una puerta para pruebas locales.
//!
//! Solo en builds de depuración, `JACK45_DEV_API` y `JACK45_DEV_ACCOUNTS`
//! apuntan la app a un servidor de prueba en 127.0.0.1
//! (`scripts/mock_spotify.py`) para revisar pantallas sin una cuenta real.
//! En release esas variables no existen: la app siempre habla con Spotify.

/// Base de la Web API.
pub fn api_base() -> String {
    loopback_override("JACK45_DEV_API").unwrap_or_else(|| jack45_spotify::API_BASE.to_owned())
}

/// Endpoint de tokens de Accounts.
pub fn token_url() -> String {
    loopback_override("JACK45_DEV_ACCOUNTS")
        .map(|base| format!("{base}/api/token"))
        .unwrap_or_else(|| jack45_auth::token::TOKEN_URL.to_owned())
}

#[cfg(debug_assertions)]
fn loopback_override(var: &str) -> Option<String> {
    let v = std::env::var(var).ok()?;
    // Nunca otro equipo: el token de prueba no debe salir de este.
    v.starts_with("http://127.0.0.1:").then(|| {
        tracing::warn!("{var}: usando el servidor de prueba {v}");
        v.trim_end_matches('/').to_owned()
    })
}

#[cfg(not(debug_assertions))]
fn loopback_override(_: &str) -> Option<String> {
    None
}
