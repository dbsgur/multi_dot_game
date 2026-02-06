//! 남의 것을 건드리거나 서버를 멈추려는 시도.

use std::time::{Duration, Instant};

use protocol::ClientMsg;
use protocol::ServerMsg;
use serde_json::json;
use server::Server;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::both::Place;
use crate::client::{
    Client, PASSWORD, Response, Via, admin, config, get, guest, http, login, member, post,
    post_guest,
};

on_both_stores!(
    a_token_works_only_for_its_owner,
    an_id_wanted_by_many_at_once_goes_to_one,
    a_name_wanted_by_many_at_once_goes_to_one,
);

async fn a_token_works_only_for_its_owner(place: Place) {
    let server = place.open().await;
    let victim = member(&server, "피해자", "victim").await;
    let mine =
        json!({ "nickname": "공격자", "weapon": 1, "id": "attacker", "password": "my password" });
    let mine = post(&server, "/api/register", "", mine).await.token();
    let guest = guest(&server, "손님").await;

    let steal = json!({ "password": PASSWORD, "old": PASSWORD, "new": "stolen one" });
    for path in ["/api/withdraw", "/api/password"] {
        // 비밀번호를 알아도 그 사람의 토큰이 없으면 안 되고, 토큰만 있어도 안 된다.
        let refused = post(&server, path, &mine, steal.clone()).await;
        assert_eq!(refused.error(), (401, "wrong_login".into()));
        for token in ["", " ", "x", &guest, &victim[..42]] {
            let refused = post(&server, path, token, steal.clone()).await;
            assert_eq!(refused.error(), (401, "unauthorized".into()), "{token:?}");
        }
        let guess = json!({ "password": "guess it", "old": "guess it", "new": "stolen one" });
        let refused = post(&server, path, &victim, guess).await;
        assert_eq!(refused.error(), (401, "wrong_login".into()));
    }
    login(&server, "victim", PASSWORD).await.token();

    let body = json!({ "password": "my password" });
    assert_eq!(
        post(&server, "/api/withdraw", &mine, body).await.status,
        204
    );
    login(&server, "victim", PASSWORD).await.token();
    assert_eq!(login(&server, "attacker", "my password").await.status, 401);
    server.shutdown().await.unwrap();
}

async fn an_id_wanted_by_many_at_once_goes_to_one(place: Place) {
    let server = place.open().await;
    let register = async |i: usize| {
        let id = ["wanted", "WANTED", "Wanted", "wanteD"][i];
        let body =
            json!({ "nickname": format!("사람{i}"), "weapon": 1, "id": id, "password": PASSWORD });
        post(&server, "/api/register", "", body).await
    };
    let (a, b, c, d) = tokio::join!(register(0), register(1), register(2), register(3));
    let answers = [a, b, c, d];
    let made: Vec<_> = answers.iter().filter(|r| r.status == 200).collect();
    assert_eq!(made.len(), 1);
    let owner = login(&server, "wanted", PASSWORD).await.json()["name"].clone();
    assert_eq!(made[0].json()["name"], owner);
    for (i, answer) in answers.iter().enumerate() {
        if answer.status != 200 {
            assert_eq!(answer.error(), (409, "id_taken".into()));
            guest(&server, &format!("사람{i}")).await;
        }
    }
    server.shutdown().await.unwrap();
}

async fn a_name_wanted_by_many_at_once_goes_to_one(place: Place) {
    let server = place.open().await;
    let make = async |name: &str| {
        let made = post_guest(&server, json!({ "nickname": name, "weapon": 1 })).await;
        made.status
    };
    let answers = tokio::join!(make("Hero"), make("hero"), make("HERO"), make("hERO"));
    let mut answers = [answers.0, answers.1, answers.2, answers.3];
    answers.sort_unstable();
    assert_eq!(answers, [200, 409, 409, 409]);
    server.shutdown().await.unwrap();
}

