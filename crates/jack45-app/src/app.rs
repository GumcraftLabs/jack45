//! Estado de Jack45 y su actualización (patrón Elm de Iced).
//!
//! Toda operación de red o de disco corre en tareas asíncronas; `update`
//! solo cambia estado y devuelve tareas. Nada bloquea el hilo de interfaz.

use std::collections::HashMap;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::StreamExt;
use iced::widget::{Id, operation, scrollable};
use iced::{Size, Subscription, Task, event, keyboard, time, window};
use jack45_auth::store::{KEY_SOLOIST_API, KEY_SPOTIFY_REFRESH};
use jack45_auth::{
    KeyringStore, OAuthClient, PendingLogin, SecretStore, Session, SessionOnlyStore,
};
use jack45_core::Error;
use jack45_core::capabilities::{LibraryCapabilities, PlaybackCapabilities, REQUESTED_SCOPES};
use jack45_core::error::{AuthError, PlaybackError};
use jack45_core::model::{Device, Playlist, UserProfile};
use jack45_core::playback::{
    EngineLink, PlaybackCommand, PlaybackEvent, PlaybackState, PlaybackStatus, PositionSync,
    QueueSnapshot, now_unix_ms,
};
use jack45_core::uri::{ItemKind, SpotifyUri};
use jack45_playback::soloist::{SoloistEngine, SoloistLaunch, SoloistMode};
use jack45_playback::{PlaybackController, REMOTE_CAPABILITIES, Route};
use jack45_spotify::{PlayTarget, SearchType, SpotifyClient};
use jack45_ui::copy;
use jack45_ui::loader::{self, Pose, SHOW_AFTER, Wake};
use jack45_ui::widgets::{ListViewport, OVERSCAN, visible_range};

mod consent;
mod setup;
mod uninstall;

pub use consent::ConsentState;
pub use setup::{SetupState, redirect_uri};
pub use uninstall::UninstallState;

use crate::config::{Config, EngineKind, Paths, SoloistModeKind, ThemeKind};
use crate::dj::{self, DjMemory, DjRun, DjState};
use crate::images::{self, CoverSize, ImageCache, Key};
use crate::media::{self, MediaKey, MediaLink, MediaSource, MediaState, MediaTrack};
use crate::message::*;
use crate::rng::Rng;
use crate::view::album_art;

/// Alto de fila de las listas virtualizadas (debe coincidir con la vista).
pub const ROW: f32 = 56.0;
pub const MAIN_SCROLL: &str = "main-scroll";
pub const SEARCH_INPUT: &str = "search-input";
pub const LEGAL_SCROLL: &str = "legal-scroll";
/// Pistas como máximo al reproducir una lista suelta (no un contexto).
const MAX_PLAY_URIS: usize = 50;
/// Tamaño mínimo de la ventana normal.
pub const WINDOW_MIN: Size = Size::new(960.0, 600.0);
/// Ventana del mini reproductor: cuadrada.
pub const MINI_SIZE: Size = Size::new(336.0, 336.0);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
/// Una tecla multimedia puede llegar dos veces, como tecla y por los
/// controles del sistema: la segunda, dentro de este margen, se ignora.
const MEDIA_ECHO: Duration = Duration::from_millis(400);

/// Con qué se abrió el programa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    App,
    Setup,
    Uninstall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Booting,
    /// Asistente de instalación (`--setup`).
    Setup,
    /// Desinstalador (`--uninstall`).
    Uninstall,
    /// Falta aceptar el acuerdo de uso y la política de privacidad.
    Consent,
    SignedOut,
    Ready,
}

#[derive(Debug)]
pub struct LoginWait {
    pub url: String,
    pub since: Instant,
}

/// Lo que falta para iniciar Soloist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineNeeds {
    Address,
    Program,
    ApiKey,
}

impl EngineNeeds {
    pub fn text(self) -> &'static str {
        let t = &copy::t().devices;
        match self {
            Self::Address => t.missing_ws,
            Self::Program => t.missing_binary,
            Self::ApiKey => t.missing_key,
        }
    }
}

#[derive(Debug, Clone)]
pub enum EngineState {
    /// Modo solo remoto.
    Off,
    NotConfigured(EngineNeeds),
    Starting(Instant),
    Running,
    Failed(PlaybackError),
}

#[derive(Debug, Default)]
pub struct LocalPlayback {
    pub link: EngineLink,
    pub state: PlaybackState,
    pub queue: QueueSnapshot,
}

#[derive(Debug, Default)]
pub struct RemotePlayback {
    pub device: Option<Device>,
    pub state: Option<PlaybackState>,
    pub queue: QueueSnapshot,
}

#[derive(Debug, Default)]
pub struct SearchState {
    pub query: String,
    pub filter: Option<SearchType>,
    pub results: Option<Load<jack45_core::model::SearchResults>>,
}

#[derive(Debug, Clone)]
pub struct Notice {
    pub text: String,
    /// Ámbar (pide atención) o informativo.
    pub warning: bool,
    pub action: Option<(&'static str, Message)>,
}

#[derive(Debug, Default)]
pub struct SettingsForm {
    pub client_id: String,
    pub soloist_binary: String,
    pub api_key: String,
    pub device_name: String,
    pub external_ws: String,
}

pub struct App {
    pub cfg: Config,
    /// Presente solo en el asistente de instalación.
    pub setup: Option<SetupState>,
    /// Presente solo en el desinstalador.
    pub uninstall: Option<UninstallState>,
    pub consent: ConsentState,
    /// Este programa es el que dejó el asistente: se puede desinstalar.
    pub installed: bool,
    paths: Option<Paths>,
    http: reqwest::Client,
    pub store: Option<Store>,
    pub keyring_problem: Option<String>,
    pub has_api_key: bool,
    pub phase: Phase,
    pub login: Option<LoginWait>,
    login_abort: Option<iced::task::Handle>,
    session: Option<Arc<Session>>,
    api: Option<SpotifyClient>,
    controller: Option<PlaybackController>,
    pub engine: Option<EngineHandle>,
    pub engine_state: EngineState,
    next_engine_id: u64,
    pub library_caps: LibraryCapabilities,
    pub profile: Option<UserProfile>,
    /// En el mini reproductor: el tamaño al que vuelve la ventana.
    pub mini: Option<Size>,
    pub dj: DjState,
    /// Lo que suena lo pidió DJ Jack, y no otra pantalla.
    dj_leads: bool,
    /// La última cola que armó Jack (la de la sesión en curso, si hay una).
    pub dj_last: Option<DjMemory>,
    /// Controles del sistema (MPRIS, SMTC) y lo último que se les mostró.
    media: Option<MediaLink>,
    media_sent: Option<MediaState>,
    last_media: Option<(MediaKey, MediaSource, Instant)>,
    #[cfg(windows)]
    native_window: Option<usize>,
    pub screen: Screen,
    history: Vec<Screen>,
    pub viewport: ListViewport,
    pub home: Option<Load<HomeData>>,
    pub library: HashMap<LibraryTab, Load<LibraryData>>,
    pub detail: Option<(Screen, Load<Detail>)>,
    pub search: SearchState,
    search_abort: Option<iced::task::Handle>,
    pub local: LocalPlayback,
    pub remote: RemotePlayback,
    pub devices: Option<Load<Vec<Device>>>,
    pub seek_preview: Option<f32>,
    pub volume_preview: Option<f32>,
    pub images: ImageCache,
    pub notice: Option<Notice>,
    pub menu: Option<MenuState>,
    pub form: SettingsForm,
    pub focused: bool,
    pub minimized: bool,
    boot_started: Instant,
    window_size: Size,
}

impl App {
    pub fn new(
        cfg: Config,
        paths: Option<Paths>,
        http: reqwest::Client,
        mode: Mode,
    ) -> (Self, Task<Message>) {
        jack45_ui::theme::set_mode(cfg.appearance.theme.mode());
        let form = SettingsForm {
            client_id: cfg.spotify.client_id.clone(),
            soloist_binary: cfg
                .playback
                .soloist_binary
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            api_key: String::new(),
            device_name: cfg.playback.device_name.clone(),
            external_ws: cfg
                .playback
                .external_ws
                .map(|a| a.to_string())
                .unwrap_or_default(),
        };
        let app = Self {
            setup: (mode == Mode::Setup).then(SetupState::new),
            uninstall: (mode == Mode::Uninstall).then(UninstallState::new),
            consent: ConsentState::new(cfg.legal.is_current()),
            installed: crate::install::is_installed(),
            images: ImageCache::new(cfg.cache.images_mb),
            window_size: Size::new(cfg.window.width, cfg.window.height),
            cfg,
            paths,
            http,
            store: None,
            keyring_problem: None,
            has_api_key: false,
            phase: if mode == Mode::Uninstall {
                Phase::Uninstall
            } else {
                Phase::Booting
            },
            login: None,
            login_abort: None,
            session: None,
            api: None,
            controller: None,
            engine: None,
            engine_state: EngineState::Off,
            next_engine_id: 1,
            library_caps: LibraryCapabilities::default(),
            profile: None,
            mini: None,
            dj: DjState::Off,
            dj_leads: false,
            dj_last: None,
            media: None,
            media_sent: None,
            last_media: None,
            #[cfg(windows)]
            native_window: None,
            screen: Screen::Home,
            history: Vec::new(),
            viewport: ListViewport::default(),
            home: None,
            library: HashMap::new(),
            detail: None,
            search: SearchState::default(),
            search_abort: None,
            local: LocalPlayback::default(),
            remote: RemotePlayback::default(),
            devices: None,
            seek_preview: None,
            volume_preview: None,
            notice: None,
            menu: None,
            form,
            focused: true,
            minimized: false,
            boot_started: Instant::now(),
        };
        if mode == Mode::Uninstall {
            return (app, Task::none());
        }
        let dj_memory = app.paths.as_ref().map(|p| p.dj_memory.clone());
        (app, Task::perform(boot(dj_memory), Message::Booted))
    }

    pub fn title(&self) -> String {
        if self.setup.is_some() {
            copy::t().setup.window.into()
        } else if self.uninstall.is_some() {
            copy::t().uninstall.title.into()
        } else {
            "Jack45".into()
        }
    }

    // ---- Consultas para las vistas ----

    /// Archivo de configuración, si el sistema tiene carpeta de usuario.
    pub fn config_file(&self) -> Option<&std::path::Path> {
        self.paths.as_ref().map(|p| p.config_file.as_path())
    }

    /// Ruta de las órdenes: el motor local si es el dispositivo activo.
    pub fn route(&self) -> Route {
        if self.engine.is_some() && self.local.link.logged_in && self.local.state.is_active {
            Route::Local
        } else {
            Route::Remote
        }
    }

    pub fn playback(&self) -> Option<&PlaybackState> {
        match self.route() {
            Route::Local => Some(&self.local.state),
            Route::Remote => self.remote.state.as_ref(),
        }
    }

    pub fn queue(&self) -> &QueueSnapshot {
        match self.route() {
            Route::Local => &self.local.queue,
            Route::Remote => &self.remote.queue,
        }
    }

    pub fn playback_caps(&self) -> PlaybackCapabilities {
        match (&self.controller, self.library_caps.remote_control) {
            (Some(c), _) => c.capabilities(self.route()),
            (None, true) => REMOTE_CAPABILITIES,
            (None, false) => PlaybackCapabilities::default(),
        }
    }

