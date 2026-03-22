//! 따로 띄운 서버 프로세스를 갑자기 끄거나, 무엇을 적는지 본다.

use std::io::{BufRead, BufReader, Read};
use std::net::SocketAddr;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use protocol::{dir, kick};
use serde_json::{Value, json};
use sqlx::ConnectOptions;
use tokio_tungstenite::connect_async;

use crate::client::{Client, PASSWORD, Response, connect_web_transport, http};
use crate::database::Database;
use crate::persist::saved_place;

const ADMIN_TOKEN: &str = "operator-token-1234";

/// 따로 띄운 서버 프로세스.
struct Process {
    child: Child,
    addr: SocketAddr,
    /// 닫으면 서버가 로그를 쓰다 실패한다.
    log: BufReader<ChildStdout>,
}

impl Process {
    fn start(database: &Database, log_level: &str) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_server"))
            .env("DATABASE_URL", database.options().to_url_lossy().as_str())
            .env("MEMORY_STORE", "0")
            .env("HTTP_ADDR", "127.0.0.1:0")
            .env("WT_ADDR", "127.0.0.1:0")
            .env("ADMIN_TOKEN", ADMIN_TOKEN)
            .env("RUST_LOG", log_level)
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
        Self { child, addr, log }
    }

    async fn post(&self, path: &str, token: &str, body: Value) -> Response {
        let headers =
            format!("Content-Type: application/json\r\nAuthorization: Bearer {token}\r\n");
        http(self.addr, "POST", path, &headers, &body.to_string()).await
    }

    /// 끄고 나서, 켠 뒤로 적은 것을 모두 읽는다.
    async fn stop(mut self) -> String {
        let pid = self.child.id().to_string();
        let asked = Command::new("kill").args(["-TERM", &pid]).status().unwrap();
        assert!(asked.success());
        let mut written = String::new();
        self.log.read_to_string(&mut written).unwrap();
        assert!(self.child.wait().unwrap().success());
        written
    }

    async fn join(&self, token: &str) -> (Client, (i16, i16)) {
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
    let mut server = Process::start(&db, "info");
    let headers = "Content-Type: application/json\r\n";
    let body = json!({ "nickname": "나그네", "weapon": 1 }).to_string();
    let created = http(server.addr, "POST", "/api/guest", headers, &body).await;
    let token = created.json()["token"].as_str().unwrap().to_owned();

    let (mut client, start) = server.join(&token).await;
    let started = Instant::now();
    let mut history = vec![(Instant::now(), start)];
    let mut seq = 0;
    while started.elapsed() < Duration::from_secs(33) {
        seq += 1;
        let dir = [dir::RIGHT, dir::DOWN, dir::LEFT, dir::UP][usize::from(seq / 5) % 4];
        history.push((Instant::now(), client.walk(seq, dir).await));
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

    let mut server = Process::start(&db, "info");
    let (mut client, me) = server.join(&token).await;
    assert_eq!(me, place);
    let place = client.walk(1, dir::RIGHT).await;
    let pid = server.child.id().to_string();
    let terminated = Command::new("kill").args(["-TERM", &pid]).status().unwrap();
    assert!(terminated.success());
    assert_eq!(client.kicked().await, Some(kick::SHUTDOWN));
    assert!(server.child.wait().unwrap().success());
    assert_eq!(saved_place(&mut conn, "나그네").await, Some(place));
}

/// 요청이 성공하든 실패하든 비밀번호와 토큰은 로그에 나오지 않는다. 가장 자세한 로그에서도 그렇다.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn passwords_and_tokens_are_never_written_to_the_log() {
    let db = Database::new().await;
    let server = Process::start(&db, "trace");
    let new = json!({ "nickname": "나그네", "weapon": 1, "id": "traveler", "password": PASSWORD });
    let headers = "Content-Type: application/json\r\n";
    let made = http(
        server.addr,
        "POST",
        "/api/register",
        headers,
        &new.to_string(),
    )
    .await;
    let mut secrets = vec![PASSWORD.to_owned(), ADMIN_TOKEN.to_owned(), made.token()];

    let (client, _) = server.join(&secrets[2]).await;
    let info = http(server.addr, "GET", "/api/info", "", "").await.json()["wt"].clone();
    let (url, hash) = (info["url"].as_str().unwrap(), &info["cert_hash"]);
    let connection = connect_web_transport(url, hash.as_str().unwrap(), None).await;
    let mut other = Client::over_web_transport(connection.unwrap()).await;
    other.hello(&secrets[2]).await;
    other.welcome().await;
    let change = json!({ "old": PASSWORD, "new": "new password" });
    let changed = server.post("/api/password", &secrets[2], change).await;
    secrets.extend(["new password".to_owned(), changed.token()]);
    let wrong = json!({ "id": "traveler", "password": "wrong password" });
    assert_eq!(server.post("/api/login", "", wrong).await.status, 401);
    secrets.push("wrong password".to_owned());
    let reset = "/admin/characters/%EB%82%98%EA%B7%B8%EB%84%A4/password";
    let reset = server.post(reset, ADMIN_TOKEN, json!({})).await.json();
    let password = reset["password"].as_str().unwrap().to_owned();
    let login = json!({ "id": "traveler", "password": password });
    secrets.extend([password, server.post("/api/login", "", login).await.token()]);

    // 저장소가 고장 나서 오류를 적을 때도 마찬가지다.
    let mut conn = db.connect().await;
    let broken = "ALTER TABLE accounts RENAME TO gone";
    sqlx::Executor::execute(&mut conn, broken).await.unwrap();
    let again = json!({ "nickname": "새사람", "weapon": 1, "id": "newbie", "password": PASSWORD });
    let failed = http(
        server.addr,
        "POST",
        "/api/register",
        headers,
        &again.to_string(),
    )
    .await;
    assert_eq!(failed.error(), (500, "internal".into()));

    drop((client, other));
    let log = server.stop().await;
    assert!(log.contains("API 처리 실패"), "{log}");
    for secret in secrets {
        let leaked = log.lines().find(|line| line.contains(&secret));
        assert_eq!(leaked, None, "{secret}");
    }
}