/// 비밀번호 확인을 한꺼번에 시켜도 게임은 느려지지 않고, 그 주소만 잠시 거절당한다.
#[tokio::test(flavor = "multi_thread")]
async fn filling_the_password_queue_does_not_slow_the_game() {
    let mut config = config();
    config.login_failures_per_ip = 1_000_000;
    let server = Server::start(config).await.unwrap();
    let token = guest(&server, "나그네").await;
    let (mut client, _) = Client::join(&server, Via::WebSocket, &token).await;

    let mut answers = Vec::new();
    let started = Instant::now();
    let attack = async {
        while started.elapsed() < Duration::from_secs(3) {
            let many = (0..12).map(|i| login(&server, ["nobody", "someone"][i % 2], "비밀번호1"));
            answers.extend(futures_util::future::join_all(many).await);
        }
    };
    let play = async {
        let mut slowest = Duration::ZERO;
        let mut t = 0;
        while started.elapsed() < Duration::from_secs(3) {
            t += 1;
            let sent = Instant::now();
            client.send(&ClientMsg::Ping { t }).await;
            let pong = |msg: &ServerMsg| matches!(msg, ServerMsg::Pong { t: got } if *got == t);
            client.expect("Pong", |msg| pong(msg).then_some(())).await;
            slowest = slowest.max(sent.elapsed());
            client.walk(t as u16, (t % 2) as u8).await;
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        slowest
    };
    let (slowest, ()) = tokio::join!(play, attack);
    assert!(slowest < Duration::from_millis(150), "{slowest:?}");
    let count = |code: &str| {
        answers
            .iter()
            .filter(|a: &&Response| a.error().1 == code)
            .count()
    };
    let (busy, wrong) = (count("busy"), count("wrong_login"));
    assert!(busy > 0 && wrong > 0, "busy {busy}, wrong_login {wrong}");
    let metrics = get(&server, "/metrics").await.body;
    assert!(metrics.contains("game_ticks_dropped_total 0"), "{metrics}");
    let overruns = metrics
        .lines()
        .find(|line| line.starts_with("game_tick_overruns_total"));
    assert_eq!(overruns, Some("game_tick_overruns_total 0"));
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn odd_bodies_are_refused() {
    let server = Server::start(config()).await.unwrap();
    let token = member(&server, "나그네", "traveler").await;
    let addr = server.http_addr();
    let long = "a".repeat(2_000);
    let deep = "[".repeat(900);
    for path in ["guest", "register", "login", "password", "withdraw"] {
        let path = format!("/api/{path}");
        for body in [
            json!({ "id": long, "password": long, "old": long, "new": long }).to_string(),
            json!({ "id": ["a"], "password": { "a": 1 } }).to_string(),
            deep.clone(),
            String::new(),
            "null".to_owned(),
        ] {
            let headers =
                format!("Content-Type: application/json\r\nAuthorization: Bearer {token}\r\n");
            let refused = http(addr, "POST", &path, &headers, &body).await;
            assert_eq!(refused.error(), (400, "bad_request".into()), "{path}");
        }
        // 다른 사이트의 양식이 보내는 형식은 받지 않는다.
        let headers = "Content-Type: text/plain\r\n";
        let body = json!({ "nickname": "나그네", "weapon": 1 }).to_string();
        let refused = http(addr, "POST", &path, headers, &body).await;
        assert_eq!(refused.error(), (400, "bad_request".into()), "{path}");
    }
    // 한도를 넘으면 다 보낼 때까지 기다리지 않는다.
    let mut huge = TcpStream::connect(addr).await.unwrap();
    let request = "POST /api/login HTTP/1.1\r\nHost: localhost\r\n\
                   Content-Type: application/json\r\nContent-Length: 99999999999\r\n\r\n";
    huge.write_all(request.as_bytes()).await.unwrap();
    huge.write_all(long.as_bytes()).await.unwrap();
    let mut answer = [0; 12];
    let answered = timeout(Duration::from_secs(1), huge.read_exact(&mut answer)).await;
    answered.expect("큰 본문을 기다림").unwrap();
    assert_eq!(&answer, b"HTTP/1.1 400");

    for id in ["trav\0eler", "\0", "' OR 1=1 --", "%", ""] {
        let refused = login(&server, id, PASSWORD).await;
        assert_eq!(refused.error(), (401, "wrong_login".into()), "{id:?}");
    }
    login(&server, "traveler", PASSWORD).await.token();
    server.shutdown().await.unwrap();
}

/// (메서드, 주소). 운영자만 쓸 수 있어야 하는 것 전부.
const OPERATOR_ONLY: [(&str, &str); 12] = [
    ("GET", "/metrics"),
    ("GET", "/admin/reports"),
    ("POST", "/admin/reports/1/close"),
    ("GET", "/admin/characters/Hero"),
    ("POST", "/admin/characters/Hero/kick"),
    ("POST", "/admin/characters/Hero/ban"),
    ("POST", "/admin/characters/Hero/mute"),
    ("POST", "/admin/characters/Hero/admin"),
    ("POST", "/admin/characters/Hero/password"),
    ("POST", "/admin/notice"),
    ("POST", "/admin/signups"),
    ("GET", "/admin/log"),
];

async fn assert_operators_only(server: &Server, headers: &str) {
    let headers = format!("Content-Type: application/json\r\n{headers}");
    let body = json!({ "on": true, "open": false, "text": "x", "minutes": 9, "reason": "" });
    for (method, path) in OPERATOR_ONLY {
        let addr = server.http_addr();
        let refused = http(addr, method, path, &headers, &body.to_string()).await;
        assert_eq!(refused.status, 401, "{method} {path} {headers}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn admin_api_opens_only_with_the_admin_token() {
    let mut config = config();
    config.admin_token = Some("진짜 토큰".into());
    let server = Server::start(config).await.unwrap();
    let player = member(&server, "Hero", "hero").await;
    for wrong in [
        "",
        "Bearer ",
        "Bearer 틀림",
        "Bearer 진짜",
        "진짜 토큰",
        "Basic 진짜 토큰",
    ] {
        assert_operators_only(&server, &format!("Authorization: {wrong}\r\n")).await;
    }
    assert_operators_only(&server, "").await;
    assert_operators_only(&server, &format!("Authorization: Bearer {player}\r\n")).await;
    let log = "Authorization: Bearer 진짜 토큰\r\n";
    let log = http(server.http_addr(), "GET", "/admin/log", log, "").await;
    assert_eq!(log.json(), json!([]), "거절당한 것은 아무 일도 하지 않았다");
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn without_an_admin_token_only_this_computer_is_let_in() {
    let server = Server::start(config()).await.unwrap();
    guest(&server, "Hero").await;
    assert_eq!(
        admin(&server, "/admin/characters/hero", None).await.status,
        200
    );
    let missing = admin(&server, "/admin/none", None).await;
    assert_eq!(missing.error(), (404, "not_found".into()));
    // 이 컴퓨터의 브라우저에 열린 다른 페이지가 보낸 것.
    assert_operators_only(&server, "Origin: https://evil.example\r\n").await;
    assert_operators_only(&server, "Origin: null\r\n").await;
    server.shutdown().await.unwrap();

    // 남에게 연 서버. 앞에 둔 프록시 때문에 모두가 이 컴퓨터에서 온 것으로 보인다.
    let mut open = config();
    open.allowed_origins = vec!["https://play.example".into()];
    let server = Server::start(open).await.unwrap();
    assert_operators_only(&server, "").await;
    server.shutdown().await.unwrap();
}