    /// Nombre del dispositivo que suena.
    pub fn device_label(&self) -> Option<String> {
        match self.route() {
            Route::Local => Some((copy::t().player.this_device)(
                &self.cfg.playback.device_name,
            )),
            Route::Remote => self.remote.device.as_ref().map(|d| d.name.clone()),
        }
    }

    pub fn local_linked(&self) -> bool {
        self.engine.is_some() && self.local.link.logged_in
    }

    pub fn is_playing(&self) -> bool {
        self.playback()
            .is_some_and(|s| s.status == PlaybackStatus::Playing)
    }

    /// Posición actual calculada a partir de la última muestra.
    pub fn position(&self) -> Duration {
        let Some(s) = self.playback() else {
            return Duration::ZERO;
        };
        let limit = s.item.as_ref().map(|i| i.duration);
        s.position
            .map(|p| p.position_at(now_unix_ms(), limit))
            .unwrap_or_default()
    }

    fn engine_starting(&self) -> Option<Instant> {
        match self.engine_state {
            EngineState::Starting(t) => Some(t),
            _ => None,
        }
    }

    pub fn reduce_motion(&self) -> bool {
        self.cfg.appearance.reduce_motion
    }

    /// Desde cuándo espera lo que hay en pantalla.
    pub fn loading_since(&self) -> Option<Instant> {
        match self.phase {
            Phase::Booting => Some(self.boot_started),
            Phase::Setup => self
                .login
                .as_ref()
                .map(|l| l.since)
                .or(self.setup.as_ref().and_then(|s| s.installing)),
            Phase::SignedOut => self.login.as_ref().map(|l| l.since),
            Phase::Consent | Phase::Uninstall => None,
            Phase::Ready => match &self.screen {
                Screen::Home => self.home.as_ref().and_then(Load::loading_since),
                Screen::Search => self.search.results.as_ref().and_then(Load::loading_since),
                Screen::Library(t) => self.library.get(t).and_then(Load::loading_since),
                Screen::Album(_) | Screen::Playlist(_) | Screen::Artist(_) => {
                    self.detail.as_ref().and_then(|(_, l)| l.loading_since())
                }
                Screen::Devices => self
                    .devices
                    .as_ref()
                    .and_then(Load::loading_since)
                    .or(self.engine_starting()),
                Screen::Settings => self.engine_starting(),
                Screen::NowPlaying | Screen::Legal(_) => None,
                Screen::Dj => match &self.dj {
                    DjState::Loading(t) => Some(*t),
                    _ => None,
                },
            },
        }
    }

    /// `None`: aún no se muestra (espera < 400 ms). `Some(pose)`: pose
    /// del loader, quieta si se pidió movimiento reducido.
    pub fn loader_pose(&self) -> Option<Pose> {
        let since = self.loading_since()?;
        let shown = since.elapsed().checked_sub(SHOW_AFTER)?;
        Some(if self.reduce_motion() {
            Pose::REST
        } else {
            loader::pose(shown)
        })
    }

    fn loader_wake(&self) -> Option<Duration> {
        let since = self.loading_since()?;
        let elapsed = since.elapsed();
        if elapsed < SHOW_AFTER {
            return Some(SHOW_AFTER - elapsed);
        }
        if self.reduce_motion() || self.minimized {
            return None;
        }
        Some(match loader::wake(elapsed - SHOW_AFTER) {
            Wake::Animate => Duration::from_millis(16),
            Wake::After(d) => d.max(Duration::from_millis(1)),
        })
    }

