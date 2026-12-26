//! Teclas multimedia y controles del sistema.
//!
//! Las teclas de reproducir, pausar, siguiente y anterior (también las que
//! se usan con Fn en los portátiles) llegan por dos caminos:
//!
//! - **Con la ventana enfocada**, como teclas (`from_key`), si el sistema
//!   no las tomó antes.
//! - **Desde cualquier lugar**, por los controles del sistema: en Linux,
//!   MPRIS por D-Bus (GNOME, KDE y la mayoría de los escritorios envían ahí
//!   las teclas multimedia); en Windows, SMTC, que además muestra lo que
//!   suena en el panel de volumen. macOS aún no.
//!
//! Si una misma pulsación llega por ambos caminos, `App` la cuenta una vez.
//! Los controles del sistema solo dan órdenes y muestran título, artistas,
//! álbum y carátula: no se publica nada fuera del equipo.

use std::fmt;
use std::time::Duration;

use iced::Subscription;
use iced::keyboard::key::Named;
use jack45_core::playback::{PositionSync, now_unix_ms};

use crate::message::Message;

/// Lo que se avanza o retrocede con las teclas de adelantar y rebobinar.
pub const SEEK_STEP: Duration = Duration::from_secs(10);
/// Bajo esta diferencia, un cambio de posición es solo el paso del tiempo.
#[cfg(any(target_os = "linux", test))]
const SEEK_TOLERANCE: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKey {
    /// Reproducir o pausar, según el estado.
    Toggle,
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    /// Milisegundos hacia adelante (positivo) o atrás (negativo).
    SeekBy(i64),
    SetPosition(Duration),
    /// Traer la ventana al frente.
    Raise,
}

/// Por dónde llegó una orden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaSource {
    Keyboard,
    System,
}

/// Teclas multimedia con la ventana enfocada. En X11 la tecla de
/// reproducir llega como `MediaPlay` y se usa para alternar, como en los
/// demás reproductores.
pub fn from_key(key: Named) -> Option<MediaKey> {
    let step = SEEK_STEP.as_millis() as i64;
    Some(match key {
        Named::MediaPlayPause | Named::MediaPlay => MediaKey::Toggle,
        Named::MediaPause => MediaKey::Pause,
        Named::MediaStop => MediaKey::Stop,
        Named::MediaTrackNext => MediaKey::Next,
        Named::MediaTrackPrevious => MediaKey::Previous,
        Named::MediaFastForward => MediaKey::SeekBy(step),
        Named::MediaRewind => MediaKey::SeekBy(-step),
        _ => return None,
    })
}

/// Lo que los controles del sistema muestran.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MediaState {
    pub track: Option<MediaTrack>,
    pub playing: bool,
    pub position: Option<PositionSync>,
    pub can_control: bool,
    pub can_skip: bool,
    pub can_seek: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaTrack {
    /// Id de Spotify (base62).
    pub id: String,
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub art_url: Option<String>,
    pub length: Duration,
}

impl MediaState {
    /// Posición actual a partir de la última muestra.
    pub fn position_now(&self) -> Duration {
        let limit = self.track.as_ref().map(|t| t.length);
        self.position
            .map(|p| p.position_at(now_unix_ms(), limit))
            .unwrap_or_default()
    }
}

/// Si entre dos estados de la misma canción la posición saltó más de lo
/// que explica el tiempo, la nueva posición (MPRIS pide avisarlo).
#[cfg(any(target_os = "linux", test))]
pub fn jumped(old: &MediaState, new: &MediaState) -> Option<Duration> {
    let same = matches!((&old.track, &new.track), (Some(a), Some(b)) if a.id == b.id);
    if !same || old.position == new.position {
        return None;
    }
    let (expected, actual) = (old.position_now(), new.position_now());
    let diff = expected.abs_diff(actual);
    (diff > SEEK_TOLERANCE).then_some(actual)
}

/// Por aquí la app les dice a los controles del sistema qué suena. Enviar
/// no bloquea.
#[derive(Clone)]
pub struct MediaLink(futures::channel::mpsc::UnboundedSender<MediaState>);

impl MediaLink {
    pub fn send(&self, state: MediaState) {
        // Si los controles ya no están, no hay a quién avisar.
        let _ = self.0.unbounded_send(state);
    }
}

impl fmt::Debug for MediaLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MediaLink")
    }
}

enum Event {
    Key(MediaKey),
    State(MediaState),
}

