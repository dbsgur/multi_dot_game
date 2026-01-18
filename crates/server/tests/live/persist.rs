//! 나갔다 들어오거나 서버나 DB가 꺼져도 캐릭터가 남아 있는지.

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use protocol::{ServerMsg, dir, kick};
use serde_json::json;
use server::{Config, Server};
use sqlx::postgres::PgConnectOptions;
use sqlx::{ConnectOptions, Connection, Executor, PgConnection};
use tokio::io::copy_bidirectional;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::time::sleep;
use tokio_tungstenite::connect_async;

use crate::client::{BOTH, Client, PATIENCE, Via, config_storing_in, get, guest, http, post_guest};
use crate::database::Database;

fn config(options: &PgConnectOptions) -> Config {
    config_storing_in("DATABASE_URL", options.to_url_lossy().as_str())
}

/// 받아들여질 때까지 기다리며 한 칸 걷고, 도착한 자리를 돌려준다.
async fn walk(client: &mut Client, seq: u16, dir: u8) -> (u8, u8) {
    client.step(seq, dir).await;
    client
        .expect("StepAck", |msg| match msg {
            ServerMsg::StepAck { seq: got, x, y, .. } => (*got == seq).then_some((*x, *y)),
            _ => None,
        })
        .await
}

/// 저장된 자리. 한 번도 저장되지 않았으면 `None`.
async fn saved_place(db: &mut PgConnection, name: &str) -> Option<(u8, u8)> {
    let (x, y): (Option<i16>, Option<i16>) =
        sqlx::query_as("SELECT x, y FROM characters WHERE name = $1")
            .bind(name)
            .fetch_one(db)
            .await
            .unwrap();
    x.zip(y).map(|(x, y)| (x as u8, y as u8))
}

async fn wait_until_saved_at(db: &mut PgConnection, name: &str, place: (u8, u8)) {
    let started = Instant::now();
    while saved_place(db, name).await != Some(place) {
        assert!(started.elapsed() < 2 * PATIENCE, "{name}이 저장되지 않음");
        sleep(Duration::from_millis(50)).await;
    }
}