    // ---- Suscripciones ----

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            keyboard::listen().filter_map(shortcut),
            event::listen_with(window_event),
            window::close_requests().map(|_| Message::CloseRequested),
        ];
        if let Some(h) = &self.engine {
            subs.push(Subscription::run_with(h.clone(), engine_events));
        }
        if self.is_playing() && !self.minimized && self.seek_preview.is_none() {
            subs.push(time::every(Duration::from_secs(1)).map(|_| Message::Tick));
        }
        if self.phase == Phase::Ready && self.route() == Route::Remote && self.focused {
            let every = if self.is_playing() { 5 } else { 20 };
            subs.push(time::every(Duration::from_secs(every)).map(|_| Message::PollRemote));
        }
        if let Some(d) = self.loader_wake() {
            subs.push(time::every(d).map(|_| Message::LoaderTick));
        }
        if self.phase == Phase::Ready {
            #[cfg(windows)]
            subs.push(media::subscription(self.native_window));
            #[cfg(not(windows))]
            subs.push(media::subscription(None));
        }
        Subscription::batch(subs)
    }

    // ---- Actualización ----

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        self.sync_media();
        task
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Booted(b) => self.booted(b),
            Message::Connect => self.connect(),
            Message::LoginReady(r) => self.login_ready(r),
            Message::LoginDone(r) => {
                self.login = None;
                self.login_abort = None;
                match r {
                    Ok(session) if self.setup.is_some() => self.setup_connected(session),
                    Ok(session) => self.enter_session(session),
                    Err(e) => {
                        self.notify(&e);
                        Task::none()
                    }
                }
            }
            Message::CancelLogin => {
                if let Some(h) = self.login_abort.take() {
                    h.abort();
                }
                self.login = None;
                Task::none()
            }
            Message::CopyLoginUrl => match &self.login {
                Some(l) => iced::clipboard::write(l.url.clone()),
                None => Task::none(),
            },
            Message::ProfileLoaded(r) => {
                match r {
                    Ok(p) => self.profile = Some(p),
                    Err(e) => return self.fail(e),
                }
                match &self.paths {
                    Some(paths) => Task::perform(dj::load_memory(paths.dj_memory.clone()), |m| {
                        Message::DjMemoryLoaded(m.map(Box::new))
                    }),
                    None => Task::none(),
                }
            }
            Message::SignOut => {
                let session = self.session.clone();
                let engine = self.engine.take();
                Task::perform(
                    async move {
                        if let Some(s) = session
                            && let Err(e) = s.sign_out().await
                        {
                            tracing::warn!("no se pudo borrar la sesión del llavero: {e}");
                        }
                        if let Some(h) = engine {
                            h.engine.shutdown().await;
                        }
                    },
                    |()| Message::SignedOut,
                )
            }
            Message::SignedOut => self.signed_out(),

            Message::Navigate(screen) => self.navigate(screen, true),
            Message::Back => match self.history.pop() {
                Some(prev) => self.navigate(prev, false),
                None => Task::none(),
            },
            Message::Scrolled(v) => {
                self.viewport = v;
                let more = self.maybe_load_more();
                Task::batch([more, self.want_images()])
            }

            Message::HomeLoaded(data) => {
                if let (Err(e), Err(_), Err(_)) = (&data.recent, &data.top, &data.playlists) {
                    let e = e.clone();
                    self.home = Some(Load::Failed(e.clone()));
                    return self.fail(e);
                }
                self.home = Some(Load::Ready(*data));
                self.want_images()
            }
            Message::LibraryLoaded(tab, append, r) => {
                match r {
                    Ok(page) => match self.library.get_mut(&tab).and_then(Load::ready_mut) {
                        Some(data) if append => {
                            data.items.extend(page.items);
                            data.next = page.next;
                            data.total = page.total.or(data.total);
                            data.loading_more = false;
                        }
                        _ => {
                            self.library.insert(
                                tab,
                                Load::Ready(LibraryData {
                                    items: page.items,
                                    next: page.next,
                                    total: page.total,
                                    loading_more: false,
                                }),
                            );
                        }
                    },
                    Err(e) => {
                        if !append {
                            self.library.insert(tab, Load::Failed(e.clone()));
                        } else if let Some(d) = self.library.get_mut(&tab).and_then(Load::ready_mut)
                        {
                            d.loading_more = false;
                        }
                        return self.fail(e);
                    }
                }
                self.want_images()
            }
            Message::DetailLoaded(screen, r) => {
                if self.detail.as_ref().is_some_and(|(s, _)| *s == screen) {
                    match r {
                        Ok(d) => self.detail = Some((screen, Load::Ready(d))),
                        Err(e) => {
                            self.detail = Some((screen, Load::Failed(e.clone())));
                            return self.fail(e);
                        }
                    }
                }
                self.want_images()
            }
            Message::PlaylistMore(uri, r) => {
                if let Some((Screen::Playlist(u), Load::Ready(Detail::Playlist(p)))) =
                    &mut self.detail
                    && *u == uri
                {
                    p.loading_more = false;
                    match r {
                        Ok(page) => {
                            p.next = page.next_offset();
                            p.tracks.extend(page.items);
                        }
                        Err(e) => return self.fail(e),
                    }
                }
                self.want_images()
            }
            Message::SearchChanged(q) => {
                self.search.query = q;
                self.run_search(Duration::from_millis(300))
            }
            Message::SearchFilter(f) => {
                self.search.filter = f;
                self.run_search(Duration::ZERO)
            }
            Message::SearchLoaded(q, f, r) => {
                if q == self.search.query && f == self.search.filter {
                    self.search_abort = None;
                    match r {
                        Ok(res) => self.search.results = Some(Load::Ready(res)),
                        Err(e) => {
                            self.search.results = Some(Load::Failed(e.clone()));
                            return self.fail(e);
                        }
                    }
                }
                self.want_images()
            }
            Message::ImageLoaded(key, r) => {
                match r {
                    Ok(d) => self.images.insert(key, d),
                    Err(e) => {
                        tracing::debug!("carátula no disponible: {e}");
                        self.images.fail(key);
                    }
                }
                Task::none()
            }
            Message::ToggleSaved(uri, save) => self.with_api(
                move |api| async move {
                    let r = if save {
                        api.library_save(std::slice::from_ref(&uri)).await
                    } else {
                        api.library_remove(std::slice::from_ref(&uri)).await
                    };
                    (uri, r)
                },
                move |(uri, r)| Message::SaveDone(uri, save, r),
            ),
            Message::SaveDone(uri, save, r) => {
                if let Err(e) = r {
                    return self.fail(e);
                }
                if let Some((_, Load::Ready(Detail::Album(a)))) = &mut self.detail
                    && a.album.uri == uri
                {
                    a.saved = Some(save);
                }
                if let Some(m) = &mut self.menu
                    && m.item.uri == uri
                {
                    m.saved = Some(save);
                }
                // La biblioteca cambió: se vuelve a leer al abrirla.
                self.library.clear();
                self.info(if save {
                    copy::t().library.saved
                } else {
                    copy::t().library.removed
                });
                Task::none()
            }

            Message::PlayContext(context, start_at) => {
                let target = PlayTarget::Context { context, start_at };
                self.play(target)
            }
            Message::PlayTracks(uris) => {
                let uris: Vec<_> = uris.into_iter().take(MAX_PLAY_URIS).collect();
                if uris.is_empty() {
                    return Task::none();
                }
                self.play(PlayTarget::Tracks(uris))
            }
            Message::PlayLiked { start, shuffle } => self.play_liked(start, shuffle),
            Message::PlayPause => {
                let Some(s) = self.playback() else {
                    return Task::none();
                };
                let cmd = if s.status == PlaybackStatus::Playing {
                    PlaybackCommand::Pause
                } else {
                    PlaybackCommand::Play(None)
                };
                self.command(cmd)
            }
            Message::Transport(PlaybackCommand::Previous) => self.previous(),
            Message::Transport(cmd) => self.command(cmd),
            Message::CommandDone(r) => match r {
                Ok(()) if self.route() == Route::Remote => {
                    Task::perform(tokio::time::sleep(Duration::from_millis(700)), |()| {
                        Message::PollRemote
                    })
                }
                Ok(()) => Task::none(),
                Err(e) => self.fail(e),
            },
            Message::SeekChanged(v) => {
                self.seek_preview = Some(v);
                Task::none()
            }
            Message::SeekReleased => {
                let Some(ms) = self.seek_preview.take() else {
                    return Task::none();
                };
                let to = Duration::from_millis(ms.max(0.0) as u64);
                let route = self.route();
                let state = match route {
                    Route::Local => Some(&mut self.local.state),
                    Route::Remote => self.remote.state.as_mut(),
                };
                if let Some(s) = state
                    && let Some(p) = &mut s.position
                {
                    *p = PositionSync {
                        position: to,
                        at_unix_ms: now_unix_ms(),
                        speed: p.speed,
                    };
                }
                self.command(PlaybackCommand::Seek(to))
            }
            Message::VolumeChanged(v) => {
                self.volume_preview = Some(v);
                Task::none()
            }
            Message::VolumeReleased => {
                let Some(v) = self.volume_preview.take() else {
                    return Task::none();
                };
                let v = v.clamp(0.0, 100.0) as u8;
                self.set_volume_local(v);
                self.command(PlaybackCommand::SetVolume(v))
            }
            Message::ToggleShuffle => {
                let on = self.playback().is_some_and(|s| s.shuffle);
                self.command(PlaybackCommand::SetShuffle(!on))
            }
            Message::CycleRepeat => {
                let next = self.playback().map(|s| s.repeat.next()).unwrap_or_default();
                self.command(PlaybackCommand::SetRepeat(next))
            }
            Message::StartEngine => self.start_engine(),
            Message::EngineStarted(r) => match r {
                Ok(h) => {
                    self.engine_state = EngineState::Running;
                    if let Some(api) = &self.api {
                        self.controller = Some(PlaybackController::new(
                            api.clone(),
                            Some(h.engine.clone()),
                            self.cfg.playback.device_name.clone(),
                        ));
                    }
                    self.engine = Some(h);
                    Task::none()
                }
                Err(e) => {
                    let task = self.fail(Error::Playback(e.clone()));
                    self.engine_state = EngineState::Failed(e);
                    task
                }
            },
            Message::Engine(ev) => self.engine_event(ev),
            Message::PollRemote => self.with_api(
                |api| async move { api.player().await },
                Message::RemotePolled,
            ),
            Message::RemotePolled(r) => match r {
                Ok(Some((device, state))) => {
                    let changed = self
                        .remote
                        .state
                        .as_ref()
                        .and_then(|s| s.item.as_ref())
                        .map(|i| &i.uri)
                        != state.item.as_ref().map(|i| &i.uri);
                    self.remote.device = device;
                    self.remote.state = Some(state);
                    if changed {
                        Task::batch([
                            self.refresh_remote_queue(),
                            self.want_images(),
                            self.dj_follow(),
                        ])
                    } else {
                        Task::none()
                    }
                }
                Ok(None) => {
                    self.remote = RemotePlayback::default();
                    Task::none()
                }
                Err(e) if e.is_transient() => {
                    tracing::debug!("estado remoto no disponible: {e}");
                    Task::none()
                }
                Err(e) => self.fail(e),
            },
            Message::RemoteQueue(r) => {
                match r {
                    Ok(q) => self.remote.queue = q,
                    Err(e) => tracing::debug!("cola remota no disponible: {e}"),
                }
                self.want_images()
            }
            Message::LoadDevices => {
                self.devices = Some(Load::Loading(Instant::now()));
                self.with_api(
                    |api| async move { api.devices().await },
                    Message::DevicesLoaded,
                )
            }
            Message::DevicesLoaded(r) => {
                match r {
                    Ok(d) => self.devices = Some(Load::Ready(d)),
                    Err(e) => {
                        self.devices = Some(Load::Failed(e.clone()));
                        return self.fail(e);
                    }
                }
                Task::none()
            }
            Message::Transfer(id) => self
                .with_api(
                    move |api| async move { api.transfer(&id, true).await },
                    Message::CommandDone,
                )
                .chain(Task::done(Message::LoadDevices)),
            Message::ActivateLocal => match &self.engine {
                Some(h) => {
                    let engine = h.engine.clone();
                    Task::perform(
                        async move { engine.execute(PlaybackCommand::Activate).await },
                        |r| Message::CommandDone(r.map_err(Error::from)),
                    )
                }
                None => Task::none(),
            },
            Message::Tick | Message::LoaderTick => Task::none(),

            Message::OpenMenu(item) => self.open_menu(*item),
            Message::MenuSaved(uri, r) => {
                if let (Some(m), Ok(v)) = (&mut self.menu, r)
                    && m.item.uri == uri
                {
                    m.saved = v.first().copied();
                }
                Task::none()
            }
            Message::MenuPlaylists(r) => {
                if let Some(m) = &mut self.menu {
                    m.picking = Some(match r {
                        Ok(v) => Load::Ready(v),
                        Err(e) => Load::Failed(e),
                    });
                }
                Task::none()
            }
            Message::MenuAction(a) => self.menu_action(a),
            Message::CloseMenu => {
                self.menu = None;
                Task::none()
            }

            Message::Setting(field, value) => {
                let f = &mut self.form;
                match field {
                    SettingField::ClientId => f.client_id = value,
                    SettingField::SoloistBinary => f.soloist_binary = value,
                    SettingField::ApiKey => f.api_key = value,
                    SettingField::DeviceName => f.device_name = value,
                    SettingField::ExternalWs => f.external_ws = value,
                }
                Task::none()
            }
            Message::SetEngineKind(k) => {
                self.cfg.playback.engine = k;
                self.save_config();
                self.restart_engine()
            }
            Message::SetSoloistMode(m) => {
                self.cfg.playback.mode = m;
                self.save_config();
                Task::none()
            }
            Message::SaveEngineSettings => self.save_engine_settings(),
            Message::SaveApiKey => {
                let key = std::mem::take(&mut self.form.api_key);
                let key = key.trim().to_owned();
                if key.is_empty() {
                    return Task::none();
                }
                let Some(store) = self.store.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || store.0.save(KEY_SOLOIST_API, &key))
                            .await
                            .map_err(|e| e.to_string())?
                            .map_err(|e| e.to_string())
                    },
                    Message::ApiKeySaved,
                )
            }
            Message::ApiKeySaved(r) => match r {
                Ok(()) => {
                    self.has_api_key = true;
                    let persistent = self.store.as_ref().is_some_and(|s| s.0.persistent());
                    self.info(if persistent {
                        copy::t().notices.key_in_keyring
                    } else {
                        copy::t().notices.key_for_session
                    });
                    self.restart_engine()
                }
                Err(e) => self.fail(Error::Storage(e)),
            },
            Message::SetReduceMotion(on) => {
                self.cfg.appearance.reduce_motion = on;
                self.save_config();
                Task::none()
            }
            Message::SetLightTheme(on) => {
                self.cfg.appearance.theme = if on {
                    ThemeKind::Light
                } else {
                    ThemeKind::Dark
                };
                jack45_ui::theme::set_mode(self.cfg.appearance.theme.mode());
                self.save_config();
                Task::none()
            }
            Message::SetLanguage(lang) => {
                self.cfg.appearance.language = Some(lang.into());
                copy::set_lang(lang);
                self.save_config();
                Task::none()
            }
            Message::SetShowQueue(on) => {
                self.cfg.appearance.show_queue = on;
                self.save_config();
                if on {
                    Task::batch([self.refresh_remote_queue(), self.want_images()])
                } else {
                    Task::none()
                }
            }
            Message::OpenUrl(url) => {
                open_external(&url);
                Task::none()
            }
            Message::OpenLicenses => Task::perform(
                async {
                    tokio::task::spawn_blocking(crate::legal::open)
                        .await
                        .map_err(|e| e.to_string())?
                },
                Message::LicensesOpened,
            ),
            Message::LicensesOpened(r) => {
                if let Err(e) = r {
                    tracing::warn!("licencias: {e}");
                    self.notice = Some(Notice {
                        text: copy::t().notices.licenses_failed.into(),
                        warning: true,
                        action: None,
                    });
                }
                Task::none()
            }

            Message::Shortcut(s) => self.shortcut(s),
            Message::WindowResized(size) => {
                // En mini, el tamaño que se guarda es el de la ventana normal.
                if self.mini.is_none() {
                    self.window_size = size;
                }
                Task::none()
            }
            Message::ToggleMini => self.toggle_mini(),
            Message::RefreshQueue => self.refresh_remote_queue(),
            Message::DjStart => {
                if matches!(self.dj, DjState::Loading(_)) {
                    return Task::none();
                }
                self.dj = DjState::Loading(Instant::now());
                let me = self.profile.as_ref().map(|p| p.id.clone());
                let rng = Rng::from_clock();
                self.with_api(move |api| dj::load_pool(api, me, rng), Message::DjLoaded)
            }
            Message::DjLoaded(r) => {
                if !matches!(self.dj, DjState::Loading(_)) {
                    // Se detuvo mientras cargaba.
                    return Task::none();
                }
                match r {
                    Ok(pool) => {
                        // Siempre una cola nueva; la última queda detrás.
                        let past = self
                            .dj_last
                            .as_ref()
                            .map(|m| m.sets.clone())
                            .unwrap_or_default();
                        match DjRun::start(pool, Rng::from_clock(), past) {
                            Some(run) => {
                                self.dj = DjState::On(Box::new(run));
                                Task::batch([self.dj_play(), self.dj_remember()])
                            }
                            None => {
                                self.dj = DjState::Failed(Error::NotFound);
                                Task::none()
                            }
                        }
                    }
                    Err(Error::NotFound) => {
                        self.dj = DjState::Failed(Error::NotFound);
                        Task::none()
                    }
                    Err(e) => {
                        self.dj = DjState::Failed(e.clone());
                        self.fail(e)
                    }
                }
            }
            Message::DjAnotherSet => {
                let DjState::On(run) = &self.dj else {
                    return Task::none();
                };
                match run.next_start() {
                    // El set pasa a ser el actual cuando suena (`dj_follow`).
                    Some(at) => self.dj_play_at(at, Duration::ZERO),
                    None => {
                        self.dj_say(copy::t().dj.ran_out_notice);
                        Task::none()
                    }
                }
            }
            Message::DjStop => {
                self.dj = DjState::Off;
                Task::none()
            }
            Message::DjPlayAt(i) => self.dj_play_at(i, Duration::ZERO),
            Message::DjMemoryLoaded(m) => {
                if let Some(m) = m
                    && self.dj_last.is_none()
                    && self.profile.as_ref().is_some_and(|p| p.id == m.user)
                {
                    self.dj_last = Some(*m);
                }
                Task::none()
            }
            Message::Media(key, source) => self.media_key(key, source),
            Message::MediaReady(link) => {
                self.media = Some(link);
                // Que reciba el estado actual aunque no haya cambiado.
                self.media_sent = None;
                Task::none()
            }
            #[cfg(windows)]
            Message::NativeWindow(hwnd) => {
                self.native_window = hwnd;
                Task::none()
            }
            Message::WindowFocused(focused) => {
                self.focused = focused;
                if focused {
                    self.minimized = false;
                    if self.phase == Phase::Ready && self.route() == Route::Remote {
                        return Task::done(Message::PollRemote);
                    }
                    Task::none()
                } else {
                    window::latest()
                        .and_then(window::is_minimized)
                        .map(Message::Minimized)
                }
            }
            Message::Minimized(m) => {
                self.minimized = m.unwrap_or(false);
                Task::none()
            }
            Message::CloseRequested => {
                // El desinstalador no guarda nada: recrearía la configuración.
                if let Some(u) = &self.uninstall {
                    return u.close();
                }
                self.cfg.window.width = self.window_size.width;
                self.cfg.window.height = self.window_size.height;
                self.save_config();
                match self.engine.take() {
                    Some(h) => {
                        Task::perform(async move { h.engine.shutdown().await }, |()| Message::Exit)
                    }
                    None => Task::done(Message::Exit),
                }
            }
            Message::Exit => iced::exit(),
            Message::DismissNotice => {
                self.notice = None;
                Task::none()
            }
            Message::Setup(m) => self.setup_update(m),
            Message::Uninstall(m) => self.uninstall_update(m),
            Message::ShowLegal(doc) => self.show_legal(doc),
            Message::CheckLegal(doc, on) => {
                self.consent.check(doc, on);
                Task::none()
            }
            Message::AcceptLegal => self.accept_legal(),
        }
    }

    // ---- Sesión ----

    fn booted(&mut self, b: Boot) -> Task<Message> {
        // `scripts/bench.sh` usa esta línea para medir el arranque completo.
        tracing::info!(
            "listo para usar en {} ms",
            self.boot_started.elapsed().as_millis()
        );
        self.has_api_key = b.has_api_key;
        if let Some(problem) = &b.keyring_problem {
            tracing::warn!("llavero no disponible: {problem}");
            self.notice = Some(Notice {
                text: copy::t().common.session_only.into(),
                warning: true,
                action: None,
            });
        }
        self.keyring_problem = b.keyring_problem;
        self.store = Some(b.store);
        if let Some(setup) = &mut self.setup {
            setup.existing_session =
                b.refresh_token.is_some() && !self.cfg.spotify.client_id.trim().is_empty();
            self.phase = Phase::Setup;
            return Task::none();
        }
        if !self.cfg.legal.is_current() {
            // Nada se conecta con Spotify hasta que se acepten.
            self.consent.session = b.refresh_token;
            self.phase = Phase::Consent;
            return Task::none();
        }
        self.resume(b.refresh_token)
    }

    /// Entra con la sesión guardada o, si no hay, a la bienvenida.
    fn resume(&mut self, refresh_token: Option<Secret>) -> Task<Message> {
        let client_id = self.cfg.spotify.client_id.trim().to_owned();
        match (refresh_token, self.store.clone()) {
            (Some(rt), Some(store)) if !client_id.is_empty() => {
                let oauth = OAuthClient::with_token_url(
                    self.http.clone(),
                    client_id,
                    crate::dev::token_url(),
                );
                let session = Arc::new(Session::restore(oauth, store.0, rt.0));
                self.enter_session(session)
            }
            _ => {
                self.phase = Phase::SignedOut;
                Task::none()
            }
        }
    }

    fn connect(&mut self) -> Task<Message> {
        if !self.cfg.legal.is_current() {
            return Task::none();
        }
        let client_id = self.form.client_id.trim().to_owned();
        if client_id.is_empty() {
            return self.fail(AuthError::MissingClientId.into());
        }
        if self.cfg.spotify.client_id != client_id {
            self.cfg.spotify.client_id = client_id.clone();
            self.save_config();
        }
        let port = self.cfg.spotify.callback_port;
        self.login = Some(LoginWait {
            url: String::new(),
            since: Instant::now(),
        });
        Task::perform(
            async move {
                let p = PendingLogin::begin(&client_id, port, REQUESTED_SCOPES).await?;
                Ok(LoginTicket {
                    url: p.authorize_url.to_string(),
                    pending: Arc::new(Mutex::new(Some(p))),
                })
            },
            Message::LoginReady,
        )
    }

    fn login_ready(&mut self, r: Result<LoginTicket, Error>) -> Task<Message> {
        let ticket = match r {
            Ok(t) => t,
            Err(e) => {
                self.login = None;
                return self.fail(e);
            }
        };
        let Some(store) = self.store.clone() else {
            return Task::none();
        };
        let pending = ticket.pending.lock().ok().and_then(|mut p| p.take());
        let Some(pending) = pending else {
            return Task::none();
        };
        open_external(&ticket.url);
        self.login = Some(LoginWait {
            url: ticket.url.clone(),
            since: Instant::now(),
        });
        let oauth = OAuthClient::with_token_url(
            self.http.clone(),
            self.cfg.spotify.client_id.clone(),
            crate::dev::token_url(),
        );
        let page = jack45_auth::CallbackPage {
            done: copy::t().notices.login_done,
            failed: copy::t().notices.login_failed,
        };
        let (task, handle) = Task::perform(
            async move {
                let tokens = pending.complete(&oauth, LOGIN_TIMEOUT, page).await?;
                let session = Session::from_login(oauth, store.0, tokens).await?;
                Ok(Arc::new(session))
            },
            Message::LoginDone,
        )
        .abortable();
        self.login_abort = Some(handle);
        task
    }

    fn enter_session(&mut self, session: Arc<Session>) -> Task<Message> {
        let api =
            SpotifyClient::with_base(self.http.clone(), crate::dev::api_base(), session.clone());
        self.library_caps = LibraryCapabilities::from_scopes(&session.scopes());
        self.controller = Some(PlaybackController::new(
            api.clone(),
            None,
            self.cfg.playback.device_name.clone(),
        ));
        self.api = Some(api);
        self.session = Some(session);
        self.phase = Phase::Ready;
        self.screen = Screen::Home;
        self.history.clear();
        let profile = self.with_api(|api| async move { api.me().await }, Message::ProfileLoaded);
        let home = self.load_home();
        let engine = self.start_engine();
        // SMTC necesita la ventana nativa.
        #[cfg(windows)]
        let native = window::latest()
            .then(|id| match id {
                Some(id) => window::run(id, |w| media::native_window(w)),
                None => Task::done(None),
            })
            .map(Message::NativeWindow);
        #[cfg(not(windows))]
        let native = Task::none();
        Task::batch([
            profile,
            home,
            engine,
            native,
            Task::done(Message::PollRemote),
        ])
    }

    fn signed_out(&mut self) -> Task<Message> {
        self.session = None;
        self.api = None;
        self.controller = None;
        self.engine = None;
        self.engine_state = EngineState::Off;
        self.profile = None;
        self.home = None;
        self.library.clear();
        self.detail = None;
        self.search = SearchState::default();
        self.local = LocalPlayback::default();
        self.remote = RemotePlayback::default();
        self.devices = None;
        self.menu = None;
        self.images.clear();
        self.dj = DjState::Off;
        self.dj_last = None;
        self.media = None;
        self.media_sent = None;
        self.phase = Phase::SignedOut;
        self.screen = Screen::Home;
        self.history.clear();
        // La caché de audio de Soloist que administra Jack45 se borra al
        // desconectar; la vinculación (data dir) se conserva. La última
        // cola de DJ Jack también se borra: es lo que escuchaba la cuenta.
        let cache = self.paths.as_ref().map(|p| p.soloist_cache.clone());
        let dj_memory = self.paths.as_ref().map(|p| p.dj_memory.clone());
        Task::perform(
            async move {
                if let Some(dir) = cache
                    && let Err(e) = tokio::fs::remove_dir_all(&dir).await
                    && e.kind() != std::io::ErrorKind::NotFound
                {
                    tracing::warn!("no se pudo borrar la caché de Soloist: {e}");
                }
                if let Some(path) = dj_memory {
                    dj::forget_memory(path).await;
                }
            },
            |()| Message::LoaderTick,
        )
    }

    // ---- Motor de reproducción ----

    fn start_engine(&mut self) -> Task<Message> {
        if self.api.is_none() || self.engine.is_some() {
            return Task::none();
        }
        let pb = &self.cfg.playback;
        if pb.engine == EngineKind::Remote {
            self.engine_state = EngineState::Off;
            return Task::none();
        }
        let mode = match pb.mode {
            SoloistModeKind::External => match pb.external_ws {
                Some(addr) => Ok(SoloistMode::External(addr)),
                None => Err(EngineNeeds::Address),
            },
            SoloistModeKind::Managed => {
                let (Some(binary), Some(paths)) = (pb.soloist_binary.clone(), self.paths.as_ref())
                else {
                    self.engine_state = EngineState::NotConfigured(EngineNeeds::Program);
                    return Task::none();
                };
                if !self.has_api_key {
                    self.engine_state = EngineState::NotConfigured(EngineNeeds::ApiKey);
                    return Task::none();
                }
                Ok(SoloistMode::Managed(SoloistLaunch {
                    binary,
                    device_name: pb.device_name.clone(),
                    api_key: String::new(),
                    data_dir: paths.soloist_data.clone(),
                    cache_dir: paths.soloist_cache.clone(),
                    cache_size_mb: pb.cache_size_mb,
                    initial_volume: pb.initial_volume,
                }))
            }
        };
        let mode = match mode {
            Ok(m) => m,
            Err(needs) => {
                self.engine_state = EngineState::NotConfigured(needs);
                return Task::none();
            }
        };
        let Some(store) = self.store.clone() else {
            return Task::none();
        };
        self.engine_state = EngineState::Starting(Instant::now());
        let id = self.next_engine_id;
        self.next_engine_id += 1;
        Task::perform(
            async move {
                let mode = match mode {
                    SoloistMode::Managed(mut launch) => {
                        let key =
                            tokio::task::spawn_blocking(move || store.0.load(KEY_SOLOIST_API))
                                .await
                                .map_err(|e| PlaybackError::EngineStart(e.to_string()))?
                                .map_err(|e| PlaybackError::EngineStart(e.to_string()))?;
                        let Some(key) = key else {
                            return Err(PlaybackError::EngineNotConfigured);
                        };
                        launch.api_key = key;
                        SoloistMode::Managed(launch)
                    }
                    other => other,
                };
                let engine = SoloistEngine::start(mode).await?;
                Ok(EngineHandle {
                    id,
                    engine: Arc::new(engine),
                })
            },
            Message::EngineStarted,
        )
    }

    fn restart_engine(&mut self) -> Task<Message> {
        let old = self.engine.take();
        self.local = LocalPlayback::default();
        if let Some(api) = &self.api {
            self.controller = Some(PlaybackController::new(
                api.clone(),
                None,
                self.cfg.playback.device_name.clone(),
            ));
        }
        let stop = match old {
            Some(h) => Task::perform(async move { h.engine.shutdown().await }, |()| {
                Message::LoaderTick
            }),
            None => Task::none(),
        };
        stop.chain(Task::done(Message::StartEngine))
    }

    fn engine_event(&mut self, ev: PlaybackEvent) -> Task<Message> {
        match ev {
            PlaybackEvent::Link(l) => self.local.link = l,
            PlaybackEvent::State(s) => {
                self.local.state = s;
                return Task::batch([self.want_images(), self.dj_follow()]);
            }
            PlaybackEvent::Position(p) => self.local.state.position = Some(p),
            PlaybackEvent::Queue(q) => {
                self.local.queue = q;
                return self.want_images();
            }
            PlaybackEvent::Volume(v) => self.local.state.volume = Some(v),
            PlaybackEvent::Disconnected(e) => {
                tracing::info!("motor desconectado: {e}");
                self.local.link.logged_in = false;
                self.notice = Some(Notice {
                    text: copy::error_message(&Error::Playback(e)).into(),
                    warning: false,
                    action: None,
                });
            }
            PlaybackEvent::Stopped(e) => {
                self.engine = None;
                self.local = LocalPlayback::default();
                if let Some(api) = &self.api {
                    self.controller = Some(PlaybackController::new(
                        api.clone(),
                        None,
                        self.cfg.playback.device_name.clone(),
                    ));
                }
                let task = self.fail(Error::Playback(e.clone()));
                self.engine_state = EngineState::Failed(e);
                return task;
            }
        }
        Task::none()
    }

    fn set_volume_local(&mut self, v: u8) {
        match self.route() {
            Route::Local => self.local.state.volume = Some(v),
            Route::Remote => {
                if let Some(s) = &mut self.remote.state {
                    s.volume = Some(v);
                }
            }
        }
    }

    fn play(&mut self, target: PlayTarget) -> Task<Message> {
        let Some(c) = self.controller.clone() else {
            return Task::none();
        };
        self.dj_leads = false;
        let prefer_local = self.local_linked();
        Task::perform(
            async move { c.play(&target, prefer_local).await },
            Message::CommandDone,
        )
    }

    /// Pone a sonar el set actual y muestra lo que dice Jack.
    fn dj_play(&mut self) -> Task<Message> {
        let DjState::On(run) = &self.dj else {
            return Task::none();
        };
        let at = run.now_start();
        if let Some(intro) = run.now().map(|s| s.intro.clone()) {
            self.dj_say(&intro);
        }
        self.dj_play_at(at, Duration::ZERO)
    }

    /// Suena la lista de Jack desde `at` (ver `DjRun::order`), en el punto
    /// `position` de esa canción. Spotify documenta `offset` solo para
    /// álbumes y playlists: si lo rechaza, suena desde ahí sin lo anterior
    /// detrás, y `previous` se encarga de llegar a ello.
    fn dj_play_at(&mut self, at: usize, position: Duration) -> Task<Message> {
        let Some(c) = self.controller.clone() else {
            return Task::none();
        };
        let DjState::On(run) = &mut self.dj else {
            return Task::none();
        };
        let (uris, start) = run.order(at);
        if uris.is_empty() {
            return Task::none();
        }
        self.dj_leads = true;
        let prefer_local = self.local_linked();
        let target = move |uris, start| PlayTarget::TracksAt {
            uris,
            start,
            position,
        };
        Task::perform(
            async move {
                let rest = uris.get(start..).map(<[_]>::to_vec).unwrap_or_default();
                match c.play(&target(uris, start), prefer_local).await {
                    Err(Error::InvalidData(e)) if start > 0 && !rest.is_empty() => {
                        tracing::info!(
                            "Spotify no aceptó empezar a mitad de la lista ({e}); suena sin lo anterior detrás"
                        );
                        c.play(&target(rest, 0), prefer_local).await
                    }
                    r => r,
                }
            },
            Message::CommandDone,
        )
    }

    /// La sesión de Jack y la canción que suena, si la puso él. Si desde
    /// otro dispositivo se eligió un álbum o una playlist, ya no manda.
    fn dj_playing(&self) -> Option<(&DjRun, &SpotifyUri)> {
        let DjState::On(run) = &self.dj else {
            return None;
        };
        let s = self.playback().filter(|_| self.dj_leads)?;
        let elsewhere = s.context.as_ref().is_some_and(|c| {
            matches!(
                c.kind(),
                ItemKind::Album | ItemKind::Playlist | ItemKind::Artist
            )
        });
        let item = s.item.as_ref().filter(|_| !elsewhere)?;
        Some((run, &item.uri))
    }

    /// Si «anterior» tiene adónde ir.
    pub fn can_go_back(&self) -> bool {
        self.playback().is_some_and(|s| s.actions.skip_prev)
            || self
                .dj_playing()
                .is_some_and(|(run, uri)| run.can_go_back(uri))
    }

    /// Vuelve a la canción anterior: el botón, el atajo y la tecla
    /// multimedia pasan por aquí.
    fn previous(&mut self) -> Task<Message> {
        let engine_can = self.playback().is_some_and(|s| s.actions.skip_prev);
        let step = self.dj_playing().map_or(dj::Back::Engine, |(run, uri)| {
            run.back(uri, self.position(), engine_can)
        });
        match step {
            dj::Back::Engine => self.command(PlaybackCommand::Previous),
            dj::Back::Restart => self.seek_to(Duration::ZERO),
            dj::Back::PlayAt(i) => self.dj_play_at(i, Duration::ZERO),
        }
    }

    /// Guarda la cola de la sesión en curso: queda como la última.
    fn dj_remember(&mut self) -> Task<Message> {
        let (DjState::On(run), Some(profile)) = (&self.dj, &self.profile) else {
            return Task::none();
        };
        let memory = run.memory(&profile.id);
        self.dj_last = Some(memory.clone());
        match &self.paths {
            Some(paths) => Task::perform(dj::save_memory(paths.dj_memory.clone(), memory), |()| {
                Message::LoaderTick
            }),
            None => Task::none(),
        }
    }

    /// Lo que los controles del sistema deben mostrar.
    fn media_state(&self) -> MediaState {
        let caps = self.playback_caps();
        let s = self.playback();
        MediaState {
            track: s.and_then(|s| s.item.as_ref()).map(|i| MediaTrack {
                id: i.uri.id().to_owned(),
                title: i.name.clone(),
                artists: i.artists.clone(),
                album: i.album.clone(),
                art_url: jack45_core::model::best_artwork(&i.artwork, 300).map(|a| a.url.clone()),
                length: i.duration,
            }),
            playing: self.is_playing(),
            position: s.and_then(|s| s.position),
            can_control: caps.pause_resume,
            can_skip: caps.skip,
            can_seek: caps.seek,
        }
    }

    /// Avisa a los controles del sistema solo si algo cambió.
    fn sync_media(&mut self) {
        let Some(link) = &self.media else {
            return;
        };
        let state = self.media_state();
        if self.media_sent.as_ref() != Some(&state) {
            link.send(state.clone());
            self.media_sent = Some(state);
        }
    }

    /// Tecla multimedia o control del sistema.
    fn media_key(&mut self, key: MediaKey, source: MediaSource) -> Task<Message> {
        if self.phase != Phase::Ready {
            return Task::none();
        }
        let now = Instant::now();
        if let Some((k, s, at)) = self.last_media
            && k == key
            && s != source
            && now.duration_since(at) < MEDIA_ECHO
        {
            return Task::none();
        }
        self.last_media = Some((key, source, now));
        let playing = self.is_playing();
        match key {
            MediaKey::Toggle => self.update(Message::PlayPause),
            MediaKey::Play if !playing => self.command(PlaybackCommand::Play(None)),
            MediaKey::Pause | MediaKey::Stop if playing => self.command(PlaybackCommand::Pause),
            MediaKey::Play | MediaKey::Pause | MediaKey::Stop => Task::none(),
            MediaKey::Next => self.command(PlaybackCommand::Next),
            MediaKey::Previous => self.previous(),
            MediaKey::SeekBy(ms) => {
                let at = self.position();
                let d = Duration::from_millis(ms.unsigned_abs());
                let to = if ms >= 0 {
                    at + d
                } else {
                    at.saturating_sub(d)
                };
                self.seek_to(to)
            }
            MediaKey::SetPosition(to) => self.seek_to(to),
            MediaKey::Raise => window::latest().then(|id| match id {
                Some(id) => window::minimize(id, false).chain(window::gain_focus(id)),
                None => Task::none(),
            }),
        }
    }

    fn seek_to(&mut self, to: Duration) -> Task<Message> {
        self.seek_preview = Some(to.as_millis() as f32);
        self.update(Message::SeekReleased)
    }

    /// Lo que dice Jack: en su pantalla ya se lee en la tarjeta; en las
    /// demás, como aviso.
    fn dj_say(&mut self, text: &str) {
        if self.screen != Screen::Dj {
            self.info(text);
        }
    }

    /// Sigue la canción que suena: anuncia el set que empieza y, cuando la
    /// lista enviada se está por acabar, manda la que sigue.
    fn dj_follow(&mut self) -> Task<Message> {
        let Some(uri) = self.dj_playing().map(|(_, uri)| uri.clone()) else {
            return Task::none();
        };
        let DjState::On(run) = &mut self.dj else {
            return Task::none();
        };
        let change = run.follow(&uri);
        let mut tasks = Vec::new();
        if let Some(intro) = &change.started {
            self.dj_say(intro);
            tasks.push(self.dj_remember());
        }
        if change.ran_out {
            self.dj_say(copy::t().dj.ran_out_notice);
        }
        // Volver a mandar la lista reanuda la música: en pausa no se hace.
        if let Some(at) = change.extend.filter(|_| self.is_playing()) {
            tasks.push(self.dj_play_at(at, self.position()));
        }
        Task::batch(tasks)
    }

    /// Mini reproductor: la misma ventana, chica y siempre visible. Al salir
    /// vuelve al tamaño anterior y al nivel normal.
    fn toggle_mini(&mut self) -> Task<Message> {
        if self.phase != Phase::Ready {
            return Task::none();
        }
        self.menu = None;
        match self.mini.take() {
            None => {
                self.mini = Some(self.window_size);
                let shrink = window::latest().then(|id| match id {
                    Some(id) => window::set_min_size(id, Some(MINI_SIZE))
                        .chain(window::resize(id, MINI_SIZE))
                        .chain(window::set_level(id, window::Level::AlwaysOnTop)),
                    None => Task::none(),
                });
                Task::batch([shrink, self.want_images()])
            }
            Some(restore) => window::latest().then(move |id| match id {
                Some(id) => window::set_level(id, window::Level::Normal)
                    .chain(window::resize(id, restore))
                    .chain(window::set_min_size(id, Some(WINDOW_MIN))),
                None => Task::none(),
            }),
        }
    }

    /// Reproduce «Me gusta» como contexto, para que siga más allá de lo
    /// cargado. Spotify no documenta ese contexto para esta ruta: si lo
    /// rechaza, suenan las canciones ya cargadas (hasta `MAX_PLAY_URIS`).
    fn play_liked(&mut self, start: Option<usize>, shuffle: bool) -> Task<Message> {
        let Some(c) = self.controller.clone() else {
            return Task::none();
        };
        self.dj_leads = false;
        let loaded: Vec<SpotifyUri> = match self
            .library
            .get(&LibraryTab::Tracks)
            .and_then(Load::ready)
            .map(|d| &d.items)
        {
            Some(LibraryItems::Tracks(v)) => v.iter().map(|t| t.uri.clone()).collect(),
            _ => Vec::new(),
        };
        let mut rng = Rng::from_clock();
        let start =
            start.or_else(|| (shuffle && !loaded.is_empty()).then(|| rng.below(loaded.len())));
        let start_at = start.and_then(|i| loaded.get(i).cloned());
        let mut fallback: Vec<SpotifyUri> = if shuffle {
            let mut v = loaded.clone();
            rng.shuffle(&mut v);
            if let Some(first) = &start_at {
                v.retain(|u| u != first);
                v.insert(0, first.clone());
            }
            v
        } else {
            loaded.iter().skip(start.unwrap_or(0)).cloned().collect()
        };
        fallback.truncate(MAX_PLAY_URIS);
        let user_id = self.profile.as_ref().map(|p| p.id.clone());
        let prefer_local = self.local_linked();
        Task::perform(
            async move {
                let as_context = match user_id {
                    Some(user_id) => {
                        c.play(&PlayTarget::Liked { user_id, start_at }, prefer_local)
                            .await
                    }
                    None => Err(Error::NotFound),
                };
                match as_context {
                    Ok(()) => {}
                    Err(Error::InvalidData(_) | Error::NotFound | Error::PermissionDenied(_))
                        if !fallback.is_empty() =>
                    {
                        tracing::info!(
                            "«Me gusta» como contexto no resultó; suenan las canciones cargadas"
                        );
                        c.play(&PlayTarget::Tracks(fallback), prefer_local).await?;
                    }
                    Err(e) => return Err(e),
                }
                if shuffle {
                    // Después de reproducir, el dispositivo elegido ya es el
                    // activo y la Web API le llega en ambas rutas.
                    c.command(Route::Remote, PlaybackCommand::SetShuffle(true))
                        .await?;
                }
                Ok(())
            },
            Message::CommandDone,
        )
    }

    fn command(&mut self, cmd: PlaybackCommand) -> Task<Message> {
        let Some(c) = self.controller.clone() else {
            return Task::none();
        };
        let route = self.route();
        Task::perform(
            async move { c.command(route, cmd).await },
            Message::CommandDone,
        )
    }

    fn refresh_remote_queue(&self) -> Task<Message> {
        if !self.cfg.appearance.show_queue || self.route() != Route::Remote {
            return Task::none();
        }
        self.with_api(|api| async move { api.queue().await }, Message::RemoteQueue)
    }

    // ---- Navegación y datos ----

    fn navigate(&mut self, screen: Screen, push: bool) -> Task<Message> {
        if self.phase != Phase::Ready {
            return Task::none();
        }
        self.menu = None;
        if push && self.screen != screen {
            self.history.push(self.screen.clone());
            if self.history.len() > 50 {
                self.history.remove(0);
            }
        }
        self.screen = screen.clone();
        self.viewport = ListViewport {
            offset_y: 0.0,
            height: self.viewport.height,
        };
        let load = match &screen {
            Screen::Home => match &self.home {
                Some(Load::Ready(_)) | Some(Load::Loading(_)) => Task::none(),
                _ => self.load_home(),
            },
            Screen::Library(tab) => match self.library.get(tab) {
                Some(Load::Ready(_)) | Some(Load::Loading(_)) => Task::none(),
                _ => self.load_library(*tab, None),
            },
            Screen::Album(_) | Screen::Playlist(_) | Screen::Artist(_) => self.load_detail(screen),
            Screen::Devices => Task::done(Message::LoadDevices),
            Screen::Search => operation::focus(Id::new(SEARCH_INPUT)),
            Screen::NowPlaying | Screen::Settings | Screen::Dj | Screen::Legal(_) => Task::none(),
        };
        Task::batch([
            operation::snap_to(Id::new(MAIN_SCROLL), scrollable::RelativeOffset::START),
            load,
            self.want_images(),
        ])
    }

    fn load_home(&mut self) -> Task<Message> {
        self.home = Some(Load::Loading(Instant::now()));
        let caps = self.library_caps;
        self.with_api(
            move |api| async move {
                let recent = async {
                    if caps.recently_played {
                        api.recently_played().await
                    } else {
                        Ok(Vec::new())
                    }
                };
                let top = async {
                    if caps.top_items {
                        api.top_tracks().await
                    } else {
                        Ok(Vec::new())
                    }
                };
                let playlists = async { api.my_playlists(0).await.map(|p| p.items) };
                let (recent, top, playlists) = futures::join!(recent, top, playlists);
                Box::new(HomeData {
                    recent,
                    top,
                    playlists,
                })
            },
            Message::HomeLoaded,
        )
    }

    fn load_library(&mut self, tab: LibraryTab, cursor: Option<Cursor>) -> Task<Message> {
        let append = cursor.is_some();
        if !append {
            self.library.insert(tab, Load::Loading(Instant::now()));
        }
        self.with_api(
            move |api| async move { library_page(&api, tab, cursor).await },
            move |r| Message::LibraryLoaded(tab, append, r),
        )
    }

    fn load_detail(&mut self, screen: Screen) -> Task<Message> {
        self.detail = Some((screen.clone(), Load::Loading(Instant::now())));
        let check_saved = self.library_caps.read_saved;
        let key = screen.clone();
        self.with_api(
            move |api| async move { load_detail(&api, screen, check_saved).await },
            move |r| Message::DetailLoaded(key, r),
        )
    }

    /// Lista virtualizada de la pantalla actual: largo y si quedan páginas.
    pub fn main_list_len(&self) -> usize {
        match &self.screen {
            Screen::Library(tab) => self
                .library
                .get(tab)
                .and_then(Load::ready)
                .map_or(0, |d| d.items.len()),
            Screen::Playlist(_) | Screen::Album(_) => match self.detail.as_ref() {
                Some((_, Load::Ready(Detail::Playlist(p)))) => p.tracks.len(),
                Some((_, Load::Ready(Detail::Album(a)))) => a.tracks.len(),
                _ => 0,
            },
            _ => 0,
        }
    }

    fn visible_rows(&self) -> std::ops::Range<usize> {
        visible_range(
            self.main_list_len(),
            ROW,
            self.viewport.offset_y,
            self.viewport.height,
            OVERSCAN,
        )
    }

    fn maybe_load_more(&mut self) -> Task<Message> {
        let len = self.main_list_len();
        if len == 0 || self.visible_rows().end + 20 < len {
            return Task::none();
        }
        self.load_more()
    }

    fn load_more(&mut self) -> Task<Message> {
        match self.screen.clone() {
            Screen::Library(tab) => {
                let Some(data) = self.library.get_mut(&tab).and_then(Load::ready_mut) else {
                    return Task::none();
                };
                if data.loading_more {
                    return Task::none();
                }
                let Some(cursor) = data.next.clone() else {
                    return Task::none();
                };
                data.loading_more = true;
                self.load_library(tab, Some(cursor))
            }
            Screen::Playlist(uri) => {
                let Some((_, Load::Ready(Detail::Playlist(p)))) = &mut self.detail else {
                    return Task::none();
                };
                if p.loading_more {
                    return Task::none();
                }
                let Some(offset) = p.next else {
                    return Task::none();
                };
                p.loading_more = true;
                self.with_api(
                    {
                        let uri = uri.clone();
                        move |api| async move { api.playlist_tracks(&uri, offset).await }
                    },
                    move |r| Message::PlaylistMore(uri, r),
                )
            }
            _ => Task::none(),
        }
    }

    fn run_search(&mut self, debounce: Duration) -> Task<Message> {
        if let Some(h) = self.search_abort.take() {
            h.abort();
        }
        let q = self.search.query.trim().to_owned();
        if q.is_empty() {
            self.search.results = None;
            return Task::none();
        }
        let filter = self.search.filter;
        let raw = self.search.query.clone();
        self.search.results = Some(Load::Loading(Instant::now()));
        let (task, handle) = self
            .with_api(
                move |api| async move {
                    tokio::time::sleep(debounce).await;
                    let types: Vec<SearchType> = filter.into_iter().collect();
                    api.search(&q, &types, 0).await
                },
                move |r| Message::SearchLoaded(raw, filter, r),
            )
            .abortable();
        self.search_abort = Some(handle);
        task
    }

    /// Carátulas que hacen falta para lo visible; se piden las que faltan.
    fn want_images(&mut self) -> Task<Message> {
        let mut keys: Vec<Key> = Vec::new();
        let mut push = |images: &[jack45_core::model::Artwork], size| {
            if let Some(k) = Key::for_artwork(images, size) {
                keys.push(k);
            }
        };
        if let Some(item) = self.playback().and_then(|s| s.item.as_ref()) {
            push(&item.artwork, CoverSize::Row);
            if self.screen == Screen::NowPlaying {
                push(&item.artwork, CoverSize::Large);
            }
            if self.mini.is_some() {
                push(&item.artwork, CoverSize::Card);
            }
        }
        if self.cfg.appearance.show_queue {
            for e in self.queue().upcoming.iter().take(30) {
                push(&e.item.artwork, CoverSize::Row);
            }
        }
        let rows = self.visible_rows();
        match &self.screen {
            Screen::Home => {
                if let Some(Load::Ready(h)) = &self.home {
                    if let Ok(r) = &h.recent {
                        for t in r.iter().take(10) {
                            push(album_art(&t.track), CoverSize::Row);
                        }
                    }
                    if let Ok(t) = &h.top {
                        for t in t.iter().take(10) {
                            push(album_art(t), CoverSize::Row);
                        }
                    }
                    if let Ok(p) = &h.playlists {
                        for p in p.iter().take(12) {
                            push(&p.artwork, CoverSize::Card);
                        }
                    }
                }
            }
            Screen::Search => {
                if let Some(Load::Ready(r)) = &self.search.results {
                    for t in &r.tracks {
                        push(album_art(t), CoverSize::Row);
                    }
                    for a in &r.albums {
                        push(&a.artwork, CoverSize::Card);
                    }
                    for a in &r.artists {
                        push(&a.artwork, CoverSize::Card);
                    }
                    for p in &r.playlists {
                        push(&p.artwork, CoverSize::Card);
                    }
                    for s in &r.shows {
                        push(&s.artwork, CoverSize::Card);
                    }
                    for e in &r.episodes {
                        push(&e.artwork, CoverSize::Card);
                    }
                }
            }
            Screen::Library(tab) => {
                if let Some(d) = self.library.get(tab).and_then(Load::ready) {
                    for i in rows {
                        match &d.items {
                            LibraryItems::Playlists(v) => {
                                v.get(i).map(|x| push(&x.artwork, CoverSize::Row))
                            }
                            LibraryItems::Tracks(v) => {
                                v.get(i).map(|x| push(album_art(x), CoverSize::Row))
                            }
                            LibraryItems::Albums(v) => {
                                v.get(i).map(|x| push(&x.artwork, CoverSize::Row))
                            }
                            LibraryItems::Artists(v) => {
                                v.get(i).map(|x| push(&x.artwork, CoverSize::Row))
                            }
                            LibraryItems::Shows(v) => {
                                v.get(i).map(|x| push(&x.artwork, CoverSize::Row))
                            }
                            LibraryItems::Episodes(v) => {
                                v.get(i).map(|x| push(&x.artwork, CoverSize::Row))
                            }
                        };
                    }
                }
            }
            Screen::Album(_) | Screen::Playlist(_) | Screen::Artist(_) => {
                match self.detail.as_ref().and_then(|(_, l)| l.ready()) {
                    Some(Detail::Album(a)) => push(&a.album.artwork, CoverSize::Large),
                    Some(Detail::Playlist(p)) => {
                        push(&p.playlist.artwork, CoverSize::Large);
                        for i in rows {
                            if let Some(t) = p.tracks.get(i) {
                                push(album_art(t), CoverSize::Row);
                            }
                        }
                    }
                    Some(Detail::Artist(a)) => {
                        push(&a.artist.artwork, CoverSize::Large);
                        for al in a.albums.iter().chain(&a.singles) {
                            push(&al.artwork, CoverSize::Card);
                        }
                    }
                    None => {}
                }
            }
            Screen::NowPlaying
            | Screen::Devices
            | Screen::Settings
            | Screen::Dj
            | Screen::Legal(_) => {}
        }
        let fetch = self.images.want(keys);
        if fetch.is_empty() {
            return Task::none();
        }
        let permits = self.images.permits();
        Task::batch(fetch.into_iter().map(|k| {
            let http = self.http.clone();
            let permits = permits.clone();
            let key = k.clone();
            Task::perform(images::fetch(http, permits, k), move |r| {
                Message::ImageLoaded(key, r)
            })
        }))
    }

    // ---- Menú contextual ----

    fn open_menu(&mut self, item: MenuItem) -> Task<Message> {
        let uri = item.uri.clone();
        self.menu = Some(MenuState {
            item,
            saved: None,
            picking: None,
        });
        let savable = matches!(
            uri.kind(),
            ItemKind::Track | ItemKind::Album | ItemKind::Episode | ItemKind::Show
        );
        if !(self.library_caps.read_saved && savable) {
            return Task::none();
        }
        self.with_api(
            move |api| async move {
                let r = api.library_contains(std::slice::from_ref(&uri)).await;
                (uri, r)
            },
            |(uri, r)| Message::MenuSaved(uri, r),
        )
    }

    fn menu_action(&mut self, action: MenuAction) -> Task<Message> {
        let Some(menu) = self.menu.clone() else {
            return Task::none();
        };
        let item = menu.item;
        let close = |app: &mut Self| app.menu = None;
        match action {
            MenuAction::Play => {
                close(self);
                let ctx = item
                    .context
                    .filter(|c| matches!(c.kind(), ItemKind::Album | ItemKind::Playlist));
                match (ctx, item.uri.kind()) {
                    (Some(c), _) => self.update(Message::PlayContext(c, Some(item.uri))),
                    (None, ItemKind::Track | ItemKind::Episode) => {
                        self.update(Message::PlayTracks(vec![item.uri]))
                    }
                    (None, _) => self.update(Message::PlayContext(item.uri, None)),
                }
            }
            MenuAction::AddToQueue => {
                close(self);
                let t = self
                    .command(PlaybackCommand::AddToQueue(item.uri))
                    .chain(Task::done(Message::RefreshQueue));
                self.info(copy::t().menu.added_to_queue);
                t
            }
            MenuAction::Save(save) => self.update(Message::ToggleSaved(item.uri, save)),
            MenuAction::PickPlaylist => {
                if let Some(m) = &mut self.menu {
                    m.picking = Some(Load::Loading(Instant::now()));
                }
                let me = self.profile.as_ref().map(|p| p.id.clone());
                self.with_api(
                    move |api| async move { own_playlists(&api, me.as_deref()).await },
                    Message::MenuPlaylists,
                )
            }
            MenuAction::AddTo(playlist) => {
                close(self);
                self.info(copy::t().menu.added_to_playlist);
                self.with_api(
                    move |api| async move {
                        api.add_to_playlist(&playlist, &[item.uri], None)
                            .await
                            .map(|_| ())
                    },
                    Message::CommandDone,
                )
            }
            MenuAction::RemoveFromPlaylist => {
                close(self);
                let Some((playlist, snapshot)) = item.in_own_playlist else {
                    return Task::none();
                };
                let reload = Screen::Playlist(playlist.clone());
                self.with_api(
                    move |api| async move {
                        api.remove_from_playlist(&playlist, &[item.uri], snapshot.as_deref())
                            .await
                            .map(|_| ())
                    },
                    Message::CommandDone,
                )
                .chain(Task::done(Message::Navigate(reload)))
            }
            MenuAction::GoAlbum => match item.album {
                Some(a) => self.navigate(Screen::Album(a), true),
                None => Task::none(),
            },
            MenuAction::GoArtist(a) => self.navigate(Screen::Artist(a), true),
            MenuAction::OpenInSpotify => {
                close(self);
                open_external(&item.uri.open_url());
                Task::none()
            }
            MenuAction::CopyLink => {
                close(self);
                iced::clipboard::write(item.uri.open_url())
            }
        }
    }

    // ---- Ajustes ----

    fn save_engine_settings(&mut self) -> Task<Message> {
        let f = &self.form;
        let pb = &mut self.cfg.playback;
        let binary = f.soloist_binary.trim();
        pb.soloist_binary = (!binary.is_empty()).then(|| binary.into());
        let name = f.device_name.trim();
        if !name.is_empty() {
            pb.device_name = name.to_owned();
        }
        let ws = f.external_ws.trim();
        if ws.is_empty() {
            pb.external_ws = None;
        } else {
            match ws.parse::<SocketAddr>() {
                // El WebSocket de Soloist no tiene autenticación: solo
                // se acepta una dirección local.
                Ok(addr) if addr.ip().is_loopback() => pb.external_ws = Some(addr),
                _ => {
                    self.notice = Some(Notice {
                        text: copy::t().notices.local_address.into(),
                        warning: true,
                        action: None,
                    });
                    return Task::none();
                }
            }
        }
        self.save_config();
        self.info(copy::t().notices.settings_saved);
        self.restart_engine()
    }

    fn save_config(&mut self) {
        let Some(paths) = &self.paths else {
            return;
        };
        if let Err(e) = self.cfg.save(&paths.config_file) {
            tracing::warn!("no se pudo guardar la configuración: {e}");
            self.notice = Some(Notice {
                text: copy::error_message(&Error::Storage(e.to_string())).into(),
                warning: true,
                action: None,
            });
        }
    }

    // ---- Teclado ----

    fn shortcut(&mut self, s: Shortcut) -> Task<Message> {
        if self.phase != Phase::Ready {
            return Task::none();
        }
        let step = |d: Duration, forward: bool, now: Duration| {
            if forward {
                now + d
            } else {
                now.saturating_sub(d)
            }
        };
        match s {
            Shortcut::PlayPause => self.update(Message::PlayPause),
            Shortcut::Next => self.command(PlaybackCommand::Next),
            Shortcut::Previous => self.previous(),
            Shortcut::SeekBack | Shortcut::SeekForward => {
                let to = step(
                    Duration::from_secs(10),
                    s == Shortcut::SeekForward,
                    self.position(),
                );
                self.seek_preview = Some(to.as_millis() as f32);
                self.update(Message::SeekReleased)
            }
            Shortcut::VolumeUp | Shortcut::VolumeDown => {
                let v = f32::from(self.playback().and_then(|s| s.volume).unwrap_or(50));
                let d = if s == Shortcut::VolumeUp { 10.0 } else { -10.0 };
                self.volume_preview = Some((v + d).clamp(0.0, 100.0));
                self.update(Message::VolumeReleased)
            }
            Shortcut::Search => self.navigate(Screen::Search, true),
            Shortcut::Home => self.navigate(Screen::Home, true),
            Shortcut::Library => self.navigate(Screen::Library(LibraryTab::Playlists), true),
            Shortcut::NowPlaying => self.navigate(Screen::NowPlaying, true),
            Shortcut::Settings => self.navigate(Screen::Settings, true),
            Shortcut::ToggleMini => self.toggle_mini(),
            Shortcut::ToggleQueue => {
                let on = !self.cfg.appearance.show_queue;
                self.update(Message::SetShowQueue(on))
            }
            Shortcut::Escape => {
                // Cierra lo primero que haya, en orden: menú, aviso; si no
                // hay ninguno, vuelve atrás. `||` corta: con un menú abierto
                // el aviso se queda.
                if self.menu.take().is_some() || self.notice.take().is_some() {
                    Task::none()
                } else if self.mini.is_some() {
                    self.toggle_mini()
                } else {
                    self.update(Message::Back)
                }
            }
        }
    }

    // ---- Avisos ----

    fn info(&mut self, text: &str) {
        self.notice = Some(Notice {
            text: text.into(),
            warning: false,
            action: None,
        });
    }

    fn notify(&mut self, e: &Error) {
        tracing::warn!("{e}");
        let action = match e {
            Error::DeviceUnavailable => {
                Some((copy::t().devices.choose, Message::Navigate(Screen::Devices)))
            }
            Error::Playback(
                PlaybackError::EngineNotConfigured
                | PlaybackError::EngineStart(_)
                | PlaybackError::EngineExpired,
            ) => Some((
                copy::t().common.settings,
                Message::Navigate(Screen::Settings),
            )),
            _ => None,
        };
        self.notice = Some(Notice {
            text: copy::error_message(e).into(),
            warning: true,
            action,
        });
    }

    /// Error de una operación. Si la sesión terminó, vuelve al inicio.
    fn fail(&mut self, e: Error) -> Task<Message> {
        self.notify(&e);
        match e {
            Error::Authentication(AuthError::SessionExpired | AuthError::NotSignedIn)
                if self.phase == Phase::Ready =>
            {
                Task::done(Message::SignOut)
            }
            _ => Task::none(),
        }
    }

    fn with_api<T, Fut>(
        &self,
        f: impl FnOnce(SpotifyClient) -> Fut,
        map: impl FnOnce(T) -> Message + Send + 'static,
    ) -> Task<Message>
    where
        Fut: Future<Output = T> + Send + 'static,
        T: Send + 'static,
    {
        match &self.api {
            Some(api) => Task::perform(f(api.clone()), map),
            None => Task::none(),
        }
    }
}

