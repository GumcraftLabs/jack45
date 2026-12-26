//! Textos de la interfaz con la voz de Jack45: frases cortas, de tú, sin
//! signos de más ni jerga técnica. Los detalles técnicos van a los logs, que
//! siempre están en español.
//!
//! Cada idioma es un archivo con un `Texts` completo: si le falta un texto, no
//! compila. Para agregar uno, copia `en.rs`, tradúcelo y súmalo a `Lang`.

mod en;
mod es;

use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};

use jack45_core::Error;
use jack45_core::error::{AuthError, PlaybackError};

/// Idioma de la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Lang {
    Es,
    En,
}

impl Lang {
    pub const ALL: [Self; 2] = [Self::Es, Self::En];

    /// Su nombre en su propio idioma, para el selector.
    pub fn name(self) -> &'static str {
        match self {
            Self::Es => "Español",
            Self::En => "English",
        }
    }

    /// El idioma para una etiqueta del sistema, como `es-CL`. Para los que
    /// Jack45 no tiene, inglés.
    pub fn from_tag(tag: &str) -> Self {
        let language = tag.split(['-', '_', '.', '@']).next().unwrap_or_default();
        if language.eq_ignore_ascii_case("es") {
            Self::Es
        } else {
            Self::En
        }
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Self::Es => &es::TEXTS,
            Self::En => &en::TEXTS,
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(Lang::Es as u8);

pub fn set_lang(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == Lang::En as u8 {
        Lang::En
    } else {
        Lang::Es
    }
}

/// Los textos del idioma activo.
pub fn t() -> &'static Texts {
    lang().texts()
}

/// Texto fijo.
type S = &'static str;
/// Texto con un dato.
type With = fn(&dyn Display) -> String;
/// Texto con dos datos.
type WithTwo = fn(&dyn Display, &dyn Display) -> String;

#[derive(Debug)]
pub struct Texts {
    pub common: Common,
    pub errors: Errors,
    pub setup: Setup,
    pub settings: Settings,
    pub uninstall: Uninstall,
    pub legal: Legal,
    pub library: Library,
    pub player: Player,
    pub menu: Menu,
    pub devices: Devices,
    pub dj: Dj,
    pub notices: Notices,
    pub install: Install,
}

/// Lo que se repite en varias pantallas.
#[derive(Debug)]
pub struct Common {
    pub tagline: S,
    pub descriptor: S,
    pub disclaimer: S,
    pub loading: S,
    pub empty_list: S,
    pub open_in_spotify: S,
    pub session_only: S,
    pub needs_premium: S,
    pub connect: S,
    pub connecting: S,
    pub connected_as: With,
    pub copy_link: S,
    pub save_key: S,
    pub cancel: S,
    pub close: S,
    pub retry: S,
    pub search: S,
    pub settings: S,
    pub play: S,
    pub shuffle: S,
}

#[derive(Debug)]
pub struct Errors {
    pub network: S,
    pub rate_limited: S,
    pub quota: S,
    pub no_device: S,
    pub permission: S,
    pub not_found: S,
    pub server: S,
    pub unsupported: S,
    pub storage: S,
    pub invalid_data: S,
    pub session_ended: S,
    pub denied: S,
    pub timed_out: S,
    pub no_client_id: S,
    pub not_validated: S,
    pub engine_not_configured: S,
    pub engine_start: S,
    pub engine_expired: S,
    pub engine_disconnected: S,
    pub engine_rejected: S,
}

/// Asistente de instalación.
#[derive(Debug)]
pub struct Setup {
    pub window: S,
    pub step: WithTwo,
    pub back: S,
    pub next: S,

    pub welcome: S,
    pub welcome_body: S,
    pub welcome_steps: [S; 5],
    pub start: S,

    pub app: S,
    pub app_body: S,
    pub app_open: S,
    pub app_open_link: S,
    pub app_create: S,
    pub app_redirect: S,
    pub app_copy: S,
    pub app_save: S,
    pub app_no_secret: S,

    pub id: S,
    pub id_where: S,
    pub id_hint: S,
    pub id_invalid: S,

