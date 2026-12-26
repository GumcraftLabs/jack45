//! Pruebas del motor Soloist contra un servidor WebSocket local simulado
//! que sigue el protocolo documentado. No reemplazan una prueba real.

use std::net::SocketAddr;
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use jack45_core::error::PlaybackError;
use jack45_core::playback::{
    PlaybackCommand, PlaybackEngine, PlaybackEvent, PlaybackStatus, RepeatMode,
};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

use crate::soloist::{SoloistEngine, SoloistMode};

/// Servidor falso: al conectar envía `auth_state` y `playback_state`;
/// responde `command_result` a cada orden salvo `skip_prev`, que recibe
/// un `error`. Con `drop_on_pause` cierra la conexión al recibir `pause`.
async fn fake_soloist(drop_on_pause: bool) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
                let hello = [
                    json!({"type":"auth_state","logged_in":true,"is_active":true,"device_name":"Jack45"}),
                    json!({"type":"playback_state","status":"paused","item":null,"context":null,
                           "position":{"position_ms":0,"timestamp_ms":0,"speed":0.0},"volume":40,
                           "is_active":true,"options":{"shuffle":false,"repeat":"off"},"available_actions":{"play":{}}}),
                ];
                for m in hello {
                    ws.send(Message::Text(m.to_string().into())).await.unwrap();
                }
                while let Some(Ok(Message::Text(t))) = ws.next().await {
                    let v: Value = serde_json::from_str(t.as_str()).unwrap();
                    assert_eq!(v["type"], "command");
                    let name = v["command"].as_str().unwrap().to_string();
                    if drop_on_pause && name == "pause" {
                        return;
                    }
                    let reply = match name.as_str() {
                        "skip_prev" => json!({"type":"error","message":"nothing before"}),
                        "get_state" | "get_queue" => continue,
                        "pause" => {
                            ws.send(Message::Text(
                                json!({"type":"playback_changed","status":"paused"})
                                    .to_string()
                                    .into(),
                            ))
                            .await
                            .unwrap();
                            json!({"type":"command_result","command":"pause"})
                        }
                        _ => json!({"type":"command_result","command":name}),
                    };
                    ws.send(Message::Text(reply.to_string().into()))
                        .await
                        .unwrap();
                }
            });
        }
    });
    addr
}

async fn next_event(
    events: &mut jack45_core::playback::EventStream,
    pred: impl Fn(&PlaybackEvent) -> bool,
) -> PlaybackEvent {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let e = events.next().await.unwrap();
            if pred(&e) {
                return e;
            }
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn commands_are_acknowledged_and_errors_surface() {
    let addr = fake_soloist(false).await;
    let engine = SoloistEngine::start(SoloistMode::External(addr))
        .await
        .unwrap();
    let mut events = engine.events();

    engine.execute(PlaybackCommand::Pause).await.unwrap();
    let e = next_event(
        &mut events,
        |e| matches!(e, PlaybackEvent::State(s) if s.status == PlaybackStatus::Paused),
    )
    .await;
    assert!(matches!(e, PlaybackEvent::State(_)));

    engine
        .execute(PlaybackCommand::SetRepeat(RepeatMode::Track))
        .await
        .unwrap();
    engine
        .execute(PlaybackCommand::Seek(Duration::from_secs(30)))
        .await
        .unwrap();
    assert_eq!(
        engine.execute(PlaybackCommand::Previous).await,
        Err(PlaybackError::Rejected("nothing before".into()))
    );
    // Una URI de artista no se envía: la valida el codificador.
    let artist = jack45_core::uri::SpotifyUri::parse("spotify:artist:a1").unwrap();
    assert!(matches!(
        engine.execute(PlaybackCommand::AddToQueue(artist)).await,
        Err(PlaybackError::Rejected(_))
    ));
    engine.shutdown().await;
    assert_eq!(
        engine.execute(PlaybackCommand::Pause).await,
        Err(PlaybackError::EngineDisconnected)
    );
}

#[tokio::test]
async fn reports_disconnection_and_reconnects() {
    let addr = fake_soloist(true).await;
    let engine = SoloistEngine::start(SoloistMode::External(addr))
        .await
        .unwrap();
    let mut events = engine.events();
    assert_eq!(
        engine.execute(PlaybackCommand::Pause).await,
        Err(PlaybackError::EngineDisconnected)
    );
    next_event(&mut events, |e| matches!(e, PlaybackEvent::Disconnected(_))).await;
    // El servidor acepta conexiones nuevas: el motor vuelve solo.
    next_event(
        &mut events,
        |e| matches!(e, PlaybackEvent::Link(l) if l.logged_in),
    )
    .await;
    engine.shutdown().await;
}

#[tokio::test]
async fn unreachable_engine_fails_to_start() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    assert_eq!(
        SoloistEngine::start(SoloistMode::External(addr))
            .await
            .unwrap_err(),
        PlaybackError::EngineDisconnected
    );
}