/// Abre un enlace en el navegador del sistema (OAuth o pedido del usuario).
pub fn open_external(url: &str) {
    if let Err(e) = open::that_detached(url) {
        tracing::warn!("no se pudo abrir el navegador: {e}");
    }
}

async fn boot(dj_memory: Option<std::path::PathBuf>) -> Boot {
    if let Some(path) = dj_memory {
        dj::expire_memory(path).await;
    }
    let probe = tokio::task::spawn_blocking(|| {
        let k = KeyringStore;
        let refresh = k.load(KEY_SPOTIFY_REFRESH)?;
        let api = k.load(KEY_SOLOIST_API)?;
        Ok::<_, jack45_auth::StoreError>((refresh, api.is_some()))
    });
    let fallback = |problem: String| Boot {
        store: Store(Arc::new(SessionOnlyStore::default())),
        keyring_problem: Some(problem),
        refresh_token: None,
        has_api_key: false,
    };
    match tokio::time::timeout(Duration::from_secs(10), probe).await {
        Ok(Ok(Ok((refresh, has_api_key)))) => Boot {
            store: Store(Arc::new(KeyringStore)),
            keyring_problem: None,
            refresh_token: refresh.map(Secret),
            has_api_key,
        },
        Ok(Ok(Err(e))) => fallback(e.to_string()),
        Ok(Err(e)) => fallback(e.to_string()),
        Err(_) => fallback("el llavero no respondió".into()),
    }
}

