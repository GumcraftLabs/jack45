//! Mensajes y tipos de estado compartidos entre `update` y las vistas.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use iced::Size;
use jack45_auth::{PendingLogin, SecretStore, Session};
use jack45_core::Error;
use jack45_core::error::PlaybackError;
use jack45_core::model::{
    Album, Artist, ArtistRef, Device, Episode, Page, Playlist, RecentlyPlayed, SearchResults, Show,
    Track, UserProfile,
};
use jack45_core::playback::{
    PlaybackCommand, PlaybackEngine, PlaybackEvent, PlaybackState, QueueSnapshot,
};
use jack45_core::uri::SpotifyUri;
use jack45_spotify::SearchType;
use jack45_ui::copy::{self, Lang};
use jack45_ui::widgets::ListViewport;

use crate::config::{EngineKind, SoloistModeKind};
use crate::images;
use crate::legal::LegalDoc;

/// Texto secreto que nunca se muestra en `Debug` ni en logs.
#[derive(Clone)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

#[derive(Debug, Clone)]
pub struct Store(pub Arc<dyn SecretStore>);

/// Autorización en curso; se consume una sola vez.
#[derive(Clone)]
pub struct LoginTicket {
    pub url: String,
    pub pending: Arc<Mutex<Option<PendingLogin>>>,
}

impl fmt::Debug for LoginTicket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoginTicket").finish_non_exhaustive()
    }
}

/// Motor en ejecución; el id distingue suscripciones de eventos.
#[derive(Clone)]
pub struct EngineHandle {
    pub id: u64,
    pub engine: Arc<dyn PlaybackEngine>,
}

impl fmt::Debug for EngineHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EngineHandle")
            .field("id", &self.id)
            .field("engine", &self.engine.name())
            .finish()
    }
}

impl Hash for EngineHandle {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

#[derive(Debug, Clone)]
pub struct Boot {
    pub store: Store,
    /// Motivo por el que el llavero no está disponible.
    pub keyring_problem: Option<String>,
    pub refresh_token: Option<Secret>,
    pub has_api_key: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LibraryTab {
    Playlists,
    Tracks,
    Albums,
    Artists,
    Shows,
    Episodes,
}

impl LibraryTab {
    pub const ALL: [Self; 6] = [
        Self::Playlists,
        Self::Tracks,
        Self::Albums,
        Self::Artists,
        Self::Shows,
        Self::Episodes,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Playlists => copy::t().library.playlists,
            Self::Tracks => copy::t().library.liked,
            Self::Albums => copy::t().library.albums,
            Self::Artists => copy::t().library.artists,
            Self::Shows => copy::t().library.podcasts,
            Self::Episodes => copy::t().library.episodes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Home,
    Search,
    Library(LibraryTab),
    Album(SpotifyUri),
    Playlist(SpotifyUri),
    Artist(SpotifyUri),
    NowPlaying,
    Devices,
    Dj,
    Settings,
    Legal(LegalDoc),
}

#[derive(Debug, Clone)]
pub enum Load<T> {
    Loading(Instant),
    Ready(T),
    Failed(Error),
}

impl<T> Load<T> {
    pub fn loading_since(&self) -> Option<Instant> {
        match self {
            Self::Loading(t) => Some(*t),
            _ => None,
        }
    }

    pub fn ready(&self) -> Option<&T> {
        match self {
            Self::Ready(v) => Some(v),
            _ => None,
        }
    }

