//! Contrato de reproducción independiente del motor.
//!
//! ```text
//! Interfaz → PlaybackController → PlaybackEngine ─┬─ SoloistEngine
//!                                                 └─ (otros motores legítimos)
//! ```

use std::pin::Pin;
use std::time::Duration;

use futures::Stream;
use futures::future::BoxFuture;

use crate::capabilities::PlaybackCapabilities;
use crate::error::PlaybackError;
use crate::model::Artwork;
use crate::uri::SpotifyUri;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackStatus {
    #[default]
    Idle,
    Playing,
    Paused,
    Buffering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    Context,
    Track,
}

impl RepeatMode {
    /// Orden del botón de repetición: apagado → contexto → canción.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Context,
            Self::Context => Self::Track,
            Self::Track => Self::Off,
        }
    }
}

/// Lo que está sonando, tal como lo informa el motor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NowPlaying {
    pub uri: SpotifyUri,
    pub name: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub artwork: Vec<Artwork>,
    pub duration: Duration,
    pub explicit: bool,
}

/// Posición sincronizada: el motor informa una muestra y la velocidad;
/// la interfaz calcula la posición actual sin consultar al motor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionSync {
    pub position: Duration,
    /// Momento de la muestra, en milisegundos Unix.
    pub at_unix_ms: i64,
    /// 0.0 cuando la posición no avanza (pausa, carga).
    pub speed: f32,
}

/// Hora actual en milisegundos Unix; 0 si el reloj del sistema está antes de 1970.
pub fn now_unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

impl PositionSync {
    pub fn position_at(&self, now_unix_ms: i64, limit: Option<Duration>) -> Duration {
        let elapsed_ms = (now_unix_ms - self.at_unix_ms).max(0) as f64 * f64::from(self.speed);
        let pos = self.position + Duration::from_millis(elapsed_ms.max(0.0) as u64);
        match limit {
            Some(max) if pos > max => max,
            _ => pos,
        }
    }
}

/// Acciones que el motor permite sobre el elemento actual.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AvailableActions {
    pub pause: bool,
    pub resume: bool,
    pub seek: bool,
    pub skip_next: bool,
    pub skip_prev: bool,
    pub add_to_queue: bool,
    pub shuffle: bool,
    pub repeat: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlaybackState {
    pub status: PlaybackStatus,
    pub item: Option<NowPlaying>,
    pub context: Option<SpotifyUri>,
    pub position: Option<PositionSync>,
    pub volume: Option<u8>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub is_active: bool,
    pub actions: AvailableActions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueSource {
    Context,
    Queue,
    Autoplay,
    /// La Web API no distingue el origen de cada elemento de la cola.
    Unspecified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueEntry {
    pub uid: String,
    pub source: QueueSource,
    pub item: NowPlaying,
}

/// Cola real informada por el motor. Jack45 no mantiene una cola paralela.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QueueSnapshot {
    pub previous: Vec<QueueEntry>,
    pub upcoming: Vec<QueueEntry>,
}

/// Estado de vinculación del motor con la cuenta de Spotify.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EngineLink {
    pub logged_in: bool,
    pub is_active: bool,
    pub device_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackCommand {
    /// Reproduce una URI o reanuda si es `None`.
    Play(Option<SpotifyUri>),
    Pause,
    Next,
    Previous,
    Seek(Duration),
    SetVolume(u8),
    SetShuffle(bool),
    SetRepeat(RepeatMode),
    AddToQueue(SpotifyUri),
    /// Convierte al motor en el dispositivo activo de la cuenta.
    Activate,
    RefreshQueue,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackEvent {
    Link(EngineLink),
    State(PlaybackState),
    Position(PositionSync),
    Queue(QueueSnapshot),
    Volume(u8),
    /// El motor dejó de estar disponible; se reintentará.
    Disconnected(PlaybackError),
    /// El motor terminó y no volverá sin intervención.
    Stopped(PlaybackError),
}

pub type EventStream = Pin<Box<dyn Stream<Item = PlaybackEvent> + Send>>;

/// Motor de reproducción.
///
/// Las órdenes devuelven cuando el motor las aceptó, no cuando cambió el
/// estado: el cambio llega después como [`PlaybackEvent`].
pub trait PlaybackEngine: Send + Sync {
    /// Nombre legible del motor para diagnóstico.
    fn name(&self) -> &'static str;

    fn capabilities(&self) -> PlaybackCapabilities;

    fn execute(&self, command: PlaybackCommand) -> BoxFuture<'_, Result<(), PlaybackError>>;

    /// Flujo de eventos. Cada llamada crea un suscriptor nuevo.
    fn events(&self) -> EventStream;

    /// Detiene el motor y libera sus recursos.
    fn shutdown(&self) -> BoxFuture<'_, ()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_advances_with_speed_and_clamps() {
        let sync = PositionSync {
            position: Duration::from_secs(10),
            at_unix_ms: 1_000_000,
            speed: 1.0,
        };
        assert_eq!(
            sync.position_at(1_002_500, None),
            Duration::from_millis(12_500)
        );
        assert_eq!(
            sync.position_at(1_100_000, Some(Duration::from_secs(30))),
            Duration::from_secs(30)
        );
        // Un reloj que retrocede no hace retroceder la posición.
        assert_eq!(sync.position_at(999_000, None), Duration::from_secs(10));

        let paused = PositionSync { speed: 0.0, ..sync };
        assert_eq!(paused.position_at(1_050_000, None), Duration::from_secs(10));
    }

    #[test]
    fn repeat_cycles() {
        assert_eq!(RepeatMode::Off.next(), RepeatMode::Context);
        assert_eq!(RepeatMode::Context.next(), RepeatMode::Track);
        assert_eq!(RepeatMode::Track.next(), RepeatMode::Off);
    }
}