async fn library_page(
    api: &SpotifyClient,
    tab: LibraryTab,
    cursor: Option<Cursor>,
) -> Result<LibraryPage, Error> {
    let offset = match &cursor {
        Some(Cursor::Offset(o)) => *o,
        _ => 0,
    };
    let paged = |items: LibraryItems, next: Option<u32>| LibraryPage {
        items,
        next: next.map(Cursor::Offset),
        total: None,
    };
    Ok(match tab {
        LibraryTab::Playlists => {
            let p = api.my_playlists(offset).await?;
            paged(LibraryItems::Playlists(p.items.clone()), p.next_offset())
        }
        LibraryTab::Tracks => {
            let p = api.saved_tracks(offset).await?;
            let next = p.next_offset();
            LibraryPage {
                total: Some(p.total),
                ..paged(LibraryItems::Tracks(p.items), next)
            }
        }
        LibraryTab::Albums => {
            let p = api.saved_albums(offset).await?;
            let next = p.next_offset();
            paged(LibraryItems::Albums(p.items), next)
        }
        LibraryTab::Shows => {
            let p = api.saved_shows(offset).await?;
            let next = p.next_offset();
            paged(LibraryItems::Shows(p.items), next)
        }
        LibraryTab::Episodes => {
            let p = api.saved_episodes(offset).await?;
            let next = p.next_offset();
            paged(LibraryItems::Episodes(p.items), next)
        }
        LibraryTab::Artists => {
            let after = match &cursor {
                Some(Cursor::After(a)) => Some(a.as_str()),
                _ => None,
            };
            let (items, next) = api.followed_artists(after).await?;
            LibraryPage {
                items: LibraryItems::Artists(items),
                next: next.map(Cursor::After),
                total: None,
            }
        }
    })
}

