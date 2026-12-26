//! Mensajes de la API WebSocket local de Spotify Soloist.
//!
//! Referencia: developer.spotify.com/personal/documentation/soloist/reference/websocket-api
//! (revisada el 2026-12-15).

use std::collections::HashMap;
use std::time::Duration;

use jack45_core::model::Artwork;
use jack45_core::playback::{
    AvailableActions, EngineLink, NowPlaying, PlaybackCommand, PlaybackEvent, PlaybackState,
    PlaybackStatus, PositionSync, QueueEntry, QueueSnapshot, QueueSource, RepeatMode,
};
use jack45_core::uri::{ItemKind, SpotifyUri};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[expect(
    clippy::large_enum_variant,
    reason = "vive solo mientras se convierte en Update; un Box sumaría una asignación por mensaje"
)]
pub enum ServerMessage {
    AuthState {
        logged_in: bool,
        #[serde(default)]
        is_active: bool,
        #[serde(default)]
        device_name: Option<String>,
    },
    PlaybackState(PlaybackStateDto),
    TrackChanged {
        item: Option<EntityDto>,
    },
    PlaybackChanged {
        status: StatusDto,
    },
    VolumeChanged {
        volume: u8,
    },
    DeviceChanged {
        is_active: bool,
        #[serde(default)]
        device_name: Option<String>,
    },
    ContextChanged {
        context: Option<EntityDto>,
    },
    OptionsChanged {
        options: OptionsDto,
    },
    PositionSync {
        position: PositionDto,
    },
    QueueChanged {
        #[serde(default)]
        previous: Vec<QueueEntryDto>,
        #[serde(default)]
        upcoming: Vec<QueueEntryDto>,
    },
    CommandResult {
        command: String,
    },
    Error {
        message: String,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StatusDto {
    Idle,
    Playing,
    Paused,
    Buffering,
    #[serde(other)]
    Unknown,
}

impl From<StatusDto> for PlaybackStatus {
    fn from(s: StatusDto) -> Self {
        match s {
            StatusDto::Playing => Self::Playing,
            StatusDto::Paused => Self::Paused,
            StatusDto::Buffering => Self::Buffering,
            StatusDto::Idle | StatusDto::Unknown => Self::Idle,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct PlaybackStateDto {
    pub status: StatusDto,
    pub item: Option<EntityDto>,
    pub context: Option<EntityDto>,
    pub position: Option<PositionDto>,
    pub volume: Option<u8>,
    #[serde(default)]
    pub is_active: bool,
    pub options: Option<OptionsDto>,
    #[serde(default)]
    pub available_actions: HashMap<String, Value>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct PositionDto {
    pub position_ms: u64,
    pub timestamp_ms: i64,
    #[serde(default)]
    pub speed: f32,
}

impl From<PositionDto> for PositionSync {
    fn from(p: PositionDto) -> Self {
        Self {
            position: Duration::from_millis(p.position_ms),
            at_unix_ms: p.timestamp_ms,
            speed: p.speed,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct OptionsDto {
    #[serde(default)]
    pub shuffle: bool,
    #[serde(default)]
    pub repeat: Option<String>,
}

impl OptionsDto {
    fn repeat_mode(&self) -> RepeatMode {
        match self.repeat.as_deref() {
            Some("context") => RepeatMode::Context,
            Some("track") => RepeatMode::Track,
            _ => RepeatMode::Off,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct EntityDto {
    pub uri: String,
    #[serde(default)]
    pub decorations: DecorationsDto,
}

#[derive(Debug, Default, Deserialize)]
pub struct DecorationsDto {
    pub identity: Option<IdentityDto>,
    pub visual_identity: Option<VisualIdentityDto>,
    pub parent: Option<ParentDto>,
    #[serde(default)]
    pub creators: Vec<CreatorDto>,
    pub playback: Option<PlaybackDecorationDto>,
}

#[derive(Debug, Deserialize)]
pub struct IdentityDto {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct VisualIdentityDto {
    #[serde(default)]
    pub cover: Vec<CoverDto>,
}

#[derive(Debug, Deserialize)]
pub struct CoverDto {
    pub url: String,
    pub size: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ParentDto {
    pub entity: Box<EntityDto>,
}

#[derive(Debug, Deserialize)]
pub struct CreatorDto {
    pub entity: EntityDto,
}

#[derive(Debug, Deserialize)]
pub struct PlaybackDecorationDto {
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub content_ratings: Vec<Value>,
}

#[derive(Debug, Deserialize)]
pub struct QueueEntryDto {
    pub uid: String,
    pub source: String,
    pub item: EntityDto,
}

/// Anchos aproximados de las carátulas por tamaño nominal. La API de
/// Soloist solo informa `small`, `default`, `large` y `xlarge`.
fn cover_width(size: Option<&str>) -> Option<u32> {
    match size {
        Some("small") => Some(64),
        Some("default") => Some(300),
        Some("large") => Some(640),
        Some("xlarge") => Some(1000),
        _ => None,
    }
}

impl EntityDto {
    fn name(&self) -> String {
        self.decorations
            .identity
            .as_ref()
            .map(|i| i.name.clone())
            .unwrap_or_default()
    }

    pub fn now_playing(&self) -> Option<NowPlaying> {
        let uri = SpotifyUri::parse(&self.uri).ok()?;
        if !matches!(uri.kind(), ItemKind::Track | ItemKind::Episode) {
            return None;
        }
        let d = &self.decorations;
        let playback = d.playback.as_ref();
        Some(NowPlaying {
            uri,
            name: self.name(),
            artists: d.creators.iter().map(|c| c.entity.name()).collect(),
            album: d.parent.as_ref().map(|p| p.entity.name()),
            artwork: d
                .visual_identity
                .as_ref()
                .map(|v| {
                    v.cover
                        .iter()
                        .map(|c| Artwork {
                            url: c.url.clone(),
                            width: cover_width(c.size.as_deref()),
                            height: cover_width(c.size.as_deref()),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            duration: Duration::from_millis(playback.and_then(|p| p.duration_ms).unwrap_or(0)),
            // El formato de `content_ratings` no está documentado en detalle:
            // se considera explícito si alguna calificación lo menciona.
            explicit: playback.is_some_and(|p| {
                p.content_ratings
                    .iter()
                    .any(|r| r.to_string().to_ascii_lowercase().contains("explicit"))
            }),
        })
    }

    fn context_uri(&self) -> Option<SpotifyUri> {
        SpotifyUri::parse(&self.uri).ok()
    }
}

fn actions(map: &HashMap<String, Value>) -> AvailableActions {
    let has = |k: &str| map.contains_key(k);
    AvailableActions {
        pause: has("pause"),
        resume: has("play"),
        seek: has("seek"),
        skip_next: has("skip_next"),
        skip_prev: has("skip_prev"),
        add_to_queue: has("add_to_queue"),
        shuffle: has("shuffle"),
        repeat: has("set_repeat"),
    }
}

impl PlaybackStateDto {
    pub fn into_state(self) -> PlaybackState {
        PlaybackState {
            status: self.status.into(),
            item: self.item.as_ref().and_then(EntityDto::now_playing),
            context: self.context.as_ref().and_then(EntityDto::context_uri),
            position: self.position.map(Into::into),
            volume: self.volume,
            shuffle: self.options.as_ref().is_some_and(|o| o.shuffle),
            repeat: self
                .options
                .as_ref()
                .map_or(RepeatMode::Off, OptionsDto::repeat_mode),
            is_active: self.is_active,
            actions: actions(&self.available_actions),
        }
    }
}

fn queue_entries(list: Vec<QueueEntryDto>) -> Vec<QueueEntry> {
    list.into_iter()
        .filter_map(|e| {
            Some(QueueEntry {
                item: e.item.now_playing()?,
                uid: e.uid,
                source: match e.source.as_str() {
                    "queue" => QueueSource::Queue,
                    "autoplay" => QueueSource::Autoplay,
                    _ => QueueSource::Context,
                },
            })
        })
        .collect()
}

/// Actualiza campos del último estado conocido.
pub struct Patch(Box<dyn FnOnce(&mut PlaybackState) + Send>);

impl Patch {
    fn new(f: impl FnOnce(&mut PlaybackState) + Send + 'static) -> Self {
        Self(Box::new(f))
    }

    pub fn apply(self, state: &mut PlaybackState) {
        (self.0)(state);
    }
}

impl std::fmt::Debug for Patch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Patch")
    }
}

/// Cambio incremental que el motor aplica sobre su último estado conocido.
#[derive(Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "casi todos los mensajes son Event y se aplican de inmediato; un Box no ahorra memoria"
)]
pub enum Update {
    Event(PlaybackEvent),
    /// Actualiza un campo del estado y publica el estado completo.
    Patch(Patch),
    CommandResult(String),
    Error(String),
    Ignore,
}

impl ServerMessage {
    pub fn into_update(self) -> Update {
        match self {
            Self::AuthState {
                logged_in,
                is_active,
                device_name,
            } => Update::Event(PlaybackEvent::Link(EngineLink {
                logged_in,
                is_active,
                device_name,
            })),
            Self::DeviceChanged {
                is_active,
                device_name,
            } => Update::Event(PlaybackEvent::Link(EngineLink {
                logged_in: true,
                is_active,
                device_name,
            })),
            Self::PlaybackState(s) => Update::Event(PlaybackEvent::State(s.into_state())),
            Self::PositionSync { position } => {
                Update::Event(PlaybackEvent::Position(position.into()))
            }
            Self::VolumeChanged { volume } => Update::Event(PlaybackEvent::Volume(volume)),
            Self::QueueChanged { previous, upcoming } => {
                Update::Event(PlaybackEvent::Queue(QueueSnapshot {
                    previous: queue_entries(previous),
                    upcoming: queue_entries(upcoming),
                }))
            }
            Self::TrackChanged { item } => {
                let item = item.as_ref().and_then(EntityDto::now_playing);
                Update::Patch(Patch::new(move |s| s.item = item))
            }
            Self::PlaybackChanged { status } => {
                let status = PlaybackStatus::from(status);
                Update::Patch(Patch::new(move |s| s.status = status))
            }
            Self::ContextChanged { context } => {
                let context = context.as_ref().and_then(EntityDto::context_uri);
                Update::Patch(Patch::new(move |s| s.context = context))
            }
            Self::OptionsChanged { options } => {
                let (shuffle, repeat) = (options.shuffle, options.repeat_mode());
                Update::Patch(Patch::new(move |s| {
                    s.shuffle = shuffle;
                    s.repeat = repeat;
                }))
            }
            Self::CommandResult { command } => Update::CommandResult(command),
            Self::Error { message } => Update::Error(message),
            Self::Unknown => Update::Ignore,
        }
    }
}

/// Mensajes que se envían por una orden. Las consultas (`get_*`) no
/// producen `command_result`; el resto sí.
#[derive(Debug)]
pub struct Outgoing {
    pub frames: Vec<Value>,
    /// Nombres de órdenes que esperan `command_result`, en orden.
    pub acknowledged: Vec<&'static str>,
}

fn cmd(name: &'static str) -> Value {
    json!({ "type": "command", "command": name })
}

fn cmd_with(name: &'static str, key: &str, value: Value) -> Value {
    let mut v = cmd(name);
    v[key] = value;
    v
}

pub fn encode(command: &PlaybackCommand) -> Result<Outgoing, &'static str> {
    use PlaybackCommand as C;
    let acked = |frames: Vec<Value>, names: Vec<&'static str>| Outgoing {
        frames,
        acknowledged: names,
    };
    Ok(match command {
        C::Play(None) => acked(vec![cmd("play")], vec!["play"]),
        C::Play(Some(uri)) => {
            if !matches!(
                uri.kind(),
                ItemKind::Track | ItemKind::Album | ItemKind::Playlist | ItemKind::Episode
            ) {
                return Err("Soloist solo reproduce canciones, álbumes, playlists y episodios");
            }
            acked(
                vec![cmd_with("play", "uri", json!(uri.to_string()))],
                vec!["play"],
            )
        }
        C::Pause => acked(vec![cmd("pause")], vec!["pause"]),
        C::Next => acked(vec![cmd("skip_next")], vec!["skip_next"]),
        C::Previous => acked(vec![cmd("skip_prev")], vec!["skip_prev"]),
        C::Seek(d) => acked(
            vec![cmd_with(
                "seek",
                "position_ms",
                json!(u64::try_from(d.as_millis()).unwrap_or(u64::MAX)),
            )],
            vec!["seek"],
        ),
        C::SetVolume(v) => acked(
            vec![cmd_with("set_volume", "volume", json!((*v).min(100)))],
            vec!["set_volume"],
        ),
        C::SetShuffle(on) => acked(
            vec![cmd_with("set_shuffle", "enabled", json!(on))],
            vec!["set_shuffle"],
        ),
        C::SetRepeat(mode) => {
            // Orden documentado para pasar de un modo a otro.
            let (first, first_on, second, second_on) = match mode {
                RepeatMode::Off => ("set_repeat_track", false, "set_repeat_context", false),
                RepeatMode::Context => ("set_repeat_track", false, "set_repeat_context", true),
                RepeatMode::Track => ("set_repeat_context", false, "set_repeat_track", true),
            };
            acked(
                vec![
                    cmd_with(first, "enabled", json!(first_on)),
                    cmd_with(second, "enabled", json!(second_on)),
                ],
                vec![first, second],
            )
        }
        C::AddToQueue(uri) => {
            if uri.kind() != ItemKind::Track {
                return Err("Soloist solo agrega canciones a la cola");
            }
            acked(
                vec![cmd_with("add_to_queue", "uri", json!(uri.to_string()))],
                vec!["add_to_queue"],
            )
        }
        C::Activate => acked(vec![cmd("activate")], vec!["activate"]),
        C::RefreshQueue => acked(vec![cmd_with("get_queue", "limit", json!(50))], vec![]),
    })
}

pub fn get_state() -> Value {
    cmd("get_state")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> ServerMessage {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn decodes_playback_state() {
        let msg = parse(
            r#"{"type":"playback_state","status":"playing",
            "item":{"uri":"spotify:track:2JRo0gjbX4GrCqBYdRohoo","entity_type":"track",
              "decorations":{"identity":{"name":"My Song"},
                "visual_identity":{"cover":[{"url":"https://i/s","size":"small"},{"url":"https://i/l","size":"large"}]},
                "parent":{"entity":{"uri":"spotify:album:a1","entity_type":"album","decorations":{"identity":{"name":"Disco"}}}},
                "creators":[{"entity":{"uri":"spotify:artist:r1","entity_type":"artist","decorations":{"identity":{"name":"Ana"}}}}],
                "playback":{"duration_ms":210000,"content_ratings":[]}}},
            "context":{"uri":"spotify:playlist:37i9dQZF1DXcBWIGoYBM5M","entity_type":"playlist","decorations":{"identity":{"name":"Hits"}}},
            "position":{"position_ms":45000,"timestamp_ms":1747654321000,"speed":1.0},
            "volume":65,"is_active":true,
            "options":{"shuffle":false,"repeat":"context","playback_speed":1.0,"modes":{}},
            "available_actions":{"pause":{},"seek":{},"seek_forward":{"step_ms":15000},"skip_next":{}}}"#,
        );
        let Update::Event(PlaybackEvent::State(s)) = msg.into_update() else {
            panic!("expected state");
        };
        assert_eq!(s.status, PlaybackStatus::Playing);
        let item = s.item.unwrap();
        assert_eq!(item.name, "My Song");
        assert_eq!(item.artists, vec!["Ana"]);
        assert_eq!(item.album.as_deref(), Some("Disco"));
        assert_eq!(item.duration, Duration::from_secs(210));
        assert_eq!(item.artwork.len(), 2);
        assert!(!item.explicit);
        assert_eq!(s.context.unwrap().kind(), ItemKind::Playlist);
        assert_eq!(s.volume, Some(65));
        assert_eq!(s.repeat, RepeatMode::Context);
        assert!(s.actions.pause && s.actions.seek && s.actions.skip_next);
        assert!(!s.actions.skip_prev && !s.actions.resume);
        assert_eq!(s.position.unwrap().position, Duration::from_secs(45));
    }

    #[test]
    fn decodes_events_and_unknown_messages() {
        assert!(matches!(
            parse(r#"{"type":"auth_state","logged_in":false,"is_active":false,"device_name":"Jack45"}"#).into_update(),
            Update::Event(PlaybackEvent::Link(EngineLink { logged_in: false, .. }))
        ));
        assert!(matches!(
            parse(r#"{"type":"command_result","command":"pause"}"#).into_update(),
            Update::CommandResult(c) if c == "pause"
        ));
        assert!(matches!(
            parse(r#"{"type":"error","message":"command requires authentication"}"#).into_update(),
            Update::Error(_)
        ));
        assert!(matches!(
            parse(r#"{"type":"something_new","x":1}"#).into_update(),
            Update::Ignore
        ));
        let Update::Event(PlaybackEvent::Queue(q)) = parse(
            r#"{"type":"queue_changed","previous":[{"uid":"u0","source":"context","item":{"uri":"spotify:track:p0","decorations":{}}}],
               "upcoming":[{"uid":"spotify:track:n1","source":"queue","item":{"uri":"spotify:track:n1","decorations":{"identity":{"name":"Next Song"}}}},
                           {"uid":"x","source":"autoplay","item":{"uri":"spotify:ad:zz","decorations":{}}}]}"#,
        )
        .into_update() else {
            panic!("expected queue");
        };
        assert_eq!(q.previous.len(), 1);
        assert_eq!(q.upcoming.len(), 1, "los anuncios u otros tipos se omiten");
        assert_eq!(q.upcoming[0].source, QueueSource::Queue);
        assert_eq!(q.upcoming[0].item.name, "Next Song");
    }

    #[test]
    fn patches_apply_to_state() {
        let mut state = PlaybackState::default();
        for raw in [
            r#"{"type":"playback_changed","status":"paused"}"#,
            r#"{"type":"options_changed","options":{"shuffle":true,"repeat":"track"}}"#,
        ] {
            let Update::Patch(p) = parse(raw).into_update() else {
                panic!("expected patch");
            };
            p.apply(&mut state);
        }
        assert_eq!(state.status, PlaybackStatus::Paused);
        assert!(state.shuffle);
        assert_eq!(state.repeat, RepeatMode::Track);
    }

    #[test]
    fn encodes_commands_with_documented_keys() {
        let seek = encode(&PlaybackCommand::Seek(Duration::from_secs(30))).unwrap();
        assert_eq!(
            seek.frames[0],
            json!({"type":"command","command":"seek","position_ms":30000})
        );
        let vol = encode(&PlaybackCommand::SetVolume(150)).unwrap();
        assert_eq!(vol.frames[0]["volume"], json!(100));
        let repeat = encode(&PlaybackCommand::SetRepeat(RepeatMode::Track)).unwrap();
        assert_eq!(
            repeat.acknowledged,
            vec!["set_repeat_context", "set_repeat_track"]
        );
        assert_eq!(repeat.frames[1]["enabled"], json!(true));
        let queue = encode(&PlaybackCommand::RefreshQueue).unwrap();
        assert!(queue.acknowledged.is_empty());
        let album = SpotifyUri::parse("spotify:album:a1").unwrap();
        assert!(encode(&PlaybackCommand::AddToQueue(album.clone())).is_err());
        assert!(encode(&PlaybackCommand::Play(Some(album))).is_ok());
        let artist = SpotifyUri::parse("spotify:artist:a1").unwrap();
        assert!(encode(&PlaybackCommand::Play(Some(artist))).is_err());
    }
}