/// Los controles del sistema. En Windows hace falta la ventana (HWND).
pub fn subscription(window: Option<usize>) -> Subscription<Message> {
    #[cfg(target_os = "linux")]
    {
        let _ = window;
        Subscription::run(mpris::listen)
    }
    #[cfg(windows)]
    {
        match window {
            Some(hwnd) => Subscription::run_with(hwnd, smtc::listen),
            None => Subscription::none(),
        }
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = window;
        Subscription::none()
    }
}

/// HWND de la ventana, para SMTC.
#[cfg(windows)]
pub fn native_window(w: &dyn iced::window::Window) -> Option<usize> {
    use iced::window::raw_window_handle::RawWindowHandle;
    match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as usize),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
mod mpris {
    //! MPRIS 2.2: <https://specifications.freedesktop.org/mpris-spec/latest/>.
    //! Solo lo que Jack45 puede cumplir: sin lista de pistas, volumen ni
    //! abrir URIs.

    use std::collections::HashMap;

    use futures::channel::mpsc::{self, UnboundedSender};
    use futures::{SinkExt, StreamExt};
    use zbus::object_server::SignalEmitter;
    use zbus::zvariant::{ObjectPath, OwnedValue, Value};
    use zbus::{connection, interface};

    use super::{Event, MediaKey, MediaLink, MediaSource, MediaState, jumped};
    use crate::message::Message;

    const PATH: &str = "/org/mpris/MediaPlayer2";
    const NAME: &str = "org.mpris.MediaPlayer2.jack45";
    const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";

    struct Root {
        keys: UnboundedSender<MediaKey>,
    }

    #[interface(name = "org.mpris.MediaPlayer2")]
    impl Root {
        fn raise(&self) {
            let _ = self.keys.unbounded_send(MediaKey::Raise);
        }

        /// `CanQuit` es falso: cerrar Jack45 es cosa de su ventana.
        fn quit(&self) {}

        #[zbus(property(emits_changed_signal = "const"))]
        fn can_quit(&self) -> bool {
            false
        }

        #[zbus(property(emits_changed_signal = "const"))]
        fn can_raise(&self) -> bool {
            true
        }

        #[zbus(property(emits_changed_signal = "const"))]
        fn has_track_list(&self) -> bool {
            false
        }

        #[zbus(property(emits_changed_signal = "const"))]
        fn identity(&self) -> String {
            "Jack45".into()
        }

        /// El acceso del menú que crea el asistente (`jack45.desktop`).
        #[zbus(property(emits_changed_signal = "const"))]
        fn desktop_entry(&self) -> String {
            "jack45".into()
        }

        #[zbus(property(emits_changed_signal = "const"))]
        fn supported_uri_schemes(&self) -> Vec<String> {
            Vec::new()
        }

        #[zbus(property(emits_changed_signal = "const"))]
        fn supported_mime_types(&self) -> Vec<String> {
            Vec::new()
        }
    }

    struct Player {
        keys: UnboundedSender<MediaKey>,
        state: MediaState,
    }

    impl Player {
        fn send(&self, key: MediaKey) {
            let _ = self.keys.unbounded_send(key);
        }
    }

    fn track_path(state: &MediaState) -> String {
        match &state.track {
            Some(t) => {
                let id: String =
                    t.id.chars()
                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                        .collect();
                format!("/org/jack45/track/t{id}")
            }
            None => NO_TRACK.into(),
        }
    }