async fn load_detail(
    api: &SpotifyClient,
    screen: Screen,
    check_saved: bool,
) -> Result<Detail, Error> {
    match screen {
        Screen::Album(uri) => {
            let album = api.album(&uri).await?;
            let mut tracks = Vec::new();
            let mut offset = 0;
            // Un álbum rara vez pasa de 50 pistas; el tope evita ciclos.
            for _ in 0..20 {
                let page = api.album_tracks(&album, offset).await?;
                let next = page.next_offset();
                tracks.extend(page.items);
                match next {
                    Some(n) => offset = n,
                    None => break,
                }
            }
            let saved = if check_saved {
                api.library_contains(std::slice::from_ref(&uri))
                    .await
                    .ok()
                    .and_then(|v| v.first().copied())
            } else {
                None
            };
            Ok(Detail::Album(AlbumData {
                album,
                tracks,
                saved,
            }))
        }
        Screen::Playlist(uri) => {
            let (playlist, page) =
                futures::try_join!(api.playlist(&uri), api.playlist_tracks(&uri, 0))?;
            Ok(Detail::Playlist(PlaylistData {
                playlist,
                next: page.next_offset(),
                tracks: page.items,
                loading_more: false,
            }))
        }
        Screen::Artist(uri) => {
            let (artist, albums, singles) = futures::try_join!(
                api.artist(&uri),
                api.artist_albums(&uri, "album", 0),
                api.artist_albums(&uri, "single", 0),
            )?;
            Ok(Detail::Artist(ArtistData {
                artist,
                albums: albums.items,
                singles: singles.items,
            }))
        }
        _ => Err(Error::NotFound),
    }
}

