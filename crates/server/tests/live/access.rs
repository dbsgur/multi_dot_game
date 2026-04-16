//! 들어올 수 없는 접속과 HTTP API.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::client::{
    BOTH, Client, PATIENCE, Via, config, connect_quic, connect_web_transport, connect_websocket,
    get, guest, http, http_over, post_guest,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use protocol::{ClientMsg, MAX_CLIENT_FRAME, PROTOCOL_VERSION, ServerMsg, dir, kick};
use serde_json::json;
use server::{Server, TlsFiles};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls;
use tokio_tungstenite::tungstenite::Error as WsError;
use wtransport::Identity;

#[tokio::test(flavor = "multi_thread")]
async fn bad_logins_are_kicked_with_a_reason() {
    let server = Server::start(config()).await.unwrap();
    let hello = |version, token: &str| ClientMsg::Hello {
        version,
        token: token.to_owned(),
    };
    for via in BOTH {
        for (msg, reason) in [
            (hello(PROTOCOL_VERSION, "모르는 토큰"), kick::BAD_TOKEN),
            (hello(PROTOCOL_VERSION, ""), kick::BAD_TOKEN),
            (hello(PROTOCOL_VERSION + 1, "x"), kick::VERSION),
            (ClientMsg::Ping { t: 1 }, kick::BAD_TOKEN),
        ] {
            let mut client = Client::connect(&server, via).await;
            client.send(&msg).await;
            assert_eq!(client.kicked().await, Some(reason), "{via:?} {msg:?}");
        }
        // 형식이 다른 새 버전의 Hello도 버전 문제로 안내한다.
        let mut client = Client::connect(&server, via).await;
        client.send_raw(vec![0x01, 99, 7]).await;
        assert_eq!(client.kicked().await, Some(kick::VERSION));
    }
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn silent_and_oversized_clients_are_dropped() {
    let server = Server::start(config()).await.unwrap();
    for via in BOTH {
        let mut silent = Client::connect(&server, via).await;
        assert_eq!(silent.kicked().await, None);

        let token = guest(
            &server,
            if via == Via::WebSocket {
                "하나"
            } else {
                "둘이"
            },
        )
        .await;
        let (mut client, _) = Client::join(&server, via, &token).await;
        client.send_raw(vec![0x03; MAX_CLIENT_FRAME + 1]).await;
        assert_eq!(client.kicked().await, None);
    }
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn flooding_is_kicked() {
    let server = Server::start(config()).await.unwrap();
    for (via, name) in BOTH.into_iter().zip(["도배하나", "도배둘"]) {
        let token = guest(&server, name).await;
        let (mut client, _) = Client::join(&server, via, &token).await;
        for seq in 0..300 {
            client.step(seq, dir::LEFT).await;
        }
        assert_eq!(client.kicked().await, Some(kick::RATE_LIMIT), "{via:?}");
    }

    let token = guest(&server, "도배셋").await;
    let (mut client, _) = Client::join(&server, Via::WebSocket, &token).await;
    for _ in 0..300 {
        client.websocket_ping().await;
    }
    assert_eq!(client.kicked().await, Some(kick::RATE_LIMIT));
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_server_says_so() {
    let mut config = config();
    config.max_players = 1;
    let server = Server::start(config).await.unwrap();
    let (a, b) = (guest(&server, "하나").await, guest(&server, "둘이").await);
    let (_first, _) = Client::join(&server, Via::WebSocket, &a).await;
    let mut second = Client::connect(&server, Via::WebTransport).await;
    second.hello(&b).await;
    let (reason, text) = second.farewell().await.unwrap();
    assert_eq!(
        (reason, &*text),
        (kick::SERVER_FULL, "서버가 가득 찼습니다.")
    );
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn shutting_down_tells_everyone() {
    let server = Server::start(config()).await.unwrap();
    let mut clients = Vec::new();
    for (via, name) in BOTH.into_iter().zip(["하나", "둘이"]) {
        let token = guest(&server, name).await;
        clients.push(Client::join(&server, via, &token).await.0);
    }
    let started = std::time::Instant::now();
    let stop = tokio::spawn(server.shutdown());
    for client in &mut clients {
        let (reason, text) = client.farewell().await.unwrap();
        assert_eq!(
            (reason, &*text),
            (kick::SHUTDOWN, "서버를 다시 시작합니다.")
        );
    }
    drop(clients);
    stop.await.unwrap().unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn only_known_pages_may_connect() {
    let mut config = config();
    config.allow_missing_origin = false;
    config.allowed_origins = vec!["https://play.example".into()];
    let server = Server::start(config).await.unwrap();
    let info = get(&server, "/api/info").await.json();
    let url = info["wt"]["url"].as_str().unwrap();
    let hash = info["wt"]["cert_hash"].as_str().unwrap();

    for (origin, ok) in [
        (Some("https://play.example"), true),
        (Some("https://evil.example"), false),
        (None, false),
    ] {
        match connect_websocket(&server, origin).await {
            Ok(_) => assert!(ok, "{origin:?}"),
            Err(WsError::Http(response)) => assert!(!ok && response.status() == 403),
            Err(other) => panic!("{other}"),
        }
        let connected = connect_web_transport(url, hash, origin).await.is_ok();
        assert_eq!(connected, ok, "{origin:?}");
    }
    let wrong_path = url.replace("/wt", "/other");
    let origin = Some("https://play.example");
    assert!(
        connect_web_transport(&wrong_path, hash, origin)
            .await
            .is_err()
    );

    let preflight = |origin: &str| {
        let headers = format!(
            "Origin: {origin}\r\nAccess-Control-Request-Method: POST\r\n\
             Access-Control-Request-Headers: authorization,content-type\r\n"
        );
        let addr = server.http_addr();
        async move { http(addr, "OPTIONS", "/api/guest", &headers, "").await.head }
    };
    let allowed = preflight("https://play.example").await;
    assert!(allowed.contains("access-control-allow-origin: https://play.example"));
    assert!(allowed.contains("access-control-allow-headers: content-type,authorization"));
    assert!(
        !preflight("https://evil.example")
            .await
            .contains("allow-origin")
    );
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn connections_per_address_are_limited() {
    let mut config = config();
    config.connections_per_ip = 2;
    let server = Server::start(config).await.unwrap();
    let info = get(&server, "/api/info").await.json();
    let url = info["wt"]["url"].as_str().unwrap();
    let hash = info["wt"]["cert_hash"].as_str().unwrap();

    let first = Client::connect(&server, Via::WebSocket).await;
    let _second = Client::connect(&server, Via::WebTransport).await;
    match connect_websocket(&server, None).await {
        Err(WsError::Http(response)) => assert_eq!(response.status(), 429),
        other => panic!("{other:?}"),
    }
    assert!(connect_web_transport(url, hash, None).await.is_err());

    drop(first);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(connect_websocket(&server, None).await.is_ok());
    server.shutdown().await.unwrap();
}

/// 스트림을 쓰다 만 상대도 5초 뒤에는 끊기고, 그동안 한도에 세어진다.
#[tokio::test(flavor = "multi_thread")]
async fn half_open_web_transport_does_not_linger() {
    let mut config = config();
    config.connections_per_ip = 2;
    let server = Server::start(config).await.unwrap();
    let mut held = Vec::new();
    for _ in 0..2 {
        let quic = connect_quic(&server).await;
        let (mut send, recv) = quic.open_bi().await.unwrap();
        send.write_all(&[1]).await.unwrap();
        held.push((quic, send, recv));
    }
    let extra = connect_quic(&server).await;
    timeout(Duration::from_secs(1), extra.closed())
        .await
        .expect("한도를 넘은 연결이 남음");
    let connections = "game_connections{transport=\"webtransport\"}";
    let metrics = get(&server, "/metrics").await.body;
    assert!(metrics.contains(&format!("{connections} 2")), "{metrics}");

    for (quic, ..) in &held {
        timeout(PATIENCE, quic.closed())
            .await
            .expect("절차를 마치지 않은 연결이 남음");
    }
    Client::connect(&server, Via::WebTransport).await;
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn http_connections_are_limited_in_time_and_number() {
    let mut config = config();
    config.connections_per_ip = 1;
    let server = Server::start(config).await.unwrap();
    let connect = async || TcpStream::connect(server.http_addr()).await.unwrap();

    // 게임에 접속한 WebSocket은 HTTP 연결로 세지 않는다.
    let _player = Client::connect(&server, Via::WebSocket).await;
    let mut slow = Vec::new();
    for _ in 0..4 {
        let mut stream = connect().await;
        let request = "POST /api/guest HTTP/1.1\r\nHost: localhost\r\n\
                       Content-Type: application/json\r\nContent-Length: 500\r\n\r\n{";
        stream.write_all(request.as_bytes()).await.unwrap();
        slow.push(stream);
    }
    let mut response = String::new();
    let mut refused = connect().await;
    _ = timeout(
        Duration::from_secs(1),
        refused.read_to_string(&mut response),
    )
    .await
    .expect("한도를 넘은 연결이 남음");
    assert_eq!(response, "");

    for mut stream in slow {
        timeout(
            Duration::from_secs(12),
            stream.read_to_string(&mut response),
        )
        .await
        .expect("본문을 보내지 않는 연결이 남음")
        .unwrap();
        assert!(response.starts_with("HTTP/1.1 408"), "{response}");
        response.clear();
    }
    assert_eq!(get(&server, "/healthz").await.status, 200);
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn guest_api() {
    let mut config = config();
    config.guests_per_hour = 2;
    let server = Server::start(config).await.unwrap();
    let post = |body| post_guest(&server, body);

    for (body, status, code) in [
        (
            json!({ "nickname": "가", "weapon": 1 }),
            400,
            "invalid_nickname",
        ),
        (
            json!({ "nickname": "a b", "weapon": 1 }),
            400,
            "invalid_nickname",
        ),
        (
            json!({ "nickname": "병신", "weapon": 1 }),
            400,
            "banned_nickname",
        ),
        (
            json!({ "nickname": "나그네", "weapon": 0 }),
            400,
            "invalid_weapon",
        ),
        (json!({ "nickname": "나그네" }), 400, "bad_request"),
        (
            json!({ "nickname": "나그네", "weapon": 10 }),
            400,
            "invalid_weapon",
        ),
        (
            json!({ "nickname": "x".repeat(5000), "weapon": 1 }),
            400,
            "bad_request",
        ),
        // 인종은 셋뿐이고, 어느 부분에도 들지 않는 비트는 비어 있어야 한다.
        (
            json!({ "nickname": "나그네", "weapon": 1, "look": 3 }),
            400,
            "invalid_look",
        ),
        (
            json!({ "nickname": "나그네", "weapon": 1, "look": 1 << 18 }),
            400,
            "invalid_look",
        ),
        (
            json!({ "nickname": "나그네", "weapon": 1, "look": -1 }),
            400,
            "bad_request",
        ),
    ] {
        assert_eq!(post(body).await.error(), (status, code.to_owned()));
    }

    let created = post(json!({ "nickname": "Hero", "weapon": 9 }))
        .await
        .json();
    assert_eq!(created["name"], "Hero");
    assert_eq!(created["token"].as_str().unwrap().len(), 43);
    // 만들지 못한 것은 한도에 세지 않는다.
    for _ in 0..3 {
        let taken = post(json!({ "nickname": "HERO", "weapon": 1 })).await;
        assert_eq!(taken.error(), (409, "nickname_taken".into()));
    }
    assert_eq!(
        post(json!({ "nickname": "둘이", "weapon": 1 }))
            .await
            .status,
        200
    );
    let limited = post(json!({ "nickname": "셋이", "weapon": 1 })).await;
    assert_eq!(limited.error(), (429, "guest_limit".into()));
    assert_eq!(
        get(&server, "/none").await.error(),
        (404, "not_found".into())
    );
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn info_reflects_the_settings() {
    let mut config = config();
    config.signups_open = false;
    config.wt_addr = None;
    let server = Server::start(config).await.unwrap();
    let info = get(&server, "/api/info").await.json();
    assert_eq!(info["protocol"], PROTOCOL_VERSION);
    let map = std::fs::read("../../shared/map.bin").unwrap();
    assert_eq!(info["map_hash"], world::fnv1a(&map));
    assert_eq!(info["signups_open"], false);
    assert!(info["wt"].is_null());
    let refused = post_guest(&server, json!({ "nickname": "나그네", "weapon": 1 })).await;
    assert_eq!(refused.error(), (403, "signups_closed".into()));
    assert_eq!(get(&server, "/healthz").await.body, "ok");
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn metrics_need_the_admin_token_when_set() {
    let open = Server::start(config()).await.unwrap();
    let token = guest(&open, "나그네").await;
    let (mut client, _) = Client::join(&open, Via::WebTransport, &token).await;
    client.collect(Duration::from_millis(300)).await;
    let text = get(&open, "/metrics").await.body;
    for line in [
        "game_online_players 1",
        "game_connections{transport=\"webtransport\"} 1",
        "game_connections{transport=\"websocket\"} 0",
        "game_slow_kicks_total 0",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert!(!text.contains("game_sent_bytes_total{delivery=\"reliable\"} 0"));
    open.shutdown().await.unwrap();

    let mut config = config();
    config.admin_token = Some("비밀".into());
    let locked = Server::start(config).await.unwrap();
    let addr = locked.http_addr();
    assert_eq!(get(&locked, "/metrics").await.status, 401);
    for (token, status) in [("틀림", 401), ("비밀", 200)] {
        let header = format!("Authorization: Bearer {token}\r\n");
        let response = http(addr, "GET", "/metrics", &header, "").await;
        assert_eq!(response.status, status);
    }
    locked.shutdown().await.unwrap();
}

/// 새 인증서를 만들어 PEM으로 적고 해시를 돌려준다.
fn write_certificate(dir: &Path) -> String {
    let identity = Identity::self_signed(["localhost", "127.0.0.1"]).unwrap();
    let certificate = &identity.certificate_chain().as_slice()[0];
    std::fs::write(dir.join("cert.pem"), certificate.to_pem()).unwrap();
    std::fs::write(dir.join("key.pem"), identity.private_key().to_secret_pem()).unwrap();
    STANDARD.encode(certificate.hash().as_ref())
}

/// `dir`의 인증서만 믿는 HTTPS 요청.
async fn https_status(server: &Server, dir: &Path) -> anyhow::Result<u16> {
    use rustls::pki_types::pem::PemObject;
    let mut roots = rustls::RootCertStore::empty();
    roots.add(rustls::pki_types::CertificateDer::from_pem_file(
        dir.join("cert.pem"),
    )?)?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let tcp = TcpStream::connect(server.http_addr()).await?;
    let stream = TlsConnector::from(Arc::new(config))
        .connect("localhost".try_into()?, tcp)
        .await?;
    Ok(http_over(stream, "GET", "/healthz", "", "").await.status)
}

#[tokio::test(flavor = "multi_thread")]
async fn certificates_are_reloaded_without_dropping_anyone() {
    let dir = std::env::temp_dir().join(format!("dot-rpg-certs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let old_hash = write_certificate(&dir);

    let mut config = config();
    config.tls = Some(TlsFiles {
        cert: dir.join("cert.pem"),
        key: dir.join("key.pem"),
        check_every: Duration::from_millis(200),
    });
    let server = Server::start(config).await.unwrap();
    assert_eq!(https_status(&server, &dir).await.unwrap(), 200);

    let url = server.web_transport_url().unwrap().to_owned();
    let connection = connect_web_transport(&url, &old_hash, None).await.unwrap();
    let mut old = Client::over_web_transport(connection).await;

    // 짝이 맞지 않는 순간에는 예전 것을 계속 쓴다.
    std::fs::write(dir.join("cert.pem"), "깨진 파일").unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(connect_web_transport(&url, &old_hash, None).await.is_ok());

    let new_hash = write_certificate(&dir);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(connect_web_transport(&url, &old_hash, None).await.is_err());
    assert!(connect_web_transport(&url, &new_hash, None).await.is_ok());
    assert_eq!(https_status(&server, &dir).await.unwrap(), 200);

    // 먼저 맺은 연결은 그대로 쓸 수 있다.
    old.hello("모르는 토큰").await;
    let reason = old
        .expect("Kick", |msg| match msg {
            ServerMsg::Kick { reason, .. } => Some(*reason),
            _ => None,
        })
        .await;
    assert_eq!(reason, kick::BAD_TOKEN);

    server.shutdown().await.unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