    pub fn ready_mut(&mut self) -> Option<&mut T> {
        match self {
            Self::Ready(v) => Some(v),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HomeData {
    pub recent: Result<Vec<RecentlyPlayed>, Error>,
    pub top: Result<Vec<Track>, Error>,
    pub playlists: Result<Vec<Playlist>, Error>,
}

#[derive(Debug, Clone)]
pub enum LibraryItems {
    Playlists(Vec<Playlist>),
    Tracks(Vec<Track>),
    Albums(Vec<Album>),
    Artists(Vec<Artist>),
    Shows(Vec<Show>),
    Episodes(Vec<Episode>),
}

impl LibraryItems {
    pub fn len(&self) -> usize {
        match self {
            Self::Playlists(v) => v.len(),
            Self::Tracks(v) => v.len(),
            Self::Albums(v) => v.len(),
            Self::Artists(v) => v.len(),
            Self::Shows(v) => v.len(),
            Self::Episodes(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Agrega la página siguiente si es del mismo tipo.
    pub fn extend(&mut self, more: Self) {
        match (self, more) {
            (Self::Playlists(a), Self::Playlists(b)) => a.extend(b),
            (Self::Tracks(a), Self::Tracks(b)) => a.extend(b),
            (Self::Albums(a), Self::Albums(b)) => a.extend(b),
            (Self::Artists(a), Self::Artists(b)) => a.extend(b),
            (Self::Shows(a), Self::Shows(b)) => a.extend(b),
            (Self::Episodes(a), Self::Episodes(b)) => a.extend(b),
            _ => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cursor {
    Offset(u32),
    After(String),
}

#[derive(Debug, Clone)]
pub struct LibraryPage {
    pub items: LibraryItems,
    pub next: Option<Cursor>,
    /// Total que informa Spotify, si la lista lo trae.
    pub total: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct LibraryData {
    pub items: LibraryItems,
    pub next: Option<Cursor>,
    pub total: Option<u32>,
    pub loading_more: bool,
}

#[derive(Debug, Clone)]
pub struct AlbumData {
    pub album: Album,
    pub tracks: Vec<Track>,
    pub saved: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct PlaylistData {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
    pub next: Option<u32>,
    pub loading_more: bool,
}

#[derive(Debug, Clone)]
pub struct ArtistData {
    pub artist: Artist,
    pub albums: Vec<Album>,
    pub singles: Vec<Album>,
}

#[derive(Debug, Clone)]
pub enum Detail {
    Album(AlbumData),
    Playlist(PlaylistData),
    Artist(ArtistData),
}

/// Lo que se muestra en el menú contextual de un elemento.
#[derive(Debug, Clone)]
pub struct MenuItem {
    pub uri: SpotifyUri,
    pub title: String,
    pub subtitle: String,
    pub album: Option<SpotifyUri>,
    pub artists: Vec<ArtistRef>,
    /// Contexto donde se mostró (álbum o playlist), para reproducir desde ahí.
    pub context: Option<SpotifyUri>,
    /// Playlist propia que contiene el elemento, con su snapshot.
    pub in_own_playlist: Option<(SpotifyUri, Option<String>)>,
}

impl MenuItem {
    pub fn for_track(t: &Track, context: Option<&SpotifyUri>) -> Self {
        Self {
            uri: t.uri.clone(),
            title: t.name.clone(),
            subtitle: t.artist_line(),
            album: t.album.as_ref().map(|a| a.uri.clone()),
            artists: t.artists.clone(),
            context: context.cloned(),
            in_own_playlist: None,
        }
    }

    pub fn simple(uri: &SpotifyUri, title: &str, subtitle: String) -> Self {
        Self {
            uri: uri.clone(),
            title: title.to_owned(),
            subtitle,
            album: None,
            artists: Vec::new(),
            context: None,
            in_own_playlist: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MenuState {
    pub item: MenuItem,
    pub saved: Option<bool>,
    pub picking: Option<Load<Vec<Playlist>>>,
}

#[derive(Debug, Clone)]
pub enum MenuAction {
    Play,
    AddToQueue,
    Save(bool),
    PickPlaylist,
    AddTo(SpotifyUri),
    RemoveFromPlaylist,
    GoAlbum,
    GoArtist(SpotifyUri),
    OpenInSpotify,
    CopyLink,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    PlayPause,
    Next,
    Previous,
    SeekBack,
    SeekForward,
    VolumeUp,
    VolumeDown,
    Search,
    Home,
    Library,
    NowPlaying,
    ToggleQueue,
    Settings,
    ToggleMini,
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingField {
    ClientId,
    SoloistBinary,
    ApiKey,
    DeviceName,
    ExternalWs,
}

#[derive(Debug, Clone)]
pub enum Message {
    // Arranque y sesión
    Booted(Boot),
    Connect,
    LoginReady(Result<LoginTicket, Error>),
    LoginDone(Result<Arc<Session>, Error>),
    CancelLogin,
    CopyLoginUrl,
    ProfileLoaded(Result<UserProfile, Error>),
    SignOut,
    SignedOut,

    // Navegación
    Navigate(Screen),
    Back,
    Scrolled(ListViewport),

    // Datos
    HomeLoaded(Box<HomeData>),
    LibraryLoaded(LibraryTab, bool, Result<LibraryPage, Error>),
    DetailLoaded(Screen, Result<Detail, Error>),
    PlaylistMore(SpotifyUri, Result<Page<Track>, Error>),
    SearchChanged(String),
    SearchFilter(Option<SearchType>),
    SearchLoaded(String, Option<SearchType>, Result<SearchResults, Error>),
    ImageLoaded(images::Key, Result<images::Decoded, String>),
    ToggleSaved(SpotifyUri, bool),
    SaveDone(SpotifyUri, bool, Result<(), Error>),

    // Reproducción
    PlayContext(SpotifyUri, Option<SpotifyUri>),
    PlayTracks(Vec<SpotifyUri>),
    /// Las canciones que te gustan, desde una fila cargada o desde el
    /// principio; con `shuffle`, en orden aleatorio.
    PlayLiked {
        start: Option<usize>,
        shuffle: bool,
    },
    PlayPause,
    Transport(PlaybackCommand),
    CommandDone(Result<(), Error>),
    SeekChanged(f32),
    SeekReleased,
    VolumeChanged(f32),
    VolumeReleased,
    ToggleShuffle,
    CycleRepeat,
    StartEngine,
    EngineStarted(Result<EngineHandle, PlaybackError>),
    Engine(PlaybackEvent),
    PollRemote,
    RemotePolled(Result<Option<(Option<Device>, PlaybackState)>, Error>),
    RemoteQueue(Result<QueueSnapshot, Error>),
    LoadDevices,
    DevicesLoaded(Result<Vec<Device>, Error>),
    Transfer(String),
    ActivateLocal,
    Tick,
    LoaderTick,

    // Menú contextual
    OpenMenu(Box<MenuItem>),
    MenuSaved(SpotifyUri, Result<Vec<bool>, Error>),
    MenuPlaylists(Result<Vec<Playlist>, Error>),
    MenuAction(MenuAction),
    CloseMenu,

    // Ajustes
    Setting(SettingField, String),
    SetEngineKind(EngineKind),
    SetSoloistMode(SoloistModeKind),
    SaveEngineSettings,
    SaveApiKey,
    ApiKeySaved(Result<(), String>),
    SetReduceMotion(bool),
    SetShowQueue(bool),
    SetLightTheme(bool),
    SetLanguage(Lang),
    /// Entra o sale del mini reproductor.
    ToggleMini,
    /// Vuelve a pedir la cola remota (tras agregarle algo).
    RefreshQueue,
    DjStart,
    DjLoaded(Result<crate::dj::DjPool, Error>),
    /// Salta a otro set ahora.
    DjAnotherSet,
    DjStop,
    /// Suena desde esta canción de lo que puso Jack (índice en
    /// `DjRun::timeline`), con lo anterior detrás.
    DjPlayAt(usize),
    /// La última cola guardada, leída del disco.
    DjMemoryLoaded(Option<Box<crate::dj::DjMemory>>),
    /// Tecla multimedia o control del sistema (MPRIS, SMTC).
    Media(crate::media::MediaKey, crate::media::MediaSource),
    /// Controles del sistema listos: por aquí se les avisa qué suena.
    MediaReady(crate::media::MediaLink),
    /// La ventana nativa, que SMTC necesita.
    #[cfg(windows)]
    NativeWindow(Option<usize>),
    OpenUrl(String),
    /// Abrir las licencias con el editor de texto del sistema.
    OpenLicenses,
    LicensesOpened(Result<(), String>),

    // Acuerdo de uso y política de privacidad
    ShowLegal(LegalDoc),
    CheckLegal(LegalDoc, bool),
    /// Aceptar los dos y seguir.
    AcceptLegal,

    // Ventana y teclado
    Shortcut(Shortcut),
    WindowResized(Size),
    WindowFocused(bool),
    Minimized(Option<bool>),
    CloseRequested,
    Exit,
    DismissNotice,

    // Asistente de instalación
    Setup(SetupMsg),
    Uninstall(UninstallMsg),
}

/// Pasos del asistente de instalación, en orden. Siguen la sección
/// «Primeros pasos» del README.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupStep {
    Welcome,
    /// Acuerdo de uso y política de privacidad.
    Terms,
    SpotifyApp,
    ClientId,
    Connect,
    Playback,
    Shortcut,
    Done,
}

impl SetupStep {
    const ORDER: [Self; 8] = [
        Self::Welcome,
        Self::Terms,
        Self::SpotifyApp,
        Self::ClientId,
        Self::Connect,
        Self::Playback,
        Self::Shortcut,
        Self::Done,
    ];

    fn index(self) -> usize {
        Self::ORDER.iter().position(|s| *s == self).unwrap_or(0)
    }

    pub fn next(self) -> Self {
        Self::ORDER
            .get(self.index() + 1)
            .copied()
            .unwrap_or(Self::Done)
    }

    pub fn previous(self) -> Self {
        Self::ORDER[self.index().saturating_sub(1)]
    }

    /// «Paso n de 5» para los pasos con trabajo; la bienvenida, los textos
    /// legales y el final no cuentan.
    pub fn number(self) -> Option<(usize, usize)> {
        match self {
            Self::Welcome | Self::Terms | Self::Done => None,
            s => Some((s.index() - 1, Self::ORDER.len() - 3)),
        }
    }
}

#[derive(Debug, Clone)]
pub enum SetupMsg {
    Next,
    Back,
    CopyRedirect,
    /// Olvida la sesión guardada para conectar otra cuenta.
    Reconnect,
    PickSoloist,
    SoloistPicked(Option<std::path::PathBuf>),
    ToggleDesktop(bool),
    ToggleMenu(bool),
    Install,
    Installed(Result<crate::install::Report, String>),
    Launch,
    Close,
}

#[derive(Debug, Clone)]
pub enum UninstallMsg {
    /// Abre el desinstalador en su propia ventana y cierra Jack45.
    Open,
    /// Borrar también la sesión, la API key y la configuración.
    ToggleData(bool),
    Start,
    Done(crate::install::Removed),
}