    pub connect: S,
    pub connect_other: S,
    pub connect_later_body: S,
    pub connected: S,
    pub connected_before: S,
    pub session_saved: S,
    pub connect_body: S,
    pub connect_later: S,

    pub playback: S,
    pub remote: S,
    pub remote_body: S,
    pub change_later: S,
    pub here: S,
    pub soloist_body: S,
    pub soloist_download: S,
    pub soloist_link: S,
    pub soloist_where: S,
    pub soloist_program: S,
    pub soloist_path: S,
    pub soloist_pick: S,
    /// Título de la ventana del sistema para elegir el archivo.
    pub soloist_pick_title: S,
    pub soloist_missing: S,
    pub key_later: S,
    pub key_body: S,
    pub key_label: S,
    pub key_hint: S,
    pub key_saved: S,
    pub device_name: S,
    pub pairing: S,

    pub shortcut: S,
    pub shortcut_body: S,
    pub shortcut_desktop: S,
    pub shortcut_start_menu: S,
    pub shortcut_app_menu: S,
    pub config_already_saved: S,
    pub finish: S,
    pub install: S,
    pub installing: S,
    pub interrupted: S,
    pub failed: With,

    pub done: S,
    pub done_body: S,
    pub done_shortcut: With,
    pub done_program: With,
    pub done_config: With,
    pub done_keyring: S,
    pub config_saved: S,
    pub launch: S,
    pub launch_failed: With,
}

/// Bienvenida sin asistente y Ajustes.
#[derive(Debug)]
pub struct Settings {
    pub first_time: S,
    pub first_app: S,
    pub first_redirect: With,
    pub first_id: S,
    pub first_link: S,
    pub client_id_hint: S,

    pub account: S,
    pub sign_out: S,
    pub sign_out_note: S,
    pub revoke: S,

    pub playback: S,
    pub here: S,
    pub remote: S,
    pub remote_body: S,
    pub soloist_body: S,
    pub soloist_page: S,
    pub managed: S,
    pub external: S,
    pub binary: S,
    pub binary_hint: S,
    pub device_name: S,
    pub key: S,
    pub key_saved: S,
    pub key_hint: S,
    pub key_note: S,
    pub ws: S,
    pub ws_hint: S,
    pub ws_note: S,
    pub soloist_expires: S,
    pub save: S,

    pub appearance: S,
    pub language: S,
    pub light_theme: S,
    pub show_queue: S,
    pub reduce_motion: S,
    pub covers: WithTwo,

    pub shortcuts: S,
    /// Teclas y lo que hacen.
    pub shortcut_list: [(S, S); 10],
    pub media_keys: S,
    pub media_keys_anywhere: S,
    pub media_keys_focused: S,

    pub about: S,
    pub no_telemetry: S,
    pub made_with_ai: S,
    pub license: S,
    pub licenses: S,

    pub uninstall: S,
    pub uninstall_body: S,
}

#[derive(Debug)]
pub struct Uninstall {
    /// Título de la ventana y del botón que la abre.
    pub title: S,
    pub body: S,
    pub data: S,
    pub data_note: S,
    pub action: S,
    pub done: S,
    pub almost: S,
    pub revoke: S,
    pub data_kept: S,
    pub on_close: S,
    pub keyring_failed: S,
    pub open_failed: S,
    pub interrupted: With,
}

#[derive(Debug)]
pub struct Legal {
    pub title: S,
    pub body: S,
    pub terms: S,
    pub privacy: S,
    pub accept_terms: S,
    pub accept_privacy: S,
    pub accept: S,
    pub close: S,
    /// Encabezado del archivo de licencias, con la versión.
    pub licenses: With,
}

