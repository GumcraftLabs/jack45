//! Reproducción en Jack45.
//!
//! - [`soloist::SoloistEngine`]: motor local oficial (Spotify Soloist).
//! - [`PlaybackController`]: decide si una orden va al motor local o, vía
//!   Web API, al dispositivo Spotify Connect activo.
//!
//! Librespot no se integra: ver `docs/adr/0002-playback-engine.md`.

pub mod soloist;

use std::sync::Arc;

use jack45_core::Error;
use jack45_core::capabilities::PlaybackCapabilities;
use jack45_core::playback::{PlaybackCommand, PlaybackEngine};
use jack45_spotify::{PlayTarget, SpotifyClient};

/// Dónde se ejecuta una orden de reproducción.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// El motor local es el dispositivo activo: se le habla directo.
    Local,
    /// Otro dispositivo de la cuenta está activo: se controla por Web API.
    Remote,
}

/// Lo que Web API permite sobre un dispositivo Spotify Connect.
pub const REMOTE_CAPABILITIES: PlaybackCapabilities = PlaybackCapabilities {
    play_uri: true,
    pause_resume: true,
    seek: true,
    skip: true,
    volume: true,
    shuffle: true,
    repeat: true,
    queue_read: true,
    queue_add: true,
    queue_reorder: false,
    queue_remove: false,
    crossfade: false,
    normalization: false,
    quality_select: false,
};

#[derive(Clone)]
pub struct PlaybackController {
    api: SpotifyClient,
    engine: Option<Arc<dyn PlaybackEngine>>,
    local_device_name: String,
}

impl std::fmt::Debug for PlaybackController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlaybackController")
            .field("engine", &self.engine.as_ref().map(|e| e.name()))
            .field("local_device_name", &self.local_device_name)
            .finish()
    }
}

impl PlaybackController {
    pub fn new(
        api: SpotifyClient,
        engine: Option<Arc<dyn PlaybackEngine>>,
        local_device_name: impl Into<String>,
    ) -> Self {
        Self {
            api,
            engine,
            local_device_name: local_device_name.into(),
        }
    }

    /// Capacidades según la ruta. En remoto, Web API no permite reordenar
    /// ni quitar elementos de la cola, ni ajustar crossfade o calidad.
    pub fn capabilities(&self, route: Route) -> PlaybackCapabilities {
        match (route, &self.engine) {
            (Route::Local, Some(e)) => e.capabilities(),
            _ => REMOTE_CAPABILITIES,
        }
    }

    pub fn api(&self) -> &SpotifyClient {
        &self.api
    }

    pub fn local_device_name(&self) -> &str {
        &self.local_device_name
    }

    pub fn engine(&self) -> Option<&Arc<dyn PlaybackEngine>> {
        self.engine.as_ref()
    }

    /// Identificador Connect del motor local, buscándolo por nombre.
    pub async fn local_device_id(&self) -> Result<Option<String>, Error> {
        if self.engine.is_none() {
            return Ok(None);
        }
        let devices = self.api.devices().await?;
        Ok(devices
            .into_iter()
            .find(|d| d.name == self.local_device_name)
            .and_then(|d| d.id))
    }

    /// Reproduce un contexto o lista de pistas. Si el motor local está
    /// vinculado, la reproducción se dirige a él; si no, al dispositivo
    /// activo de la cuenta.
    pub async fn play(&self, target: &PlayTarget, prefer_local: bool) -> Result<(), Error> {
        let device = if prefer_local {
            self.local_device_id().await?
        } else {
            None
        };
        self.api.play(device.as_deref(), target).await
    }

    pub async fn command(&self, route: Route, command: PlaybackCommand) -> Result<(), Error> {
        match (route, &self.engine) {
            (Route::Local, Some(engine)) => engine.execute(command).await.map_err(Error::from),
            _ => self.remote(command).await,
        }
    }

    async fn remote(&self, command: PlaybackCommand) -> Result<(), Error> {
        use PlaybackCommand as C;
        match command {
            C::Play(None) => self.api.play(None, &PlayTarget::Resume).await,
            C::Play(Some(uri)) => self.api.play(None, &PlayTarget::Tracks(vec![uri])).await,
            C::Pause => self.api.pause().await,
            C::Next => self.api.next().await,
            C::Previous => self.api.previous().await,
            C::Seek(d) => self.api.seek(d).await,
            C::SetVolume(v) => self.api.set_volume(v).await,
            C::AddToQueue(uri) => self.api.add_to_queue(&uri, None).await,
            C::SetShuffle(on) => self.api.set_shuffle(on).await,
            C::SetRepeat(mode) => self.api.set_repeat(mode).await,
            // Activar y refrescar la cola son órdenes del motor local; en
            // remoto la cola se lee con `SpotifyClient::queue`.
            C::Activate | C::RefreshQueue => Err(Error::Unsupported(
                jack45_core::error::Feature::PlaybackEngine,
            )),
        }
    }
}

#[cfg(test)]
mod tests;
