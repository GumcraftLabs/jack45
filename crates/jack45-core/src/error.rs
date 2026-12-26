//! Errores de dominio tipados.
//!
//! Las integraciones traducen sus fallos a [`Error`]. La interfaz convierte
//! cada categoría en un mensaje con la voz de Jack45; los detalles técnicos
//! quedan en los registros, nunca en pantalla.

use std::time::Duration;

/// Funcionalidad que la integración actual no permite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    PlaybackEngine,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AuthError {
    #[error("no hay sesión iniciada")]
    NotSignedIn,
    #[error("la sesión expiró y no se pudo renovar")]
    SessionExpired,
    #[error("el estado OAuth no coincide")]
    StateMismatch,
    #[error("la autorización fue rechazada: {0}")]
    Denied(String),
    #[error("respuesta OAuth no válida: {0}")]
    InvalidResponse(String),
    #[error("falta configurar el Client ID")]
    MissingClientId,
    #[error("se agotó el tiempo de espera de la autorización")]
    TimedOut,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlaybackError {
    #[error("el motor de reproducción no está configurado")]
    EngineNotConfigured,
    #[error("no se pudo iniciar el motor: {0}")]
    EngineStart(String),
    #[error("la versión del motor caducó")]
    EngineExpired,
    #[error("el motor se desconectó")]
    EngineDisconnected,
    #[error("el motor rechazó la orden: {0}")]
    Rejected(String),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("autenticación: {0}")]
    Authentication(#[from] AuthError),
    #[error("red: {0}")]
    Network(String),
    #[error("demasiadas peticiones; reintentar en {retry_after:?}")]
    RateLimited { retry_after: Duration },
    #[error("cuota de la API agotada; reintentar en {retry_after:?}")]
    QuotaExceeded { retry_after: Duration },
    #[error("reproducción: {0}")]
    Playback(#[from] PlaybackError),
    #[error("funcionalidad no disponible: {0:?}")]
    Unsupported(Feature),
    #[error("no hay un dispositivo disponible")]
    DeviceUnavailable,
    #[error("permiso denegado: {0}")]
    PermissionDenied(String),
    #[error("se requiere Spotify Premium")]
    PremiumRequired,
    #[error("no encontrado")]
    NotFound,
    #[error("error del servidor ({status})")]
    Server { status: u16 },
    #[error("almacenamiento: {0}")]
    Storage(String),
    #[error("respuesta inesperada: {0}")]
    InvalidData(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// Indica si conviene reintentar automáticamente más tarde.
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            Self::Network(_) | Self::RateLimited { .. } | Self::Server { .. }
        ) || matches!(self, Self::Playback(PlaybackError::EngineDisconnected))
    }
}