/// Navegación, inicio, búsqueda y biblioteca.
#[derive(Debug)]
pub struct Library {
    pub welcome: S,
    pub home: S,
    pub library: S,
    pub your_library: S,
    pub now_playing: S,
    pub go_back: S,
    pub liked: S,
    pub your_playlists: S,
    pub recent: S,
    pub top: S,
    pub search_hint: S,
    pub no_results: S,
    pub all: S,
    pub songs: S,
    pub albums: S,
    pub singles: S,
    pub artists: S,
    pub playlists: S,
    pub podcasts: S,
    pub episodes: S,
    pub album: S,
    pub artist: S,
    pub playlist: S,
    pub podcast: S,
    /// «1 canción», «8 canciones».
    pub song_count: fn(usize) -> String,
    /// Elementos de una playlist, que pueden ser canciones o episodios.
    pub item_count: fn(usize) -> String,
    pub save: S,
    pub remove: S,
    pub saved: S,
    pub removed: S,
}

/// Barra de reproducción, mini reproductor y cola.
#[derive(Debug)]
pub struct Player {
    pub nothing: S,
    pub pause: S,
    pub previous: S,
    pub next: S,
    pub repeat: S,
    pub repeat_all: S,
    pub repeat_one: S,
    pub no_device: S,
    pub this_device: With,
    pub mini: S,
    pub leave_mini: S,
    pub queue: S,
    pub up_next: S,
    pub hide_queue: S,
    pub empty_queue: S,
    pub from_queue: S,
    pub suggested: S,
    pub queue_note: S,
}

/// Menú contextual.
#[derive(Debug)]
pub struct Menu {
    pub more: S,
    pub pick_playlist: S,
    pub no_playlists: S,
    pub add_to_queue: S,
    pub add_to_playlist: S,
    pub remove_from_playlist: S,
    pub go_to_album: S,
    pub added_to_queue: S,
    pub added_to_playlist: S,
}

#[derive(Debug)]
pub struct Devices {
    pub title: S,
    pub this_device: With,
    pub pairing: S,
    pub starting: S,
    pub playing: S,
    pub ready: S,
    pub listen_here: S,
    pub missing_ws: S,
    pub missing_binary: S,
    pub missing_key: S,
    pub others: S,
    pub refresh: S,
    pub none: S,
    pub active: With,
    pub choose: S,
}

#[derive(Debug)]
pub struct Dj {
    pub about: S,
    pub start: S,
    pub saved_session: With,
    pub not_enough: S,
    pub another: S,
    pub stop: S,
    pub stop_note: S,
    pub next_set: WithTwo,
    pub ran_out: S,
    pub ran_out_notice: S,
    pub last_session: S,
    pub last_session_note: S,

    pub top: S,
    pub forgotten: S,
    pub recently_saved: S,
    pub new_releases: S,
    pub playlist: S,

    /// Saludo antes de la frase del primer set.
    pub hello: With,
    pub intro_top: S,
    pub intro_forgotten: S,
    pub intro_recently_saved: S,
    pub intro_new_releases: fn(&[String]) -> String,
    pub intro_playlist: With,
}

/// Avisos breves, y lo que se lee en el navegador al volver de Spotify.
#[derive(Debug)]
pub struct Notices {
    pub key_in_keyring: S,
    pub key_for_session: S,
    pub settings_saved: S,
    pub local_address: S,
    pub licenses_failed: S,
    pub login_done: S,
    pub login_failed: S,
}

/// Problemas al instalar o desinstalar. Los que empiezan con minúscula van
/// dentro de otra frase (`Setup::failed`).
#[derive(Debug)]
pub struct Install {
    pub no_home: S,
    pub no_windows: S,
    pub no_source: With,
    pub bad_path: With,
    pub create: WithTwo,
    pub write: WithTwo,
    pub open: WithTwo,
    pub copy: With,
    pub executable: With,
    pub replace: With,
    pub icon: S,
    pub shortcut: With,
    pub no_macos: S,
    pub allow_launching: S,
    pub not_registered: S,
    pub delete: WithTwo,
    pub delete_later: WithTwo,
    pub unregister: With,
}

/// Lo que se muestra ante un error.
pub fn error_message(e: &Error) -> &'static str {
    error_in(t(), e)
}

