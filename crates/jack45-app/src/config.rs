//! Configuración en TOML. Solo valores no secretos: el refresh token y la
//! API key de Soloist viven en el llavero del sistema (ver `jack45-auth`).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use jack45_ui::copy::Lang;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub spotify: SpotifyConfig,
    pub playback: PlaybackConfig,
    pub appearance: AppearanceConfig,
    pub cache: CacheConfig,
    pub window: WindowConfig,
    pub legal: LegalConfig,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LegalConfig {
    /// Versión aceptada del acuerdo de uso y la política de privacidad
    /// (`legal::VERSION`). Vacía si nunca se aceptaron.
    pub accepted: String,
}

impl LegalConfig {
    /// Se aceptó la versión vigente de los dos textos.
    pub fn is_current(&self) -> bool {
        self.accepted == crate::legal::VERSION
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SpotifyConfig {
    /// Client ID de la app Personal del usuario. Es público: PKCE no usa
    /// Client Secret.
    pub client_id: String,
    pub callback_port: u16,
}

impl Default for SpotifyConfig {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            callback_port: jack45_auth::DEFAULT_CALLBACK_PORT,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum EngineKind {
    /// Spotify Soloist en este equipo.
    #[default]
    Soloist,
    /// Solo control remoto de otros dispositivos Spotify Connect.
    Remote,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SoloistModeKind {
    /// Jack45 inicia y detiene el proceso.
    #[default]
    Managed,
    /// Soloist ya corre con `--ws` en `external_ws`.
    External,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PlaybackConfig {
    pub engine: EngineKind,
    pub mode: SoloistModeKind,
    /// Ruta del ejecutable de Soloist que el usuario descargó de Spotify.
    /// Jack45 no lo incluye ni lo redistribuye.
    pub soloist_binary: Option<PathBuf>,
    pub external_ws: Option<SocketAddr>,
    pub device_name: String,
    /// 0 = valor por defecto de Soloist; si no, 100 MB como mínimo.
    pub cache_size_mb: u32,
    pub initial_volume: Option<u8>,
}

impl Default for PlaybackConfig {
    fn default() -> Self {
        Self {
            engine: EngineKind::Soloist,
            mode: SoloistModeKind::Managed,
            soloist_binary: None,
            external_ws: None,
            device_name: "Jack45".into(),
            cache_size_mb: 0,
            initial_volume: None,
        }
    }
}

/// Tema de la interfaz.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThemeKind {
    #[default]
    Dark,
    Light,
}

impl ThemeKind {
    pub fn mode(self) -> jack45_ui::theme::Mode {
        match self {
            Self::Dark => jack45_ui::theme::Mode::Dark,
            Self::Light => jack45_ui::theme::Mode::Light,
        }
    }
}

/// Idioma de la interfaz, si la persona eligió uno.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LanguageKind {
    Es,
    En,
}

impl From<LanguageKind> for Lang {
    fn from(l: LanguageKind) -> Self {
        match l {
            LanguageKind::Es => Self::Es,
            LanguageKind::En => Self::En,
        }
    }
}

impl From<Lang> for LanguageKind {
    fn from(l: Lang) -> Self {
        match l {
            Lang::Es => Self::Es,
            Lang::En => Self::En,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppearanceConfig {
    /// `dark` (el de la app) o `light`.
    pub theme: ThemeKind,
    /// `es` o `en`. Si no está, se usa el del sistema.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<LanguageKind>,
    pub show_queue: bool,
    /// Además de la preferencia del sistema: deja el loader quieto.
    pub reduce_motion: bool,
}

impl AppearanceConfig {
    /// El idioma elegido o, si no, el del sistema.
    pub fn lang(&self) -> Lang {
        self.language.map_or_else(
            || Lang::from_tag(&sys_locale::get_locale().unwrap_or_default()),
            Lang::from,
        )
    }
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Dark,
            language: None,
            show_queue: true,
            reduce_motion: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CacheConfig {
    /// Presupuesto de carátulas decodificadas en memoria.
    pub images_mb: u32,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self { images_mb: 48 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WindowConfig {
    pub width: f32,
    pub height: f32,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 800.0,
        }
    }
}

/// Carpetas de Jack45 según la plataforma (XDG en Linux).
#[derive(Debug, Clone)]
pub struct Paths {
    pub config_file: PathBuf,
    pub soloist_data: PathBuf,
    pub soloist_cache: PathBuf,
    /// La última cola de DJ Jack (JSON, sin secretos).
    pub dj_memory: PathBuf,
}

impl Paths {
    pub fn detect() -> Option<Self> {
        let dirs = ProjectDirs::from("", "", "Jack45")?;
        Some(Self {
            config_file: dirs.config_dir().join("config.toml"),
            soloist_data: dirs.data_dir().join("soloist"),
            soloist_cache: dirs.cache_dir().join("soloist"),
            dj_memory: dirs.data_dir().join("dj-jack.json"),
        })
    }

    /// Las mismas carpetas dentro de `root`, para las pruebas.
    #[cfg(test)]
    pub fn under(root: &Path) -> Self {
        Self {
            config_file: root.join("config/jack45/config.toml"),
            soloist_data: root.join("data/jack45/soloist"),
            soloist_cache: root.join("cache/jack45/soloist"),
            dj_memory: root.join("data/jack45/dj-jack.json"),
        }
    }
}

#[derive(Debug)]
pub enum LoadError {
    Read(std::io::Error),
    Parse(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(e) => write!(f, "{e}"),
            Self::Parse(e) => write!(f, "{e}"),
        }
    }
}

impl Config {
    /// Lee la configuración; si el archivo no existe, la de fábrica.
    pub fn load(path: &Path) -> Result<Self, LoadError> {
        match std::fs::read_to_string(path) {
            Ok(s) => toml::from_str(&s).map_err(|e| LoadError::Parse(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(LoadError::Read(e)),
        }
    }

    /// Escribe de forma atómica (archivo temporal y renombre).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_fills_defaults() {
        let partial: Config = toml::from_str("[spotify]\nclient_id = \"abc\"\n").unwrap();
        assert_eq!(partial.spotify.client_id, "abc");
        assert_eq!(partial.spotify.callback_port, 8898);
        assert_eq!(partial.playback.device_name, "Jack45");
        let text = toml::to_string_pretty(&partial).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back, partial);
    }

    #[test]
    fn chosen_language_is_saved_and_wins_over_the_system() {
        let mut c = Config::default();
        assert!(!toml::to_string_pretty(&c).unwrap().contains("language"));
        for lang in Lang::ALL {
            c.appearance.language = Some(lang.into());
            let back: Config = toml::from_str(&toml::to_string_pretty(&c).unwrap()).unwrap();
            assert_eq!(back.appearance.lang(), lang);
        }
    }

    #[test]
    fn acceptance_is_asked_again_when_the_texts_change() {
        let mut c = Config::default();
        assert!(!c.legal.is_current());
        c.legal.accepted = crate::legal::VERSION.into();
        let back: Config = toml::from_str(&toml::to_string_pretty(&c).unwrap()).unwrap();
        assert!(back.legal.is_current());
        c.legal.accepted = "2020-01-01".into();
        assert!(!c.legal.is_current());
    }

    #[test]
    fn config_never_contains_secret_fields() {
        let text = toml::to_string_pretty(&Config::default()).unwrap();
        for word in ["token", "secret", "api_key", "password"] {
            assert!(!text.contains(word), "{word} en la configuración");
        }
    }

    #[test]
    fn missing_file_gives_defaults() {
        let c = Config::load(Path::new("/nonexistent/jack45/config.toml")).unwrap();
        assert_eq!(c, Config::default());
    }
}