async fn metric(server: &Server, name: &str) -> f64 {
    let body = get(server, "/metrics").await.body;
    let line = body.lines().find_map(|line| line.strip_prefix(name));
    line.unwrap_or_else(|| panic!("{name}이 없음\n{body}"))
        .trim()
        .parse()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn a_character_continues_after_leaving_and_after_a_restart() {
    let db = Database::new().await;
    let mut conn = db.connect().await;
    let server = Server::start(config(&db.options())).await.unwrap();
    let token = guest(&server, "나그네").await;
    let taken = post_guest(&server, json!({ "nickname": "나그네", "job": 1 })).await;
    assert_eq!(taken.error(), (409, "nickname_taken".into()));
    conn.execute("UPDATE characters SET level = 7, exp = 123")
        .await
        .unwrap();

    let (mut client, _) = Client::join(&server, Via::WebTransport, &token).await;
    let mut place = (0, 0);
    for seq in 1..=4 {
        place = walk(&mut client, seq, dir::DOWN).await;
    }
    drop(client);
    wait_until_saved_at(&mut conn, "나그네", place).await;

    let (mut client, me) = Client::join(&server, Via::WebSocket, &token).await;
    assert_eq!((me.1, me.2), place);
    let place = walk(&mut client, 1, dir::RIGHT).await;
    server.shutdown().await.unwrap();
    assert_eq!(client.kicked().await, Some(kick::SHUTDOWN));
    assert_eq!(saved_place(&mut conn, "나그네").await, Some(place));

    let server = Server::start(config(&db.options())).await.unwrap();
    let (_client, me) = Client::join(&server, Via::WebSocket, &token).await;
    assert_eq!((me.1, me.2), place);
    server.shutdown().await.unwrap();
    let growth: (i16, i64) = sqlx::query_as("SELECT level, exp FROM characters")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    assert_eq!(growth, (7, 123));
}

#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn shutting_down_saves_everyone_first() {
    let db = Database::new().await;
    let server = Server::start(config(&db.options())).await.unwrap();
    let mut clients = Vec::new();
    for i in 0..60_u16 {
        let name = format!("사람{i}");
        let token = guest(&server, &name).await;
        let via = BOTH[usize::from(i) % 2];
        clients.push((name, Client::join(&server, via, &token).await.0));
    }
    let mut places = Vec::new();
    for (i, (name, client)) in clients.iter_mut().enumerate() {
        let place = walk(client, 1, i as u8 % 4).await;
        places.push((name.clone(), place));
    }
    server.shutdown().await.unwrap();

    let mut conn = db.connect().await;
    for (name, place) in places {
        assert_eq!(saved_place(&mut conn, &name).await, Some(place), "{name}");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn rejoining_before_the_save_finishes_continues_from_memory() {
    let db = Database::new().await;
    let (mut conn, mut other) = (db.connect().await, db.connect().await);
    let server = Server::start(config(&db.options())).await.unwrap();
    let token = guest(&server, "나그네").await;
    let (mut client, _) = Client::join(&server, Via::WebSocket, &token).await;

    // 줄을 잠가 두면 저장도, DB에서 읽는 로그인도 끝나지 못한다.
    let mut held = other.begin().await.unwrap();
    held.execute("SELECT FROM characters FOR UPDATE")
        .await
        .unwrap();
    let mut place = (0, 0);
    for round in 0..3 {
        place = walk(&mut client, 1, dir::DOWN).await;
        drop(client);
        let me;
        (client, me) = Client::join(&server, BOTH[round % 2], &token).await;
        assert_eq!((me.1, me.2), place);
    }
    assert_ne!(saved_place(&mut conn, "나그네").await, Some(place));
    held.commit().await.unwrap();
    wait_until_saved_at(&mut conn, "나그네", place).await;
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn a_guest_unseen_for_a_month_has_to_start_over() {
    let db = Database::new().await;
    let server = Server::start(config(&db.options())).await.unwrap();
    let (old, recent) = (guest(&server, "오래됨").await, guest(&server, "최근").await);
    server.shutdown().await.unwrap();
    let month_ago = "UPDATE characters SET last_seen_at = now() - interval '31 days'
                     WHERE name = '오래됨'";
    let mut conn = db.connect().await;
    conn.execute(month_ago).await.unwrap();

    let server = Server::start(config(&db.options())).await.unwrap();
    let count = "SELECT count(*) FROM characters";
    while sqlx::query_scalar::<_, i64>(count)
        .fetch_one(&mut conn)
        .await
        .unwrap()
        > 1
    {
        sleep(Duration::from_millis(20)).await;
    }
    let mut client = Client::connect(&server, Via::WebSocket).await;
    client.hello(&old).await;
    assert_eq!(client.kicked().await, Some(kick::BAD_TOKEN));
    Client::join(&server, Via::WebSocket, &recent).await;
    server.shutdown().await.unwrap();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outage {
    /// 연결이 바로 끊긴다. DB 프로세스가 꺼졌을 때.
    Refused,
    /// 연결은 그대로인데 아무 답이 없다. DB가 있는 컴퓨터가 멈추거나 사라졌을 때.
    Silent,
}

/// 서버와 DB 사이의 중계. 장애가 나기 전에 맺은 연결은 장애가 끝나도 돌아오지 않는다.
struct Relay {
    addr: SocketAddr,
    outage: watch::Sender<Option<Outage>>,
}

impl Relay {
    async fn start(database: &PgConnectOptions) -> Self {
        let target = format!("{}:{}", database.get_host(), database.get_port());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (outage, _) = watch::channel(None);
        let state = outage.clone();
        tokio::spawn(async move {
            while let Ok((mut server, _)) = listener.accept().await {
                let mut state = state.subscribe();
                let target = target.clone();
                tokio::spawn(async move {
                    let mut database = TcpStream::connect(target).await.unwrap();
                    let outage = tokio::select! {
                        _ = copy_bidirectional(&mut server, &mut database) => return,
                        outage = state.wait_for(Option::is_some) => *outage.unwrap(),
                    };
                    if outage == Some(Outage::Silent) {
                        std::future::pending::<()>().await;
                    }
                });
            }
        });
        Self { addr, outage }
    }

    fn options(&self, database: &PgConnectOptions) -> PgConnectOptions {
        let host = self.addr.ip().to_string();
        database.clone().host(&host).port(self.addr.port())
    }
}

#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn play_goes_on_while_the_database_is_gone() {
    tokio::join!(survive(Outage::Refused), survive(Outage::Silent));
}

async fn survive(outage: Outage) {
    let db = Database::new().await;
    let mut conn = db.connect().await;
    let relay = Relay::start(&db.options()).await;
    let server = Server::start(config(&relay.options(&db.options())))
        .await
        .unwrap();
    let (stays, leaves) = (
        guest(&server, "남는이").await,
        guest(&server, "가는이").await,
    );
    let (mut staying, _) = Client::join(&server, Via::WebTransport, &stays).await;
    let (mut leaving, _) = Client::join(&server, Via::WebSocket, &leaves).await;

    relay.outage.send_replace(Some(outage));
    let left_at = walk(&mut leaving, 1, dir::DOWN).await;
    drop(leaving);

    // 새로 들어오려는 사람에게는 이유를 알려 준다.
    let mut refused = Client::connect(&server, Via::WebSocket).await;
    refused.hello(&leaves).await;
    let asked = Instant::now();
    let text = refused
        .expect("Kick", |msg| match msg {
            ServerMsg::Kick {
                reason: kick::SHUTDOWN,
                text,
            } => Some(text.clone()),
            _ => None,
        })
        .await;
    assert!(text.contains("캐릭터를 불러올 수 없습니다"), "{text}");
    assert!(
        asked.elapsed() < Duration::from_secs(6),
        "{:?}",
        asked.elapsed()
    );
    let new = post_guest(&server, json!({ "nickname": "새사람", "job": 0 })).await;
    assert_eq!(new.error(), (500, "internal".into()));

    // 하던 사람은 느려지지도 않는다.
    let mut place = (0, 0);
    for seq in 1..=10 {
        let asked = Instant::now();
        place = walk(
            &mut staying,
            seq,
            [dir::RIGHT, dir::DOWN][usize::from(seq) % 2],
        )
        .await;
        let took = asked.elapsed();
        assert!(took < Duration::from_millis(600), "{took:?}");
    }
    assert_eq!(metric(&server, "game_unsaved_characters ").await, 1.0);
    assert!(metric(&server, "game_oldest_unsaved_seconds ").await > 2.0);
    assert!(metric(&server, "game_save_failures_total ").await >= 1.0);
    assert_eq!(metric(&server, "game_saves_refused_total ").await, 0.0);
    assert_ne!(saved_place(&mut conn, "가는이").await, Some(left_at));

    relay.outage.send_replace(None);
    wait_until_saved_at(&mut conn, "가는이", left_at).await;
    let (_client, me) = Client::join(&server, Via::WebSocket, &leaves).await;
    assert_eq!((me.1, me.2), left_at);
    server.shutdown().await.unwrap();
    assert_eq!(saved_place(&mut conn, "남는이").await, Some(place));
}

/// 따로 띄운 서버 프로세스.
struct Process {
    child: Child,
    addr: SocketAddr,
    /// 닫으면 서버가 로그를 쓰다 실패한다.
    _log: BufReader<ChildStdout>,
}

impl Process {
    fn start(database: &Database) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_server"))
            .env("DATABASE_URL", database.options().to_url_lossy().as_str())
            .env("MEMORY_STORE", "0")
            .env("HTTP_ADDR", "127.0.0.1:0")
            .env("WT_ADDR", "")
            .env("RUST_LOG", "info")
            .env("NO_COLOR", "1")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut log = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        let addr = loop {
            line.clear();
            assert!(log.read_line(&mut line).unwrap() > 0, "서버가 뜨지 않음");
            if let Some((_, addr)) = line.split_once("WebSocket: http://") {
                break addr.trim().parse().unwrap();
            }
        };
        Self {
            child,
            addr,
            _log: log,
        }
    }

    async fn join(&self, token: &str) -> (Client, (u8, u8)) {
        let url = format!("ws://{}/ws", self.addr);
        let mut client = Client::over_websocket(connect_async(url).await.unwrap().0);
        client.hello(token).await;
        let (_, x, y) = client.welcome().await;
        (client, (x, y))
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
    }
}

#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn a_killed_server_loses_30_seconds_at_most_and_a_stopped_one_nothing() {
    let db = Database::new().await;
    let mut conn = db.connect().await;
    let mut server = Process::start(&db);
    let headers = "Content-Type: application/json\r\n";
    let body = json!({ "nickname": "나그네", "job": 0 }).to_string();
    let created = http(server.addr, "POST", "/api/guest", headers, &body).await;
    let token = created.json()["token"].as_str().unwrap().to_owned();

    let (mut client, start) = server.join(&token).await;
    let started = Instant::now();
    let mut history = vec![(Instant::now(), start)];
    let mut seq = 0;
    while started.elapsed() < Duration::from_secs(33) {
        seq += 1;
        let dir = [dir::RIGHT, dir::DOWN, dir::LEFT, dir::UP][usize::from(seq / 5) % 4];
        history.push((Instant::now(), walk(&mut client, seq, dir).await));
    }
    server.child.kill().unwrap();
    server.child.wait().unwrap();

    let age = "SELECT extract(epoch FROM clock_timestamp() - last_seen_at)::float8 FROM characters";
    let age: f64 = sqlx::query_scalar(age).fetch_one(&mut conn).await.unwrap();
    assert!(age < 31.0, "{age}초 전에 저장됨");
    let saved_at = Instant::now() - Duration::from_secs_f64(age);
    let place = saved_place(&mut conn, "나그네").await.unwrap();
    let near = |at: Instant| at.max(saved_at) - at.min(saved_at) < Duration::from_secs(1);
    assert!(history.iter().any(|&(at, seen)| near(at) && seen == place));

    let mut server = Process::start(&db);
    let (mut client, me) = server.join(&token).await;
    assert_eq!(me, place);
    let place = walk(&mut client, 1, dir::RIGHT).await;
    let pid = server.child.id().to_string();
    let terminated = Command::new("kill").args(["-TERM", &pid]).status().unwrap();
    assert!(terminated.success());
    assert_eq!(client.kicked().await, Some(kick::SHUTDOWN));
    assert!(server.child.wait().unwrap().success());
    assert_eq!(saved_place(&mut conn, "나그네").await, Some(place));
}
