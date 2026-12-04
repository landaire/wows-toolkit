//! A bound server answering over loopback: REST answers and errors, the request checks, and the
//! WebSocket feed.

use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use jiff::Timestamp;
use serde_json::Value;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::Message;
use tokio_util::sync::CancellationToken;
use wows_core::game_types::ArenaId;
use wows_local_api::ApiError;
use wows_local_api::ApiFuture;
use wows_local_api::Backend;
use wows_local_api::ErrorCode;
use wows_local_api::ListenError;
use wows_local_api::LocalApiServer;
use wows_local_api::current_match::Build;
use wows_local_api::current_match::CurrentMatch;
use wows_local_api::current_match::MatchId;
use wows_local_api::current_match::SelfPlayer;
use wows_local_api::current_match::StatsStatus;
use wows_local_api::current_match::Team;
use wows_local_api::replay::ReplayDetail;
use wows_local_api::replay::ReplayPage;
use wows_local_api::replay::ReplayQuery;
use wows_local_api::replay::ReplayResults;
use wows_local_api::ship::Png;
use wows_local_api::ship::Ship;
use wows_local_api::ship::ShipImageKind;
use wows_local_api::ship::ShipIndex;
use wows_local_api::translation::Languages;
use wows_local_api::translation::TranslateRequest;
use wows_local_api::translation::Translation;
use wows_local_api::translation::Translations;

/// Answers translations by reversing the key; everything else is absent.
struct ReversingBackend;

impl Backend for ReversingBackend {
    fn ship(&self, ship: ShipIndex) -> ApiFuture<'_, Ship> {
        Box::pin(async move { Err(ApiError::new(ErrorCode::UnknownShip, format!("no ship {ship}"))) })
    }

    fn ship_image(&self, _ship: ShipIndex, _kind: ShipImageKind) -> ApiFuture<'_, Png> {
        Box::pin(async { Err(ApiError::new(ErrorCode::ImageNotFound, "no pictures")) })
    }

    fn translate(&self, request: TranslateRequest) -> ApiFuture<'_, Translations> {
        Box::pin(async move {
            let translations = request
                .keys
                .into_iter()
                .map(|key| {
                    let text = key.chars().rev().collect();
                    Translation { key, text: Some(text) }
                })
                .collect();
            Ok(Translations { language: request.language, build: Build::new(1), translations })
        })
    }

    fn languages(&self, _build: Option<Build>) -> ApiFuture<'_, Languages> {
        Box::pin(async { Ok(Languages { build: Build::new(1), current: None, available: vec!["en".to_owned()] }) })
    }

    fn replays(&self, _query: ReplayQuery) -> ApiFuture<'_, ReplayPage> {
        Box::pin(async { Ok(ReplayPage { replays: Vec::new(), next_offset: None }) })
    }

    fn replay(&self, arena_id: ArenaId) -> ApiFuture<'_, ReplayDetail> {
        Box::pin(async move { Err(ApiError::new(ErrorCode::UnknownReplay, format!("no replay {arena_id}"))) })
    }

    fn replay_results(&self, arena_id: ArenaId) -> ApiFuture<'_, ReplayResults> {
        Box::pin(async move { Err(ApiError::new(ErrorCode::UnknownReplay, format!("no replay {arena_id}"))) })
    }
}

struct Running {
    address: std::net::SocketAddr,
    feed: watch::Sender<Option<CurrentMatch>>,
    shutdown: CancellationToken,
    task: JoinHandle<()>,
}

impl Running {
    async fn start() -> Self {
        let (feed, receiver) = watch::channel(None);
        let server = LocalApiServer::bind("127.0.0.1:0".parse().unwrap(), Arc::new(ReversingBackend), receiver)
            .await
            .expect("an ephemeral loopback port binds");
        let address = server.endpoint().address();
        let shutdown = CancellationToken::new();
        let task = tokio::spawn(server.run(shutdown.clone()));

        Self { address, feed, shutdown, task }
    }

    async fn stop(self) {
        self.shutdown.cancel();
        tokio::time::timeout(Duration::from_secs(10), self.task)
            .await
            .expect("the server stops")
            .expect("the server task does not panic");
    }

