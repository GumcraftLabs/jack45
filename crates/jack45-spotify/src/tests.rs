//! Pruebas del cliente contra un servidor HTTP local simulado.
//! Los datos simulados solo existen aquí; la app nunca los muestra.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::FutureExt;
use futures::future::BoxFuture;
use jack45_auth::TokenSource;
use jack45_core::Error;
use jack45_core::error::AuthError;
use jack45_core::uri::SpotifyUri;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;

struct Canned {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: String,
}

fn ok(body: &str) -> Canned {
    Canned {
        status: 200,
        headers: vec![],
        body: body.into(),
    }
}

fn status(code: u16, body: &str) -> Canned {
    Canned {
        status: code,
        headers: vec![],
        body: body.into(),
    }
}

#[derive(Default)]
struct Log {
    requests: Vec<String>,
}

/// Servidor que responde en orden y registra cada línea de petición más
/// el encabezado Authorization.
async fn mock(responses: Vec<Canned>) -> (String, Arc<Mutex<Log>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let log = Arc::new(Mutex::new(Log::default()));
    let queue = Arc::new(Mutex::new(VecDeque::from(responses)));
    let log2 = log.clone();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 16 * 1024];
            let mut n = 0;
            loop {
                let r = s.read(&mut buf[n..]).await.unwrap();
                n += r;
                let text = String::from_utf8_lossy(&buf[..n]).to_string();
                if let Some(end) = text.find("\r\n\r\n") {
                    let len = text
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    if n >= end + 4 + len || r == 0 {
                        break;
                    }
                }
                if r == 0 {
                    break;
                }
            }
            let text = String::from_utf8_lossy(&buf[..n]).to_string();
            let line = text.lines().next().unwrap_or_default().to_string();
            let auth = text
                .lines()
                .find(|l| l.to_ascii_lowercase().starts_with("authorization:"))
                .unwrap_or_default()
                .to_string();
            let body = text
                .split("\r\n\r\n")
                .nth(1)
                .unwrap_or_default()
                .to_string();
            log2.lock()
                .unwrap()
                .requests
                .push(format!("{line} | {auth} | {body}"));
            let c = queue.lock().unwrap().pop_front().unwrap_or(status(500, ""));
            let mut resp = format!(
                "HTTP/1.1 {} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
                c.status,
                c.body.len()
            );
            for (k, v) in &c.headers {
                resp.push_str(&format!("{k}: {v}\r\n"));
            }
            resp.push_str("\r\n");
            resp.push_str(&c.body);
            let _ = s.write_all(resp.as_bytes()).await;
        }
    });
    (base, log)
}

/// Fuente de tokens de prueba: entrega `t1` y, tras un rechazo, `t2`.
struct FakeTokens {
    refreshes: Mutex<u32>,
}

impl TokenSource for FakeTokens {
    fn access_token(&self) -> BoxFuture<'_, Result<String, Error>> {
        async { Ok("t1".to_string()) }.boxed()
    }
    fn refresh_after_rejection<'a>(&'a self, _: &'a str) -> BoxFuture<'a, Result<String, Error>> {
        *self.refreshes.lock().unwrap() += 1;
        async { Ok("t2".to_string()) }.boxed()
    }
}

fn client(base: &str) -> (SpotifyClient, Arc<FakeTokens>) {
    let tokens = Arc::new(FakeTokens {
        refreshes: Mutex::new(0),
    });
    let http = jack45_auth::http_client().unwrap();
    (SpotifyClient::with_base(http, base, tokens.clone()), tokens)
}