/// Playlists donde el usuario puede agregar: propias o colaborativas.
async fn own_playlists(api: &SpotifyClient, me: Option<&str>) -> Result<Vec<Playlist>, Error> {
    let mut out = Vec::new();
    let mut offset = 0;
    for _ in 0..4 {
        let page = api.my_playlists(offset).await?;
        let next = page.next_offset();
        out.extend(
            page.items
                .into_iter()
                .filter(|p| p.collaborative || me.is_some_and(|m| m == p.owner_id)),
        );
        match next {
            Some(n) => offset = n,
            None => break,
        }
    }
    Ok(out)
}

fn engine_events(h: &EngineHandle) -> impl futures::Stream<Item = Message> + use<> {
    h.engine.events().map(Message::Engine)
}

fn window_event(e: iced::Event, _: event::Status, _: window::Id) -> Option<Message> {
    match e {
        iced::Event::Window(window::Event::Resized(size)) => Some(Message::WindowResized(size)),
        iced::Event::Window(window::Event::Focused) => Some(Message::WindowFocused(true)),
        iced::Event::Window(window::Event::Unfocused) => Some(Message::WindowFocused(false)),
        _ => None,
    }
}

/// Atajos de teclado. Solo llegan las teclas que ningún campo de texto
/// usó, así escribir un espacio en la búsqueda no pausa la música.
fn shortcut(e: keyboard::Event) -> Option<Message> {
    use keyboard::Key;
    use keyboard::key::Named;
    let keyboard::Event::KeyPressed { key, modifiers, .. } = e else {
        return None;
    };
    if let Key::Named(named) = key.as_ref()
        && let Some(k) = media::from_key(named)
    {
        return Some(Message::Media(k, MediaSource::Keyboard));
    }
    let cmd = modifiers.command();
    let s = match (key.as_ref(), cmd, modifiers.alt()) {
        (Key::Named(Named::Space), false, false) => Shortcut::PlayPause,
        (Key::Named(Named::ArrowRight), true, false) => Shortcut::Next,
        (Key::Named(Named::ArrowLeft), true, false) => Shortcut::Previous,
        (Key::Named(Named::ArrowRight), false, true) => Shortcut::SeekForward,
        (Key::Named(Named::ArrowLeft), false, true) => Shortcut::SeekBack,
        (Key::Named(Named::ArrowUp), true, false) => Shortcut::VolumeUp,
        (Key::Named(Named::ArrowDown), true, false) => Shortcut::VolumeDown,
        (Key::Named(Named::Escape), _, _) => Shortcut::Escape,
        (Key::Character(c), true, false) => match c {
            "k" | "f" => Shortcut::Search,
            "l" => Shortcut::Library,
            "1" => Shortcut::Home,
            "2" => Shortcut::Search,
            "3" => Shortcut::Library,
            "4" => Shortcut::NowPlaying,
            "j" => Shortcut::ToggleQueue,
            "," => Shortcut::Settings,
            "m" => Shortcut::ToggleMini,
            _ => return None,
        },
        _ => return None,
    };
    Some(Message::Shortcut(s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard::key::{Code, Named, Physical};
    use keyboard::{Key, Location, Modifiers};

    /// Un solo cliente para todas las pruebas: crearlo carga los certificados
    /// y tarda varios segundos en depuración. Ninguna hace peticiones.
    pub(super) fn http() -> reqwest::Client {
        static CLIENT: std::sync::LazyLock<reqwest::Client> =
            std::sync::LazyLock::new(|| jack45_auth::http_client().expect("cliente http"));
        CLIENT.clone()
    }

    fn press(key: Key, modifiers: Modifiers) -> keyboard::Event {
        keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: Physical::Code(Code::Space),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        }
    }

    fn sc(key: Key, m: Modifiers) -> Option<Shortcut> {
        match shortcut(press(key, m)) {
            Some(Message::Shortcut(s)) => Some(s),
            _ => None,
        }
    }

    #[test]
    fn shortcuts_map_to_actions() {
        assert_eq!(
            sc(Key::Named(Named::Space), Modifiers::empty()),
            Some(Shortcut::PlayPause)
        );
        assert_eq!(
            sc(Key::Named(Named::ArrowRight), Modifiers::COMMAND),
            Some(Shortcut::Next)
        );
        assert_eq!(
            sc(Key::Named(Named::ArrowLeft), Modifiers::ALT),
            Some(Shortcut::SeekBack)
        );
        assert_eq!(
            sc(Key::Character("k".into()), Modifiers::COMMAND),
            Some(Shortcut::Search)
        );
        assert_eq!(
            sc(Key::Character("l".into()), Modifiers::COMMAND),
            Some(Shortcut::Library)
        );
        assert_eq!(
            sc(Key::Character("m".into()), Modifiers::COMMAND),
            Some(Shortcut::ToggleMini)
        );
        assert_eq!(sc(Key::Character("k".into()), Modifiers::empty()), None);
    }

    /// La primera canción de la lista enviada: Spotify dice que no hay nada
    /// antes, pero Jack tiene la sesión anterior detrás.
    #[test]
    fn previous_stays_available_while_jack_has_songs_behind() {
        let (mut app, _) = App::new(Config::default(), None, http(), Mode::App);
        let (run, first) = dj::tests::run_with_past();
        app.dj = DjState::On(Box::new(run));
        app.remote.state = Some(PlaybackState {
            status: PlaybackStatus::Playing,
            item: Some(jack45_core::playback::NowPlaying {
                uri: first,
                name: "Primera".into(),
                artists: Vec::new(),
                album: None,
                artwork: Vec::new(),
                duration: Duration::from_secs(180),
                explicit: false,
            }),
            ..PlaybackState::default()
        });
        assert!(!app.can_go_back(), "la música no la puso Jack");
        app.dj_leads = true;
        assert!(app.can_go_back());
        // Desde otro dispositivo se eligió un álbum que trae esa canción.
        if let Some(s) = &mut app.remote.state {
            s.context = SpotifyUri::parse("spotify:album:a1").ok();
        }
        assert!(!app.can_go_back());
    }

    /// App sin sesión esperando el login desde hace `age`. El instante se
    /// toma después de construirla: la primera vez, crear el cliente TLS puede
    /// tardar más que los 400 ms del umbral.
    fn waiting_app(age: Duration) -> Option<App> {
        let (mut app, _) = App::new(Config::default(), None, http(), Mode::App);
        app.phase = Phase::SignedOut;
        app.login = Some(LoginWait {
            url: String::new(),
            since: Instant::now().checked_sub(age)?,
        });
        Some(app)
    }

    #[test]
    fn loader_waits_400_ms_and_sleeps_when_hidden() {
        // Recién empezada la espera: solo se agenda el momento de mostrarlo.
        let app = waiting_app(Duration::ZERO).expect("app");
        assert!(app.loader_pose().is_none());
        assert!(app.loader_wake().is_some_and(|d| d <= SHOW_AFTER));

        let Some(mut app) = waiting_app(Duration::from_secs(1)) else {
            return;
        };
        assert!(app.loader_pose().is_some());
        assert!(app.loader_wake().is_some());

        // Minimizada no se anima.
        app.minimized = true;
        assert_eq!(app.loader_wake(), None);

        // Con movimiento reducido se ve, pero quieto y sin despertar a la app.
        app.minimized = false;
        app.cfg.appearance.reduce_motion = true;
        assert!(app.loader_pose().is_some());
        assert_eq!(app.loader_wake(), None);

        // Sin espera no hay loader.
        app.login = None;
        assert!(app.loader_pose().is_none());
        assert_eq!(app.loader_wake(), None);
    }
}
