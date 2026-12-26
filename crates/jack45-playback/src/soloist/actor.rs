//! Tarea que posee la conexión WebSocket y, si corresponde, el proceso.
//!
//! Un único dueño evita mutex compartidos: las órdenes llegan por un canal
//! acotado y los eventos salen por un canal de difusión.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use jack45_core::error::PlaybackError;
use jack45_core::playback::{PlaybackEvent, PlaybackState};
use serde_json::Value;
use tokio::net::TcpStream;
use tokio::process::Child;
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::process::{self, exit_error};
use super::protocol::{self, ServerMessage, Update};
use super::{ActorCommand, COMMAND_TIMEOUT, SoloistMode};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Pending {
    names: VecDeque<&'static str>,
    reply: oneshot::Sender<Result<(), PlaybackError>>,
    deadline: Instant,
}

struct Actor {
    mode: SoloistMode,
    child: Option<Child>,
    addr: SocketAddr,
    rx: mpsc::Receiver<ActorCommand>,
    events: broadcast::Sender<PlaybackEvent>,
    state: PlaybackState,
    logged_in: bool,
    pending: VecDeque<Pending>,
}

pub(crate) async fn spawn(
    mode: SoloistMode,
    rx: mpsc::Receiver<ActorCommand>,
    events: broadcast::Sender<PlaybackEvent>,
) -> Result<(), PlaybackError> {
    let (child, addr) = match &mode {
        SoloistMode::Managed(launch) => {
            let p = process::spawn(launch).await?;
            (Some(p.child), p.ws_addr)
        }
        SoloistMode::External(addr) => (None, *addr),
    };
    let mut actor = Actor {
        mode,
        child,
        addr,
        rx,
        events,
        state: PlaybackState::default(),
        logged_in: false,
        pending: VecDeque::new(),
    };
    let ws = match connect_with_retry(actor.addr, 5).await {
        Ok(ws) => ws,
        Err(e) => {
            actor.stop_process().await;
            return Err(e);
        }
    };
    tokio::spawn(actor.run(ws));
    Ok(())
}

async fn connect(addr: SocketAddr) -> Result<Ws, PlaybackError> {
    let url = format!("ws://{addr}");
    tokio::time::timeout(
        Duration::from_secs(5),
        tokio_tungstenite::connect_async(url),
    )
    .await
    .map_err(|_| PlaybackError::EngineDisconnected)?
    .map(|(ws, _)| ws)
    .map_err(|_| PlaybackError::EngineDisconnected)
}

async fn connect_with_retry(addr: SocketAddr, attempts: u32) -> Result<Ws, PlaybackError> {
    let mut delay = Duration::from_millis(100);
    for _ in 1..attempts {
        if let Ok(ws) = connect(addr).await {
            return Ok(ws);
        }
        tokio::time::sleep(delay).await;
        delay *= 2;
    }
    connect(addr).await
}

async fn wait_child(child: &mut Option<Child>) -> PlaybackError {
    match child {
        Some(c) => match c.wait().await {
            Ok(status) => exit_error(status.code()),
            Err(e) => PlaybackError::EngineStart(e.to_string()),
        },
        None => std::future::pending().await,
    }
}

async fn sleep_until(deadline: Option<Instant>) {
    match deadline {
        Some(d) => tokio::time::sleep_until(d).await,
        None => std::future::pending().await,
    }
}

enum Flow {
    Reconnect,
    Exit,
}

impl Actor {
    fn emit(&self, event: PlaybackEvent) {
        // Sin suscriptores, el evento se descarta: no es un error.
        let _ = self.events.send(event);
    }

    async fn stop_process(&mut self) {
        if let Some(child) = self.child.as_mut() {
            process::stop(child).await;
        }
        self.child = None;
    }

    fn fail_pending(&mut self, error: &PlaybackError) {
        for p in self.pending.drain(..) {
            let _ = p.reply.send(Err(error.clone()));
        }
    }

    async fn run(mut self, mut ws: Ws) {
        loop {
            match self.session(&mut ws).await {
                Flow::Exit => return,
                Flow::Reconnect => {
                    self.logged_in = false;
                    self.fail_pending(&PlaybackError::EngineDisconnected);
                    self.emit(PlaybackEvent::Disconnected(
                        PlaybackError::EngineDisconnected,
                    ));
                    match self.reconnect().await {
                        Some(new_ws) => ws = new_ws,
                        None => return,
                    }
                }
            }
        }
    }