#[tokio::test]
async fn retries_once_with_new_token_after_401() {
    let (base, log) = mock(vec![
        status(401, r#"{"error":{"status":401,"message":"expired"}}"#),
        ok(r#"{"id":"u1","display_name":"Ana"}"#),
    ])
    .await;
    let (c, tokens) = client(&base);
    let me = c.me().await.unwrap();
    assert_eq!(me.display_name.as_deref(), Some("Ana"));
    assert_eq!(*tokens.refreshes.lock().unwrap(), 1);
    let reqs = &log.lock().unwrap().requests;
    assert!(reqs[0].contains("Bearer t1"));
    assert!(reqs[1].contains("Bearer t2"));
}

#[tokio::test]
async fn second_401_ends_session() {
    let (base, _) = mock(vec![status(401, ""), status(401, "")]).await;
    let (c, _) = client(&base);
    assert_eq!(c.me().await, Err(AuthError::SessionExpired.into()));
}

#[tokio::test]
async fn honours_short_retry_after_then_succeeds() {
    let mut limited = status(429, "");
    limited.headers.push(("Retry-After", "1".into()));
    let (base, log) = mock(vec![limited, ok(r#"{"id":"u1"}"#)]).await;
    let (c, _) = client(&base);
    let started = Instant::now();
    c.me().await.unwrap();
    assert!(started.elapsed() >= Duration::from_millis(950));
    assert_eq!(log.lock().unwrap().requests.len(), 2);
}

#[tokio::test]
async fn long_retry_after_is_reported_not_waited() {
    let mut limited = status(429, "");
    limited.headers.push(("Retry-After", "120".into()));
    let (base, _) = mock(vec![limited]).await;
    let (c, _) = client(&base);
    assert_eq!(
        c.me().await,
        Err(Error::RateLimited {
            retry_after: Duration::from_secs(120)
        })
    );
}

#[tokio::test]
async fn quota_exceeded_is_never_retried() {
    let mut quota = status(429, r#"{"reason":"QUOTA_EXCEEDED"}"#);
    quota.headers.push(("Retry-After", "1".into()));
    let (base, log) = mock(vec![quota, ok("{}")]).await;
    let (c, _) = client(&base);
    assert_eq!(
        c.me().await,
        Err(Error::QuotaExceeded {
            retry_after: Duration::from_secs(1)
        })
    );
    assert_eq!(log.lock().unwrap().requests.len(), 1);
}

#[tokio::test]
async fn maps_forbidden_and_not_found() {
    let (base, _) = mock(vec![
        status(
            403,
            r#"{"error":{"status":403,"message":"Premium required","reason":"PREMIUM_REQUIRED"}}"#,
        ),
        status(
            404,
            r#"{"error":{"status":404,"message":"none","reason":"NO_ACTIVE_DEVICE"}}"#,
        ),
        status(
            403,
            r#"{"error":{"status":403,"message":"Insufficient client scope"}}"#,
        ),
        status(404, r#"{"error":{"status":404,"message":"Not found"}}"#),
    ])
    .await;
    let (c, _) = client(&base);
    assert_eq!(c.pause().await, Err(Error::PremiumRequired));
    assert_eq!(c.pause().await, Err(Error::DeviceUnavailable));
    assert_eq!(
        c.pause().await,
        Err(Error::PermissionDenied("Insufficient client scope".into()))
    );
    assert_eq!(c.me().await, Err(Error::NotFound));
}

#[tokio::test]
async fn server_errors_back_off_and_give_up() {
    let (base, log) = mock(vec![
        status(502, ""),
        status(503, ""),
        status(500, ""),
        status(500, ""),
    ])
    .await;
    let (c, _) = client(&base);
    assert_eq!(c.me().await, Err(Error::Server { status: 500 }));
    assert_eq!(log.lock().unwrap().requests.len(), 4);
}

#[tokio::test]
async fn library_writes_use_uris_query_in_batches_of_40() {
    let (base, log) = mock(vec![ok(""), ok("")]).await;
    let (c, _) = client(&base);
    let uris: Vec<_> = (0..45)
        .map(|i| SpotifyUri::parse(&format!("spotify:track:t{i}")).unwrap())
        .collect();
    c.library_save(&uris).await.unwrap();
    let reqs = &log.lock().unwrap().requests;
    assert_eq!(reqs.len(), 2);
    assert!(reqs[0].starts_with("PUT /me/library?uris=spotify%3Atrack%3At0%2C"));
    assert_eq!(reqs[0].matches("%2C").count(), 39);
    assert_eq!(reqs[1].matches("%2C").count(), 4);
}

#[tokio::test]
async fn play_context_from_track_targets_device() {
    let (base, log) = mock(vec![status(204, "")]).await;
    let (c, _) = client(&base);
    let target = PlayTarget::Context {
        context: SpotifyUri::parse("spotify:album:a1").unwrap(),
        start_at: Some(SpotifyUri::parse("spotify:track:t9").unwrap()),
    };
    c.play(Some("dev1"), &target).await.unwrap();
    let r = &log.lock().unwrap().requests[0];
    assert!(r.starts_with("PUT /me/player/play?device_id=dev1"));
    assert!(r.contains(r#""context_uri":"spotify:album:a1""#));
    assert!(r.contains(r#""offset":{"uri":"spotify:track:t9"}"#));
}

#[tokio::test]
async fn play_liked_uses_collection_context_with_offset() {
    let (base, log) = mock(vec![status(204, "")]).await;
    let (c, _) = client(&base);
    let target = PlayTarget::Liked {
        user_id: "persona1".into(),
        start_at: Some(SpotifyUri::parse("spotify:track:t3").unwrap()),
    };
    c.play(None, &target).await.unwrap();
    let r = &log.lock().unwrap().requests[0];
    assert!(r.starts_with("PUT /me/player/play"));
    assert!(r.contains(r#""context_uri":"spotify:user:persona1:collection""#));
    assert!(r.contains(r#""offset":{"uri":"spotify:track:t3"}"#));
}

#[tokio::test]
async fn play_tracks_at_sends_position_offset() {
    let (base, log) = mock(vec![status(204, ""), status(204, "")]).await;
    let (c, _) = client(&base);
    let uris = vec![
        SpotifyUri::parse("spotify:track:t1").unwrap(),
        SpotifyUri::parse("spotify:track:t2").unwrap(),
    ];
    let at = |start, ms| PlayTarget::TracksAt {
        uris: uris.clone(),
        start,
        position: Duration::from_millis(ms),
    };
    c.play(None, &at(1, 1500)).await.unwrap();
    c.play(None, &at(0, 0)).await.unwrap();
    let requests = &log.lock().unwrap().requests;
    let r = &requests[0];
    assert!(r.contains(r#""uris":["spotify:track:t1","spotify:track:t2"]"#));
    assert!(r.contains(r#""offset":{"position":1}"#));
    assert!(r.contains(r#""position_ms":1500"#));
    // Desde el comienzo no hace falta nada que Spotify pueda rechazar.
    let r = &requests[1];
    assert!(!r.contains("offset") && !r.contains("position_ms"));
}

#[tokio::test]
async fn search_caps_limit_and_maps_types() {
    let (base, log) = mock(vec![ok(
        r#"{"tracks":{"items":[{"uri":"spotify:track:x1","name":"Uno","duration_ms":1000,"artists":[]}],"offset":0,"total":1,"next":null},
            "artists":{"items":[null,{"uri":"spotify:artist:y1","name":"Dos"}],"offset":0,"total":1,"next":null}}"#,
    )])
    .await;
    let (c, _) = client(&base);
    let r = c
        .search("uno dos", &[SearchType::Track, SearchType::Artist], 0)
        .await
        .unwrap();
    assert_eq!(r.tracks.len(), 1);
    assert_eq!(r.artists.len(), 1);
    assert!(r.albums.is_empty());
    let req = &log.lock().unwrap().requests[0];
    assert!(req.contains("type=track%2Cartist"));
    assert!(req.contains("limit=10"));
}

#[tokio::test]
async fn playlist_tracks_use_items_endpoint() {
    let (base, log) = mock(vec![ok(
        r#"{"items":[{"item":{"type":"track","uri":"spotify:track:a","name":"A","duration_ms":1}}],"offset":100,"total":250,"next":"more"}"#,
    )])
    .await;
    let (c, _) = client(&base);
    let p = c
        .playlist_tracks(&SpotifyUri::parse("spotify:playlist:p1").unwrap(), 100)
        .await
        .unwrap();
    assert_eq!(p.next_offset(), Some(101));
    assert!(
        log.lock().unwrap().requests[0].starts_with("GET /playlists/p1/items?limit=100&offset=100")
    );
}

#[tokio::test]
async fn player_without_active_device_is_none() {
    let (base, _) = mock(vec![status(204, "")]).await;
    let (c, _) = client(&base);
    assert!(c.player().await.unwrap().is_none());
}

#[tokio::test]
async fn player_maps_state_and_nested_disallows() {
    let (base, log) = mock(vec![ok(r#"{
        "device":{"id":"d1","name":"Cocina","type":"Speaker","is_active":true,"volume_percent":40,"supports_volume":true},
        "repeat_state":"context","shuffle_state":true,"context":{"uri":"spotify:album:al"},
        "timestamp":1,"progress_ms":61000,"is_playing":false,
        "item":{"type":"track","uri":"spotify:track:a","name":"A","duration_ms":200000,
                "artists":[{"uri":"spotify:artist:x","name":"X"}]},
        "actions":{"disallows":{"resuming":false,"seeking":true}}}"#)])
    .await;
    let (c, _) = client(&base);
    let (device, state) = c.player().await.unwrap().unwrap();
    assert_eq!(device.unwrap().name, "Cocina");
    assert_eq!(state.status, jack45_core::playback::PlaybackStatus::Paused);
    assert_eq!(state.repeat, jack45_core::playback::RepeatMode::Context);
    assert!(state.shuffle && state.is_active);
    assert_eq!(state.volume, Some(40));
    assert!(!state.actions.seek && state.actions.resume);
    let pos = state.position.unwrap();
    assert_eq!(pos.position, Duration::from_secs(61));
    assert_eq!(pos.speed, 0.0);
    assert_eq!(state.item.unwrap().artists, vec!["X".to_string()]);
    assert!(
        log.lock().unwrap().requests[0]
            .starts_with("GET /me/player?additional_types=track%2Cepisode")
    );
}