    fn put<'a>(map: &mut HashMap<String, OwnedValue>, key: &str, value: impl Into<Value<'a>>) {
        if let Ok(v) = OwnedValue::try_from(value.into()) {
            map.insert(key.into(), v);
        }
    }

    #[interface(name = "org.mpris.MediaPlayer2.Player")]
    impl Player {
        fn next(&self) {
            self.send(MediaKey::Next);
        }

        fn previous(&self) {
            self.send(MediaKey::Previous);
        }

        fn pause(&self) {
            self.send(MediaKey::Pause);
        }

        fn play_pause(&self) {
            self.send(MediaKey::Toggle);
        }

        fn stop(&self) {
            self.send(MediaKey::Stop);
        }

        fn play(&self) {
            self.send(MediaKey::Play);
        }

        /// Desplazamiento en microsegundos.
        fn seek(&self, offset: i64) {
            self.send(MediaKey::SeekBy(offset / 1000));
        }

        /// Solo vale para la canción que suena, como pide MPRIS.
        fn set_position(&self, track_id: ObjectPath<'_>, position: i64) {
            if track_id.as_str() == track_path(&self.state) && position >= 0 {
                self.send(MediaKey::SetPosition(std::time::Duration::from_micros(
                    position as u64,
                )));
            }
        }

        fn open_uri(&self, _uri: String) -> zbus::fdo::Result<()> {
            Err(zbus::fdo::Error::NotSupported(
                "Jack45 no abre URIs desde el sistema.".into(),
            ))
        }

        #[zbus(signal)]
        async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;

        #[zbus(property)]
        fn playback_status(&self) -> String {
            match (&self.state.track, self.state.playing) {
                (None, _) => "Stopped",
                (Some(_), true) => "Playing",
                (Some(_), false) => "Paused",
            }
            .into()
        }

        #[zbus(property(emits_changed_signal = "const"))]
        fn rate(&self) -> f64 {
            1.0
        }

        #[zbus(property(emits_changed_signal = "const"))]
        fn minimum_rate(&self) -> f64 {
            1.0
        }

        #[zbus(property(emits_changed_signal = "const"))]
        fn maximum_rate(&self) -> f64 {
            1.0
        }

        #[zbus(property)]
        fn metadata(&self) -> HashMap<String, OwnedValue> {
            let mut m = HashMap::new();
            if let Ok(path) = ObjectPath::try_from(track_path(&self.state)) {
                put(&mut m, "mpris:trackid", path);
            }
            if let Some(t) = &self.state.track {
                put(&mut m, "mpris:length", t.length.as_micros() as i64);
                put(&mut m, "xesam:title", t.title.as_str());
                put(&mut m, "xesam:artist", t.artists.clone());
                if let Some(a) = &t.album {
                    put(&mut m, "xesam:album", a.as_str());
                }
                if let Some(u) = &t.art_url {
                    put(&mut m, "mpris:artUrl", u.as_str());
                }
            }
            m
        }

        /// Microsegundos. Los clientes la leen cuando la necesitan.
        #[zbus(property(emits_changed_signal = "false"))]
        fn position(&self) -> i64 {
            self.state.position_now().as_micros() as i64
        }

        #[zbus(property)]
        fn can_go_next(&self) -> bool {
            self.state.can_skip
        }

        #[zbus(property)]
        fn can_go_previous(&self) -> bool {
            self.state.can_skip
        }

        #[zbus(property)]
        fn can_play(&self) -> bool {
            self.state.can_control && self.state.track.is_some()
        }

        #[zbus(property)]
        fn can_pause(&self) -> bool {
            self.state.can_control && self.state.track.is_some()
        }

        #[zbus(property)]
        fn can_seek(&self) -> bool {
            self.state.can_seek && self.state.track.is_some()
        }

        #[zbus(property(emits_changed_signal = "const"))]
        fn can_control(&self) -> bool {
            true
        }
    }

    async fn connect(keys: &UnboundedSender<MediaKey>) -> zbus::Result<zbus::Connection> {
        let build = |name: String| {
            connection::Builder::session()?
                .name(name)?
                .serve_at(PATH, Root { keys: keys.clone() })?
                .serve_at(
                    PATH,
                    Player {
                        keys: keys.clone(),
                        state: MediaState::default(),
                    },
                )
        };
        match build(NAME.into())?.build().await {
            Ok(c) => Ok(c),
            // Otra ventana de Jack45 ya tiene el nombre: MPRIS pide sumar
            // un sufijo por instancia.
            Err(_) => {
                build(format!("{NAME}.instance{}", std::process::id()))?
                    .build()
                    .await
            }
        }
    }

    async fn apply(conn: &zbus::Connection, old: &MediaState, new: MediaState) -> zbus::Result<()> {
        let iface = conn.object_server().interface::<_, Player>(PATH).await?;
        let emitter = iface.signal_emitter();
        let mut p = iface.get_mut().await;
        p.state = new;
        if old.track != p.state.track {
            p.metadata_changed(emitter).await?;
        }
        if (old.track.is_some(), old.playing) != (p.state.track.is_some(), p.state.playing) {
            p.playback_status_changed(emitter).await?;
        }
        if (
            old.can_skip,
            old.can_control,
            old.can_seek,
            old.track.is_some(),
        ) != (
            p.state.can_skip,
            p.state.can_control,
            p.state.can_seek,
            p.state.track.is_some(),
        ) {
            p.can_go_next_changed(emitter).await?;
            p.can_go_previous_changed(emitter).await?;
            p.can_play_changed(emitter).await?;
            p.can_pause_changed(emitter).await?;
            p.can_seek_changed(emitter).await?;
        }
        if let Some(at) = jumped(old, &p.state) {
            Player::seeked(emitter, at.as_micros() as i64).await?;
        }
        Ok(())
    }

    pub fn listen() -> impl futures::Stream<Item = Message> {
        iced::stream::channel(16, async move |mut out: mpsc::Sender<Message>| {
            let (keys_tx, keys) = mpsc::unbounded();
            let conn = match connect(&keys_tx).await {
                Ok(c) => c,
                Err(e) => {
                    tracing::info!("controles del sistema (MPRIS) no disponibles: {e}");
                    return;
                }
            };
            let (states_tx, states) = mpsc::unbounded();
            if out
                .send(Message::MediaReady(MediaLink(states_tx)))
                .await
                .is_err()
            {
                return;
            }
            let mut events =
                futures::stream::select(keys.map(Event::Key), states.map(Event::State));
            let mut shown = MediaState::default();
            while let Some(ev) = events.next().await {
                match ev {
                    Event::Key(k) => {
                        if out
                            .send(Message::Media(k, MediaSource::System))
                            .await
                            .is_err()
                        {
                            return;
                        }
                    }
                    Event::State(s) => {
                        if let Err(e) = apply(&conn, &shown, s.clone()).await {
                            tracing::debug!("MPRIS no se pudo actualizar: {e}");
                        }
                        shown = s;
                    }
                }
            }
        })
    }
}

