//! 나갔다 들어오거나 서버나 DB가 꺼져도 캐릭터가 남아 있는지.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use protocol::{ServerMsg, dir, kick};
use serde_json::json;
use server::Server;
use sqlx::postgres::PgConnectOptions;
use sqlx::{Connection, Executor, PgConnection};
use tokio::io::copy_bidirectional;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::time::sleep;

use crate::client::{
    BOTH, Client, PASSWORD, PATIENCE, Via, admin, config_on as config, get, guest, member, post,
    post_guest,
};
use crate::database::Database;

/// 저장된 자리. 한 번도 저장되지 않았으면 `None`.
pub async fn saved_place(db: &mut PgConnection, name: &str) -> Option<(u8, u8)> {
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
    let taken = post_guest(&server, json!({ "nickname": "나그네", "weapon": 9 })).await;
    assert_eq!(taken.error(), (409, "nickname_taken".into()));
    conn.execute("UPDATE characters SET level = 7, exp = 123")
        .await
        .unwrap();

    let (mut client, _) = Client::join(&server, Via::WebTransport, &token).await;
    let mut place = (0, 0);
    for seq in 1..=4 {
        place = client.walk(seq, dir::DOWN).await;
    }
    drop(client);
    wait_until_saved_at(&mut conn, "나그네", place).await;

    let (mut client, me) = Client::join(&server, Via::WebSocket, &token).await;
    assert_eq!((me.1, me.2), place);
    let place = client.walk(1, dir::RIGHT).await;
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
        let place = client.walk(1, i as u8 % 4).await;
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
        place = client.walk(1, dir::DOWN).await;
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

/// 한 칸 걷고 나간 사람의 저장이 밀려 있는 서버.
struct Backlog {
    server: Server,
    conn: PgConnection,
    token: String,
    left_at: (u8, u8),
    _db: Database,
}

impl Backlog {
    async fn of(token: impl AsyncFnOnce(&Server) -> String) -> Self {
        let db = Database::new().await;
        let (mut conn, mut other) = (db.connect().await, db.connect().await);
        let server = Server::start(config(&db.options())).await.unwrap();
        let token = token(&server).await;
        let (mut client, _) = Client::join(&server, Via::WebSocket, &token).await;
        let mut held = other.begin().await.unwrap();
        held.execute("SELECT FROM characters FOR UPDATE")
            .await
            .unwrap();
        let left_at = client.walk(1, dir::DOWN).await;
        drop(client);
        // 두 번째로 실패한 뒤에는 2초 쉬었다가 다시 저장한다. 그사이에는 잠겨 있지 않다.
        while metric(&server, "game_save_failures_total ").await < 4.0 {
            sleep(Duration::from_millis(20)).await;
        }
        held.commit().await.unwrap();
        assert_ne!(saved_place(&mut conn, "나그네").await, Some(left_at));
        Self {
            server,
            conn,
            token,
            left_at,
            _db: db,
        }
    }

    async fn assert_waiting(&self) {
        let unsaved = metric(&self.server, "game_unsaved_characters ").await;
        assert_eq!(unsaved, 1.0, "저장이 먼저 끝나 시험이 되지 않음");
    }

    async fn wait_until_saved(&self) {
        while metric(&self.server, "game_unsaved_characters ").await > 0.0 {
            sleep(Duration::from_millis(20)).await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn a_late_save_does_not_undo_what_happened_after_leaving() {
    tokio::join!(register_after_leaving(), withdraw_after_leaving());
}

async fn register_after_leaving() {
    let mut late = Backlog::of(async |server: &Server| guest(server, "나그네").await).await;
    let server = &late.server;
    let body = json!({ "id": "traveler", "password": PASSWORD });
    let registered = post(server, "/api/register", &late.token, body).await;
    let rights = json!({ "on": true });
    let granted = admin(server, "/admin/characters/나그네/admin", Some(rights)).await;
    assert_eq!(granted.status, 204);
    late.assert_waiting().await;

    let token = registered.token();
    let (mut client, me) = Client::join(server, Via::WebSocket, &token).await;
    late.assert_waiting().await;
    assert_eq!((me.1, me.2), late.left_at);
    client.say("/도움").await;
    client.hear("/처리").await;
    late.wait_until_saved().await;
    let saved: (bool, bool) = sqlx::query_as("SELECT guest, admin FROM characters")
        .fetch_one(&mut late.conn)
        .await
        .unwrap();
    assert_eq!(saved, (false, true));
    late.server.shutdown().await.unwrap();
}

async fn withdraw_after_leaving() {
    let late = async |server: &Server| member(server, "나그네", "traveler").await;
    let mut late = Backlog::of(late).await;
    let body = json!({ "password": PASSWORD });
    let withdrawn = post(&late.server, "/api/withdraw", &late.token, body).await;
    assert_eq!(withdrawn.status, 204);
    // 이름을 바로 이어받은 사람에게 옛 저장이 섞이지 않는다.
    let token = member(&late.server, "나그네", "traveler").await;
    late.assert_waiting().await;
    late.wait_until_saved().await;
    assert_eq!(saved_place(&mut late.conn, "나그네").await, None);
    Client::join(&late.server, Via::WebSocket, &token).await;
    late.server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn two_servers_do_not_write_to_one_database() {
    let db = Database::new().await;
    let mut server = Server::start(config(&db.options())).await.unwrap();
    let refused = Server::start(config(&db.options())).await.err().unwrap();
    assert!(refused.to_string().contains("다른 서버가"), "{refused}");

    // DB와 끊긴 사이에 다른 서버가 떴으면 하던 쪽이 물러난다.
    let token = guest(&server, "나그네").await;
    let (mut client, _) = Client::join(&server, Via::WebSocket, &token).await;
    let cut = "SELECT pg_terminate_backend(pid) FROM pg_stat_activity
               WHERE application_name LIKE 'mdg-lease-%' AND datname = current_database()";
    db.connect().await.execute(cut).await.unwrap();
    let second = Server::start(config(&db.options())).await.unwrap();
    assert_eq!(client.kicked().await, Some(kick::SHUTDOWN));
    server.game_ended().await;
    server.shutdown().await.unwrap();
    Client::join(&second, Via::WebSocket, &token).await;
    second.shutdown().await.unwrap();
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
    let left_at = leaving.walk(1, dir::DOWN).await;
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
    let new = post_guest(&server, json!({ "nickname": "새사람", "weapon": 1 })).await;
    assert_eq!(new.error(), (500, "internal".into()));

    // 하던 사람은 느려지지도 않는다.
    let mut place = (0, 0);
    for seq in 1..=10 {
        let asked = Instant::now();
        place = staying
            .walk(seq, [dir::RIGHT, dir::DOWN][usize::from(seq) % 2])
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