    /// Sends one HTTP/1.1 request and reads the whole answer.
    async fn request(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> (u16, Value) {
        let mut stream = TcpStream::connect(self.address).await.unwrap();
        let mut text = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\nContent-Length: {}\r\n",
            self.address.port(),
            body.len()
        );
        for (name, value) in headers {
            text.push_str(&format!("{name}: {value}\r\n"));
        }
        text.push_str("\r\n");
        text.push_str(body);
        stream.write_all(text.as_bytes()).await.unwrap();

        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).await.unwrap();
        let answer = String::from_utf8(answer).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").expect("the answer has a head");
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();

        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }
}

fn battle(in_progress: bool) -> CurrentMatch {
    let empty = Team { average_win_rate: None, average_personal_rating: None, players: Vec::new() };

    CurrentMatch {
        match_id: MatchId::new(1_780_000_000),
        self_player: Some(SelfPlayer {
            name: Some("Recorder".to_owned()),
            account_id: None,
            entity_id: None,
            team_id: None,
            ship: None,
        }),
        started_at: Timestamp::from_second(1_780_000_000).unwrap(),
        in_progress,
        arena_id: None,
        build: Some(Build::new(13_699_633)),
        language: None,
        map_id: "spaces/16_OC_bees_to_honey".to_owned(),
        map: None,
        map_key: "IDS_SPACES/16_OC_BEES_TO_HONEY".to_owned(),
        scenario_id: "Domination".to_owned(),
        scenario: None,
        scenario_key: "IDS_SCENARIO_DOMINATION".to_owned(),
        battle_type: Some("RandomBattle".to_owned()),
        match_group: Some("pvp".to_owned()),
        rated: true,
        game_data_loaded: false,
        stats: StatsStatus::Idle,
        friendly: empty.clone(),
        enemy: empty,
    }
}

async fn next_json<S>(socket: &mut S) -> Value
where
    S: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let message = tokio::time::timeout(Duration::from_secs(10), socket.next())
        .await
        .expect("a message arrives")
        .expect("the socket stays open")
        .expect("the message reads");
    serde_json::from_str(message.to_text().expect("feed messages are text")).unwrap()
}

#[tokio::test]
async fn the_current_match_is_only_a_battle_in_progress() {
    let server = Running::start().await;

    for path in ["/api/v1/current-match", "/api/v1/last-match"] {
        let (status, body) = server.request("GET", path, &[], "").await;
        assert_eq!(status, 404);
        let code = if path.ends_with("current-match") { "no_match_in_progress" } else { "no_match" };
        assert_eq!(body["error"]["code"], code);
    }

    server.feed.send_replace(Some(battle(true)));
    let (status, body) = server.request("GET", "/api/v1/current-match", &[], "").await;
    assert_eq!(status, 200);
    assert_eq!(body["match_id"], 1_780_000_000);
    assert_eq!(body["map_key"], "IDS_SPACES/16_OC_BEES_TO_HONEY");
    assert_eq!(body["self_player"]["name"], "Recorder");
    assert_eq!(body["self_player"]["account_id"], Value::Null);

    let (status, body) = server.request("GET", "/api/v1/last-match", &[], "").await;
    assert_eq!(status, 200);
    assert_eq!(body["in_progress"], true);

    server.feed.send_replace(Some(battle(false)));
    let (status, body) = server.request("GET", "/api/v1/current-match", &[], "").await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], "no_match_in_progress");
    let (status, body) = server.request("GET", "/api/v1/last-match", &[], "").await;
    assert_eq!(status, 200);
    assert_eq!(body["in_progress"], false);

    server.stop().await;
}

#[tokio::test]
async fn translations_answer_one_key_or_a_batch() {
    let server = Running::start().await;

    let (status, body) = server.request("GET", "/api/v1/translate?key=IDS_A&lang=de", &[], "").await;
    assert_eq!(status, 200);
    assert_eq!(body, serde_json::json!({ "language": "de", "build": 1, "key": "IDS_A", "text": "A_SDI" }));

    let batch = r#"{"language":"fr","keys":["IDS_B","IDS_C"]}"#;
    let (status, body) =
        server.request("POST", "/api/v1/translate", &[("Content-Type", "application/json")], batch).await;
    assert_eq!(status, 200);
    assert_eq!(body["translations"][1], serde_json::json!({ "key": "IDS_C", "text": "C_SDI" }));

    server.stop().await;
}

