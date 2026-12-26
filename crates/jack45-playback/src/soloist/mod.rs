//! Motor de reproducción basado en Spotify Soloist.
//!
//! Soloist es un dispositivo Spotify Connect sin interfaz, distribuido por
//! Spotify. Jack45 no lo incluye ni lo descarga: cada persona lo obtiene
//! desde la página oficial, genera su propia API key y lo vincula una vez
//! eligiéndolo en el selector de dispositivos de una app oficial.
//!
//! Jack45 lo inicia como proceso hijo con `--ws 127.0.0.1:0`, descubre el
//! puerto en `ws.port` y lo controla por WebSocket. También puede
//! conectarse a un Soloist que la persona ya ejecuta por su cuenta.

mod actor;
pub mod process;
pub mod protocol;

use std::net::SocketAddr;
use std::time::Duration;

use futures::FutureExt;
use futures::future::BoxFuture;
use jack45_core::capabilities::PlaybackCapabilities;
use jack45_core::error::PlaybackError;
use jack45_core::playback::{EventStream, PlaybackCommand, PlaybackEngine, PlaybackEvent};
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

pub use process::{ManagedProcess, SoloistLaunch};

/// Tiempo máximo para que Soloist confirme una orden.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub enum SoloistMode {
    /// Jack45 inicia y detiene el proceso.
    Managed(SoloistLaunch),
    /// Soloist ya está en ejecución con `--ws` en esta dirección.
    External(SocketAddr),
}

/// Lo que Soloist permite según su documentación (diciembre de 2026).
pub const CAPABILITIES: PlaybackCapabilities = PlaybackCapabilities {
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

#[derive(Debug)]
pub(crate) enum ActorCommand {
    Execute {
        command: PlaybackCommand,
        reply: oneshot::Sender<Result<(), PlaybackError>>,
    },
    Shutdown(oneshot::Sender<()>),
}

#[derive(Debug)]
pub struct SoloistEngine {
    commands: mpsc::Sender<ActorCommand>,
    events: broadcast::Sender<PlaybackEvent>,
}

impl SoloistEngine {
    /// Inicia el motor. Devuelve cuando el WebSocket está conectado.
    pub async fn start(mode: SoloistMode) -> Result<Self, PlaybackError> {
        let (events, _) = broadcast::channel(64);
        let (commands, rx) = mpsc::channel(32);
        actor::spawn(mode, rx, events.clone()).await?;
        Ok(Self { commands, events })
    }
}

impl PlaybackEngine for SoloistEngine {
    fn name(&self) -> &'static str {
        "Spotify Soloist"
    }

    fn capabilities(&self) -> PlaybackCapabilities {
        CAPABILITIES
    }

    fn execute(&self, command: PlaybackCommand) -> BoxFuture<'_, Result<(), PlaybackError>> {
        async move {
            let (reply, rx) = oneshot::channel();
            self.commands
                .send(ActorCommand::Execute { command, reply })
                .await
                .map_err(|_| PlaybackError::EngineDisconnected)?;
            match tokio::time::timeout(COMMAND_TIMEOUT + Duration::from_secs(1), rx).await {
                Ok(Ok(result)) => result,
                Ok(Err(_)) => Err(PlaybackError::EngineDisconnected),
                Err(_) => Err(PlaybackError::Rejected("sin respuesta del motor".into())),
            }
        }
        .boxed()
    }

    fn events(&self) -> EventStream {
        // Un suscriptor lento pierde eventos antiguos en vez de bloquear al
        // motor; el siguiente `playback_state` lo pone al día.
        Box::pin(BroadcastStream::new(self.events.subscribe()).filter_map(Result::ok))
    }

    fn shutdown(&self) -> BoxFuture<'_, ()> {
        async move {
            let (tx, rx) = oneshot::channel();
            if self.commands.send(ActorCommand::Shutdown(tx)).await.is_ok() {
                let _ = rx.await;
            }
        }
        .boxed()
    }
}