#[cfg(windows)]
mod smtc {
    //! SMTC con `souvlaki`, que encapsula las llamadas a WinRT. Los
    //! controles viven en un hilo propio: las órdenes de la app le llegan
    //! por un canal y nunca bloquean la interfaz.

    use std::ffi::c_void;
    use std::sync::mpsc as std_mpsc;

    use futures::channel::mpsc;
    use futures::{SinkExt, StreamExt};
    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig, SeekDirection,
    };

    use super::{Event, MediaKey, MediaLink, MediaSource, MediaState, SEEK_STEP};
    use crate::message::Message;

    fn key(ev: MediaControlEvent) -> Option<MediaKey> {
        let ms = |d: std::time::Duration| d.as_millis() as i64;
        Some(match ev {
            MediaControlEvent::Play => MediaKey::Play,
            MediaControlEvent::Pause => MediaKey::Pause,
            MediaControlEvent::Toggle => MediaKey::Toggle,
            MediaControlEvent::Next => MediaKey::Next,
            MediaControlEvent::Previous => MediaKey::Previous,
            MediaControlEvent::Stop => MediaKey::Stop,
            MediaControlEvent::Seek(SeekDirection::Forward) => MediaKey::SeekBy(ms(SEEK_STEP)),
            MediaControlEvent::Seek(SeekDirection::Backward) => MediaKey::SeekBy(-ms(SEEK_STEP)),
            MediaControlEvent::SeekBy(SeekDirection::Forward, d) => MediaKey::SeekBy(ms(d)),
            MediaControlEvent::SeekBy(SeekDirection::Backward, d) => MediaKey::SeekBy(-ms(d)),
            MediaControlEvent::SetPosition(MediaPosition(d)) => MediaKey::SetPosition(d),
            MediaControlEvent::Raise => MediaKey::Raise,
            _ => return None,
        })
    }

    fn apply(c: &mut MediaControls, old: &MediaState, new: &MediaState) {
        if old.track != new.track {
            let r = match &new.track {
                Some(t) => {
                    let artist = t.artists.join(", ");
                    c.set_metadata(MediaMetadata {
                        title: Some(&t.title),
                        artist: Some(&artist),
                        album: t.album.as_deref(),
                        cover_url: t.art_url.as_deref(),
                        duration: Some(t.length),
                    })
                }
                None => c.set_metadata(MediaMetadata::default()),
            };
            if let Err(e) = r {
                tracing::debug!("SMTC no aceptó los datos de la canción: {e}");
            }
        }
        let progress = Some(MediaPosition(new.position_now()));
        let playback = match (&new.track, new.playing) {
            (None, _) => MediaPlayback::Stopped,
            (Some(_), true) => MediaPlayback::Playing { progress },
            (Some(_), false) => MediaPlayback::Paused { progress },
        };
        if let Err(e) = c.set_playback(playback) {
            tracing::debug!("SMTC no aceptó el estado: {e}");
        }
    }

    /// Dueño de los controles: crea, atiende el canal y suelta al cerrarse.
    fn run(
        hwnd: usize,
        keys: mpsc::UnboundedSender<MediaKey>,
        states: std_mpsc::Receiver<MediaState>,
    ) {
        let config = PlatformConfig {
            display_name: "Jack45",
            dbus_name: "jack45",
            hwnd: Some(hwnd as *mut c_void),
        };
        let mut controls = match MediaControls::new(config) {
            Ok(c) => c,
            Err(e) => {
                tracing::info!("controles del sistema (SMTC) no disponibles: {e}");
                return;
            }
        };
        let attached = controls.attach(move |ev| {
            if let Some(k) = key(ev) {
                let _ = keys.unbounded_send(k);
            }
        });
        if let Err(e) = attached {
            tracing::info!("controles del sistema (SMTC) no disponibles: {e}");
            return;
        }
        let mut shown = MediaState::default();
        while let Ok(s) = states.recv() {
            apply(&mut controls, &shown, &s);
            shown = s;
        }
    }

    pub fn listen(hwnd: &usize) -> impl futures::Stream<Item = Message> + use<> {
        let hwnd = *hwnd;
        iced::stream::channel(16, async move |mut out: mpsc::Sender<Message>| {
            let (keys_tx, keys) = mpsc::unbounded();
            let (to_thread, from_app) = std_mpsc::channel();
            let spawned = std::thread::Builder::new()
                .name("jack45-smtc".into())
                .spawn(move || run(hwnd, keys_tx, from_app));
            if let Err(e) = spawned {
                tracing::info!("controles del sistema (SMTC) no disponibles: {e}");
                return;
            }
            let (states_tx, states) = mpsc::unbounded();
            if out
                .send(Message::MediaReady(MediaLink(states_tx)))
                .await
                .is_err()
            {
                return;
            }
            let mut events =
                futures::stream::select(keys.map(Event::Key), states.map(Event::State));
            while let Some(ev) = events.next().await {
                match ev {
                    Event::Key(k) => {
                        if out
                            .send(Message::Media(k, MediaSource::System))
                            .await
                            .is_err()
                        {
                            return;
                        }
                    }
                    // Al hilo, que no bloquea a nadie: el canal no tiene tope.
                    Event::State(s) => {
                        if to_thread.send(s).is_err() {
                            return;
                        }
                    }
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(id: &str, position_ms: u64, at: i64, playing: bool) -> MediaState {
        MediaState {
            track: Some(MediaTrack {
                id: id.into(),
                title: "Canción".into(),
                artists: vec!["A".into()],
                album: None,
                art_url: None,
                length: Duration::from_secs(300),
            }),
            playing,
            position: Some(PositionSync {
                position: Duration::from_millis(position_ms),
                at_unix_ms: at,
                speed: if playing { 1.0 } else { 0.0 },
            }),
            can_control: true,
            can_skip: true,
            can_seek: true,
        }
    }

    #[test]
    fn media_keys_map_to_orders() {
        assert_eq!(from_key(Named::MediaPlayPause), Some(MediaKey::Toggle));
        assert_eq!(from_key(Named::MediaPlay), Some(MediaKey::Toggle));
        assert_eq!(from_key(Named::MediaTrackNext), Some(MediaKey::Next));
        assert_eq!(
            from_key(Named::MediaTrackPrevious),
            Some(MediaKey::Previous)
        );
        assert_eq!(
            from_key(Named::MediaRewind),
            Some(MediaKey::SeekBy(-10_000))
        );
        assert_eq!(
            from_key(Named::AudioVolumeUp),
            None,
            "el volumen es del sistema"
        );
    }

    #[test]
    fn a_jump_is_a_seek_but_time_passing_is_not() {
        let now = now_unix_ms();
        let paused = state("x", 60_000, now - 5_000, false);
        // En pausa, la posición no avanza: una muestra nueva igual no es salto.
        assert_eq!(jumped(&paused, &state("x", 60_000, now, false)), None);
        assert_eq!(
            jumped(&paused, &state("x", 120_000, now, false)),
            Some(Duration::from_secs(120))
        );
        // Otra canción no es un salto.
        assert_eq!(jumped(&paused, &state("y", 0, now, false)), None);
    }
}