#[tokio::test]
async fn foreign_hosts_and_pages_are_refused_and_local_pages_may_read() {
    let server = Running::start().await;

    let mut stream = TcpStream::connect(server.address).await.unwrap();
    stream
        .write_all(b"GET /api/v1/languages HTTP/1.1\r\nHost: rebound.example\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    assert!(answer.contains("forbidden_host"), "{answer}");

    let (status, body) = server.request("GET", "/api/v1/languages", &[("Origin", "https://tracker.example")], "").await;
    assert_eq!(status, 403);
    assert_eq!(body["error"]["code"], "forbidden_origin");

    let (status, _) = server.request("GET", "/api/v1/languages", &[("Origin", "http://localhost:5173")], "").await;
    assert_eq!(status, 200);

    server.stop().await;
}

#[tokio::test]
async fn the_socket_sends_the_snapshot_then_each_change() {
    let server = Running::start().await;
    let url = format!("ws://{}/api/v1/ws", server.address);
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.expect("the handshake completes");

    let first = next_json(&mut socket).await;
    assert_eq!(first, serde_json::json!({ "type": "snapshot", "match": null }));

    server.feed.send_replace(Some(battle(true)));
    let started = next_json(&mut socket).await;
    assert_eq!(started, serde_json::json!({ "type": "match_started", "match_id": 1_780_000_000 }));
    let snapshot = next_json(&mut socket).await;
    assert_eq!(snapshot["type"], "snapshot");
    assert_eq!(snapshot["match"]["in_progress"], true);

    server.feed.send_replace(Some(battle(false)));
    let ended = next_json(&mut socket).await;
    assert_eq!(ended, serde_json::json!({ "type": "match_ended", "match_id": 1_780_000_000 }));
    let cleared = next_json(&mut socket).await;
    assert_eq!(cleared, serde_json::json!({ "type": "snapshot", "match": null }));

    server.stop().await;
}

#[tokio::test]
async fn a_backend_error_keeps_its_code() {
    let server = Running::start().await;

    let (status, body) = server.request("GET", "/api/v1/ships/PJSB018", &[], "").await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], "unknown_ship");

    let (status, body) = server.request("GET", "/api/v1/ships/PASB001", &[], "").await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["message"], "no ship PASB001");

    // A numeric GameParams id does not name a ship in a path.
    let (status, body) = server.request("GET", "/api/v1/ships/4179605456", &[], "").await;
    assert_eq!(status, 400);
    assert_eq!(body["error"]["code"], "bad_request");

    server.stop().await;
}

/// Sends a WebSocket handshake with `host` and `origin` and reads the answer's head.
async fn handshake(address: std::net::SocketAddr, host: &str, origin: &str) -> String {
    let mut stream = TcpStream::connect(address).await.unwrap();
    let request = format!(
        "GET /api/v1/ws HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).await.unwrap();

    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        let read = tokio::time::timeout(Duration::from_secs(10), stream.read(&mut byte)).await.unwrap().unwrap();
        if read == 0 {
            break;
        }
        head.push(byte[0]);
    }

    String::from_utf8(head).unwrap().to_ascii_lowercase()
}

#[tokio::test]
async fn a_websocket_upgrade_passes_the_same_checks_as_rest() {
    let server = Running::start().await;
    let local = format!("127.0.0.1:{}", server.address.port());

    for (host, origin) in [
        (local.as_str(), "https://tracker.example"),
        (local.as_str(), "null"),
        ("rebound.example", "http://localhost:5173"),
    ] {
        let head = handshake(server.address, host, origin).await;
        assert!(head.starts_with("http/1.1 403"), "{host} {origin}: {head}");
        assert!(!head.contains("access-control-allow-origin"), "a refused origin is not echoed: {head}");
    }

    let head = handshake(server.address, &local, "http://localhost:5173").await;
    assert!(head.starts_with("http/1.1 101"), "{head}");
    assert!(head.contains("access-control-allow-origin: http://localhost:5173"), "{head}");

    server.stop().await;
}

#[tokio::test]
async fn only_loopback_addresses_are_bound() {
    let (_feed, receiver) = watch::channel(None);

    let refused = LocalApiServer::bind("0.0.0.0:0".parse().unwrap(), Arc::new(ReversingBackend), receiver).await;

    assert!(matches!(refused, Err(ListenError::NotLoopback { .. })));
}