    /// Atiende la conexión hasta que se corta o termina el motor.
    async fn session(&mut self, ws: &mut Ws) -> Flow {
        loop {
            let deadline = self.pending.front().map(|p| p.deadline);
            tokio::select! {
                cmd = self.rx.recv() => match cmd {
                    None => {
                        let _ = ws.close(None).await;
                        self.stop_process().await;
                        return Flow::Exit;
                    }
                    Some(ActorCommand::Shutdown(done)) => {
                        let _ = ws.close(None).await;
                        self.fail_pending(&PlaybackError::EngineDisconnected);
                        self.stop_process().await;
                        let _ = done.send(());
                        return Flow::Exit;
                    }
                    Some(ActorCommand::Execute { command, reply }) => {
                        let out = match protocol::encode(&command) {
                            Ok(out) => out,
                            Err(msg) => {
                                let _ = reply.send(Err(PlaybackError::Rejected(msg.into())));
                                continue;
                            }
                        };
                        if send_all(ws, out.frames).await.is_err() {
                            let _ = reply.send(Err(PlaybackError::EngineDisconnected));
                            return Flow::Reconnect;
                        }
                        if out.acknowledged.is_empty() {
                            let _ = reply.send(Ok(()));
                        } else {
                            self.pending.push_back(Pending {
                                names: out.acknowledged.into(),
                                reply,
                                deadline: Instant::now() + COMMAND_TIMEOUT,
                            });
                        }
                    }
                },
                msg = ws.next() => match msg {
                    Some(Ok(Message::Text(text))) => {
                        let follow_up = self.handle(text.as_str());
                        if !follow_up.is_empty() && send_all(ws, follow_up).await.is_err() {
                            return Flow::Reconnect;
                        }
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return Flow::Reconnect,
                    Some(Ok(_)) => {}
                },
                error = wait_child(&mut self.child) => {
                    self.child = None;
                    self.fail_pending(&PlaybackError::EngineDisconnected);
                    self.emit(PlaybackEvent::Stopped(error));
                    return Flow::Exit;
                },
                () = sleep_until(deadline) => {
                    if let Some(p) = self.pending.pop_front() {
                        let _ = p.reply.send(Err(PlaybackError::Rejected("sin respuesta del motor".into())));
                    }
                }
            }
        }
    }

    /// Reintenta con espera creciente. Mientras tanto responde las órdenes
    /// con «desconectado» en vez de dejarlas esperando.
    async fn reconnect(&mut self) -> Option<Ws> {
        let mut delay = Duration::from_millis(500);
        loop {
            tokio::select! {
                cmd = self.rx.recv() => match cmd {
                    None => {
                        self.stop_process().await;
                        return None;
                    }
                    Some(ActorCommand::Shutdown(done)) => {
                        self.stop_process().await;
                        let _ = done.send(());
                        return None;
                    }
                    Some(ActorCommand::Execute { reply, .. }) => {
                        let _ = reply.send(Err(PlaybackError::EngineDisconnected));
                    }
                },
                error = wait_child(&mut self.child) => {
                    self.child = None;
                    self.emit(PlaybackEvent::Stopped(error));
                    return None;
                },
                () = tokio::time::sleep(delay) => {
                    if let SoloistMode::Managed(launch) = &self.mode
                        && let Some(port) = process::read_port(&launch.data_dir.join("ws.port")).await
                    {
                        self.addr.set_port(port);
                    }
                    if let Ok(ws) = connect(self.addr).await {
                        tracing::info!("motor de reproducción reconectado");
                        return Some(ws);
                    }
                    delay = (delay * 2).min(Duration::from_secs(10));
                }
            }
        }
    }

    /// Procesa un mensaje del servidor; devuelve consultas de seguimiento.
    fn handle(&mut self, text: &str) -> Vec<Value> {
        let msg: ServerMessage = match serde_json::from_str(text) {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!(error = %e, "mensaje de Soloist no reconocido");
                return Vec::new();
            }
        };
        let mut follow_up = Vec::new();
        match msg.into_update() {
            Update::Event(event) => {
                match &event {
                    PlaybackEvent::State(s) => self.state = s.clone(),
                    PlaybackEvent::Position(p) => self.state.position = Some(*p),
                    PlaybackEvent::Volume(v) => self.state.volume = Some(*v),
                    PlaybackEvent::Link(link) => {
                        self.state.is_active = link.is_active;
                        if link.logged_in && !self.logged_in {
                            follow_up.push(protocol::get_state());
                            if let Ok(q) = protocol::encode(
                                &jack45_core::playback::PlaybackCommand::RefreshQueue,
                            ) {
                                follow_up.extend(q.frames);
                            }
                        }
                        self.logged_in = link.logged_in;
                    }
                    _ => {}
                }
                self.emit(event);
            }
            Update::Patch(patch) => {
                patch.apply(&mut self.state);
                self.emit(PlaybackEvent::State(self.state.clone()));
            }
            Update::CommandResult(name) => {
                if let Some(front) = self.pending.front_mut()
                    && front.names.front().is_some_and(|n| *n == name)
                {
                    front.names.pop_front();
                    if front.names.is_empty()
                        && let Some(done) = self.pending.pop_front()
                    {
                        let _ = done.reply.send(Ok(()));
                    }
                }
            }
            Update::Error(message) => match self.pending.pop_front() {
                Some(p) => {
                    let _ = p.reply.send(Err(PlaybackError::Rejected(message)));
                }
                None => tracing::warn!(%message, "error de Soloist sin orden pendiente"),
            },
            Update::Ignore => {}
        }
        follow_up
    }
}

async fn send_all(ws: &mut Ws, frames: Vec<Value>) -> Result<(), ()> {
    for frame in frames {
        ws.send(Message::Text(frame.to_string().into()))
            .await
            .map_err(drop)?;
    }
    Ok(())
}