fn error_in(t: &'static Texts, e: &Error) -> &'static str {
    let m = &t.errors;
    match e {
        Error::Network(_) => m.network,
        Error::RateLimited { .. } => m.rate_limited,
        Error::QuotaExceeded { .. } => m.quota,
        Error::PremiumRequired => t.common.needs_premium,
        Error::DeviceUnavailable => m.no_device,
        Error::PermissionDenied(_) => m.permission,
        Error::NotFound => m.not_found,
        Error::Server { .. } => m.server,
        Error::Unsupported(_) => m.unsupported,
        Error::Storage(_) => m.storage,
        Error::InvalidData(_) => m.invalid_data,
        Error::Authentication(a) => match a {
            AuthError::NotSignedIn | AuthError::SessionExpired => m.session_ended,
            AuthError::Denied(_) => m.denied,
            AuthError::TimedOut => m.timed_out,
            AuthError::MissingClientId => m.no_client_id,
            AuthError::StateMismatch | AuthError::InvalidResponse(_) => m.not_validated,
        },
        Error::Playback(p) => match p {
            PlaybackError::EngineNotConfigured => m.engine_not_configured,
            PlaybackError::EngineStart(_) => m.engine_start,
            PlaybackError::EngineExpired => m.engine_expired,
            PlaybackError::EngineDisconnected => m.engine_disconnected,
            PlaybackError::Rejected(_) => m.engine_rejected,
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
        for lang in Lang::ALL {
            for e in &samples {
                let m = error_in(lang.texts(), e);
                assert!(!m.contains("Error") && !m.contains("503"), "{m}");
                assert!(m.ends_with('.'), "{m}");
            }
        }
        assert_eq!(
            error_in(Lang::Es.texts(), &Error::Network("timeout".into())),
            "Se cortó la conexión. Tu cola sigue aquí."
        );
        assert_eq!(
            error_in(Lang::En.texts(), &Error::PremiumRequired),
            "You need Spotify Premium to play music."
        );
    }

    /// Los textos fijos de un idioma, tal como están escritos en su archivo.
    fn literals(source: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = source;
        while let Some(start) = rest.find('"') {
            let body = &rest[start + 1..];
            let mut end = 0;
            let bytes = body.as_bytes();
            while bytes[end] != b'"' {
                end += if bytes[end] == b'\\' { 2 } else { 1 };
            }
            out.push(&body[..end]);
            rest = &body[end + 1..];
        }
        out
    }

    #[test]
    fn every_language_follows_the_brand_and_none_is_mixed() {
        let (es, en) = (
            literals(include_str!("es.rs")),
            literals(include_str!("en.rs")),
        );
        assert!(
            es.len() > 250 && en.len() > 250,
            "{} {}",
            es.len(),
            en.len()
        );
        for s in es.iter().chain(&en) {
            assert!(!s.is_empty() && !s.contains(['!', '¡']), "«{s}»");
        }
        for s in &en {
            assert!(
                !s.contains(['á', 'é', 'í', 'ó', 'ú', 'ñ', '¿', '«', '»']),
                "quedó en español: «{s}»"
            );
        }
    }

    #[test]
    fn counts_and_lists_read_well() {
        for (lang, one, many, list) in [
            (Lang::Es, "1 canción", "8 canciones", "Uno, Dos y Tres"),
            (Lang::En, "1 song", "8 songs", "Uno, Dos, and Tres"),
        ] {
            let t = lang.texts();
            assert_eq!((t.library.song_count)(1), one);
            assert_eq!((t.library.song_count)(8), many);
            let names = ["Uno", "Dos", "Tres"].map(String::from);
            let intro = (t.dj.intro_new_releases)(&names);
            assert!(intro.contains(list), "{intro}");
        }
        let two = ["Uno", "Dos"].map(String::from);
        assert!((en::TEXTS.dj.intro_new_releases)(&two).contains("Uno and Dos"));
    }

    #[test]
    fn system_tags_choose_a_language() {
        for tag in ["es", "es-CL", "es_ES.UTF-8", "ES-419"] {
            assert_eq!(Lang::from_tag(tag), Lang::Es, "{tag}");
        }
        for tag in ["en-US", "pt-BR", "C", "", "est"] {
            assert_eq!(Lang::from_tag(tag), Lang::En, "{tag}");
        }
    }
}
