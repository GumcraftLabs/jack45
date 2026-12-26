//! Textos de la interfaz con la voz de Jack45: frases cortas, de tú, sin
//! signos de más ni jerga técnica. Los detalles técnicos van a los logs.

use jack45_core::Error;
use jack45_core::error::{AuthError, PlaybackError};

pub const TAGLINE: &str = "Tu música, sin peso.";
pub const DESCRIPTOR: &str = "Cliente de escritorio para Spotify";
pub const DISCLAIMER: &str = "Jack45 es independiente y no está afiliado a Spotify.";
pub const WELCOME: &str = "Hola. Pon algo bueno.";
pub const LOADING: &str = "Un momento. Ya suena.";
pub const EMPTY_LIST: &str = "Aún no hay nada. Busca una canción y empezamos.";
pub const EMPTY_QUEUE: &str = "La cola está vacía. Agrega algo y sigue sonando.";
pub const NOTHING_PLAYING: &str = "Nada suena todavía.";
pub const NO_RESULTS: &str = "No encontramos nada con eso. Prueba otras palabras.";
pub const OPEN_IN_SPOTIFY: &str = "Abrir en Spotify";
pub const PAIRING: &str = "Abre Spotify en tu teléfono o computador, en la misma red, y elige «Jack45» en la lista de dispositivos. Solo hace falta una vez.";
pub const ENGINE_SETUP: &str = "Para escuchar en este equipo, Jack45 usa Spotify Soloist, el reproductor oficial sin interfaz de Spotify. Descárgalo desde Spotify y genera tu API key personal.";
pub const REMOTE_ONLY: &str =
    "Sin Soloist, Jack45 controla la música que suena en tus otros dispositivos.";
pub const SESSION_ONLY: &str =
    "El llavero del sistema no está disponible. Tu sesión durará hasta que cierres Jack45.";

pub fn error_message(e: &Error) -> &'static str {
    match e {
        Error::Network(_) => "Se cortó la conexión. Tu cola sigue aquí.",
        Error::RateLimited { .. } => "Spotify pidió una pausa. Vuelvo a intentar en un momento.",
        Error::QuotaExceeded { .. } => {
            "Se agotó la cuota de Spotify por ahora. Inténtalo más tarde."
        }
        Error::PremiumRequired => "Para reproducir necesitas Spotify Premium.",
        Error::DeviceUnavailable => {
            "No hay un dispositivo activo. Elige Jack45 o abre Spotify en otro equipo."
        }
        Error::PermissionDenied(_) => "Spotify no dio permiso para esto.",
        Error::NotFound => "No encontramos ese contenido.",
        Error::Server { .. } => "Spotify no responde bien ahora. Vuelve a intentar en un rato.",
        Error::Unsupported(_) => "Esto no está disponible con tu configuración.",
        Error::Storage(_) => "No se pudo guardar en este equipo.",
        Error::InvalidData(_) => "Spotify respondió algo inesperado.",
        Error::Authentication(a) => match a {
            AuthError::NotSignedIn | AuthError::SessionExpired => {
                "Tu sesión terminó. Conecta otra vez con Spotify."
            }
            AuthError::Denied(_) => "No se autorizó la conexión.",
            AuthError::TimedOut => "La autorización tardó demasiado. Inténtalo otra vez.",
            AuthError::MissingClientId => "Falta el Client ID de tu app de Spotify.",
            AuthError::StateMismatch | AuthError::InvalidResponse(_) => {
                "La autorización no se pudo validar. Inténtalo otra vez."
            }
        },
        Error::Playback(p) => match p {
            PlaybackError::EngineNotConfigured => {
                "Configura Spotify Soloist para escuchar en este equipo."
            }
            PlaybackError::EngineStart(_) => "No se pudo iniciar Spotify Soloist.",
            PlaybackError::EngineExpired => {
                "Tu Spotify Soloist caducó. Descarga la versión nueva desde Spotify."
            }
            PlaybackError::EngineDisconnected => {
                "Se cortó la conexión con el reproductor. Tu cola sigue aquí."
            }
            PlaybackError::Rejected(_) => "El reproductor no aceptó esa acción.",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_follow_brand_voice() {
        let samples = [
            Error::Network("x".into()),
            Error::PremiumRequired,
            Error::Server { status: 503 },
            Error::Authentication(AuthError::SessionExpired),
            Error::Playback(PlaybackError::EngineExpired),
        ];
        for e in samples {
            let m = error_message(&e);
            assert!(!m.contains('!') && !m.contains('¡'), "{m}");
            assert!(!m.contains("Error") && !m.contains("503"), "{m}");
            assert!(m.ends_with('.'), "{m}");
        }
        assert_eq!(
            error_message(&Error::Network("timeout".into())),
            "Se cortó la conexión. Tu cola sigue aquí."
        );
        assert_eq!(
            error_message(&Error::PremiumRequired),
            "Para reproducir necesitas Spotify Premium."
        );
    }
}
