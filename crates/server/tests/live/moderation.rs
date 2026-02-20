//! 운영자의 `/` 명령과 `/admin` API.

use std::time::Duration;

use protocol::{ServerMsg, channel, dir, kick, reject};
use serde_json::{Value, json};
use server::Server;

use crate::both::Place;
use crate::client::{BOTH, Client, PASSWORD, Via, admin, guest, login, member, post};

on_both_stores!(
    rights_are_given_and_taken_in_play,
    a_ban_holds_until_it_is_lifted,
    a_mute_holds_through_a_reconnection,
    a_kick_says_why_and_lets_the_player_return,
    an_operator_cannot_be_punished_by_themselves,
    a_reset_password_replaces_the_old_one,
    everything_an_operator_does_is_logged,
);

pub async fn order(server: &Server, path: &str, body: Value) {
    let done = admin(server, path, Some(body)).await;
    assert_eq!(done.status, 204, "{path} {}", done.body);
}

/// 운영자가 접속해 있다.
pub async fn operator(server: &Server) -> Client {
    let token = member(server, "지킴이", "operator").await;
    order(
        server,
        "/admin/characters/지킴이/admin",
        json!({ "on": true }),
    )
    .await;
    Client::join(server, Via::WebSocket, &token).await.0
}

/// `Kick`의 이유와 글.
async fn refused(server: &Server, token: &str) -> (u8, String) {
    let mut client = Client::connect(server, Via::WebTransport).await;
    client.hello(token).await;
    client.farewell().await.expect("이유 없이 끊김")
}

async fn assert_muted(client: &mut Client) {
    client.say("들리나요").await;
    let muted = |msg: &ServerMsg| match msg {
        ServerMsg::Reject { code } => (*code == reject::MUTED).then_some(()),
        _ => None,
    };
    client.expect("Reject", muted).await;
}

async fn rights_are_given_and_taken_in_play(place: Place) {
    let server = place.open().await;
    let token = guest(&server, "나그네").await;
    let (mut me, _) = Client::join(&server, Via::WebSocket, &token).await;
    let other = guest(&server, "이웃").await;
    let (mut other, _) = Client::join(&server, Via::WebTransport, &other).await;

    // 운영자가 아니면 어떤 명령이 있는지도 알 수 없다.
    for line in ["/도움", "/정지 이웃 10", "/없는것", "  /공지 안녕"] {
        me.say(line).await;
        let (channel, text) = me.hear("모르는 명령").await;
        assert_eq!((channel, &*text), (channel::SYSTEM, "모르는 명령입니다"));
    }
    let rights = "/admin/characters/나그네/admin";
    order(&server, rights, json!({ "on": true })).await;
    me.hear("운영자가 되었습니다").await;
    me.say("/도움").await;
    me.hear("/처리").await;

    // 접속 중에 받은 권한은 저장되고 다시 들어와도 남는다.
    me.walk(1, dir::DOWN).await;
    drop(me);
    let (mut me, _) = Client::join(&server, Via::WebTransport, &token).await;
    me.say("/공지 곧 점검합니다").await;
    for client in [&mut me, &mut other] {
        let heard = client.hear("곧 점검합니다").await;
        assert_eq!(heard.0, channel::NOTICE);
    }
    order(&server, rights, json!({ "on": false })).await;
    me.hear("권한이 없어졌습니다").await;
    me.say("/도움").await;
    me.hear("모르는 명령입니다").await;
    me.say("이것만 들립니다").await;

    // `/`로 시작한 말은 남에게 보이지 않았다.
    let mut heard = Vec::new();
    while heard.last().is_none_or(|text| text != "이것만 들립니다") {
        heard.push(other.hear("").await.1);
    }
    assert_eq!(heard.len(), 1, "{heard:?}");
    server.shutdown().await.unwrap();
}

async fn a_ban_holds_until_it_is_lifted(place: Place) {
    let server = place.open().await;
    let mut operator = operator(&server).await;
    let token = member(&server, "Villain", "villain").await;
    let (mut client, _) = Client::join(&server, Via::WebSocket, &token).await;
    let left = client.walk(1, dir::DOWN).await;

    operator.say("/정지 villain 90 욕설과   도배").await;
    operator.hear("Villain 님의 접속을 1시간 30분 동안").await;
    let (reason, text) = client.farewell().await.unwrap();
    assert_eq!(reason, kick::BANNED);
    for part in ["1시간 30분", "욕설과 도배"] {
        assert!(text.contains(part), "{text}");
    }
    // 저장이 끝난 뒤에도 마찬가지다.
    for _ in 0..2 {
        assert_eq!(refused(&server, &token).await, (kick::BANNED, text.clone()));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    let banned = login(&server, "villain", PASSWORD).await;
    assert_eq!(banned.error(), (403, "banned".into()));
    assert_eq!(banned.json()["message"], text);
    let wrong = login(&server, "villain", "틀린 비밀번호").await;
    assert_eq!(wrong.error().1, "wrong_login", "본인에게만 알린다");

    // 접속해 있지 않은 사람에게도 걸리고 풀린다.
    let ban = "/admin/characters/VILLAIN/ban";
    order(&server, ban, json!({ "minutes": 2, "reason": "" })).await;
    let (_, text) = refused(&server, &token).await;
    assert!(text.contains("2분") && !text.contains("이유"), "{text}");
    operator.say("/정지 Villain 0").await;
    operator.hear("다시 접속할 수 있습니다").await;
    let (_client, me) = Client::join(&server, Via::WebSocket, &token).await;
    assert_eq!((me.1, me.2), left);
    server.shutdown().await.unwrap();
}

async fn a_mute_holds_through_a_reconnection(place: Place) {
    let server = place.open().await;
    let mut operator = operator(&server).await;
    let token = guest(&server, "수다쟁이").await;
    // 접속하지 않은 사람에게 건다.
    operator.say("/채금 수다쟁이 10분 도배").await;
    operator.hear("채팅을 10분 동안").await;
    for via in BOTH {
        let (mut client, _) = Client::join(&server, via, &token).await;
        let (channel, text) = client.hear("채팅을 막았습니다").await;
        assert_eq!(channel, channel::SYSTEM);
        assert!(text.contains("10분") && text.contains("도배"), "{text}");
        assert_muted(&mut client).await;
        client.walk(1, dir::DOWN).await;
    }

    let (mut client, _) = Client::join(&server, Via::WebSocket, &token).await;
    operator.say("/채금 수다쟁이 0").await;
    client.hear("이제 말할 수 있습니다").await;
    client.say("고맙습니다").await;
    assert_eq!(client.hear("고맙습니다").await.0, channel::SAY);
    let mute = "/admin/characters/수다쟁이/mute";
    order(&server, mute, json!({ "minutes": 1 })).await;
    client.hear("채팅을 막았습니다").await;
    assert_muted(&mut client).await;
    server.shutdown().await.unwrap();
}

async fn a_kick_says_why_and_lets_the_player_return(place: Place) {
    let server = place.open().await;
    let mut operator = operator(&server).await;
    let token = guest(&server, "Hero").await;
    operator.say("/추방 hero").await;
    operator.hear("접속해 있지 않습니다").await;

    let (mut client, _) = Client::join(&server, Via::WebTransport, &token).await;
    operator.say("/추방 hero 자리 비움").await;
    operator.hear("Hero 님의 접속을 끊었습니다").await;
    let (reason, text) = client.farewell().await.unwrap();
    assert_eq!(reason, kick::ADMIN);
    assert!(text.contains("자리 비움"), "{text}");

    let (mut client, _) = Client::join(&server, Via::WebSocket, &token).await;
    order(&server, "/admin/characters/hero/kick", json!({})).await;
    assert_eq!(client.kicked().await, Some(kick::ADMIN));
    let path = "/admin/characters/hero/kick";
    let offline = admin(&server, path, Some(json!({}))).await;
    assert_eq!(offline.error(), (404, "not_found".into()));
    operator.say("/추방").await;
    operator.hear("이렇게 적어 주세요: /추방 이름").await;
    server.shutdown().await.unwrap();
}

async fn an_operator_cannot_be_punished_by_themselves(place: Place) {
    let server = place.open().await;
    let token = member(&server, "Keeper", "keeper").await;
    let rights = "/admin/characters/Keeper/admin";
    order(&server, rights, json!({ "on": true })).await;
    let (mut keeper, _) = Client::join(&server, Via::WebSocket, &token).await;
    for line in ["/추방 keeper", "/정지 KEEPER 5", "/채금 Keeper 5 실수"] {
        keeper.say(line).await;
        let (channel, text) = keeper.hear("").await;
        assert_eq!(
            (channel, &*text),
            (channel::SYSTEM, "자신에게는 쓸 수 없습니다.")
        );
    }
    keeper.say("아직 있습니다").await;
    assert_eq!(keeper.hear("아직 있습니다").await.0, channel::SAY);
    let log = admin(&server, "/admin/log", None).await.json();
    assert_eq!(log.as_array().unwrap().len(), 1, "하지 않은 일이다: {log}");
    server.shutdown().await.unwrap();
}

async fn a_reset_password_replaces_the_old_one(place: Place) {
    let server = place.open().await;
    let token = member(&server, "나그네", "traveler").await;
    guest(&server, "손님").await;
    let (mut client, _) = Client::join(&server, Via::WebSocket, &token).await;
    let reset = async |name: &str| {
        let path = format!("/admin/characters/{name}/password");
        admin(&server, &path, Some(json!({}))).await
    };
    let password = reset("나그네").await.json()["password"].clone();
    let (reason, text) = client.farewell().await.unwrap();
    assert_eq!(reason, kick::BAD_TOKEN);
    assert!(text.contains("비밀번호가 바뀌었습니다"), "{text}");
    assert_eq!(refused(&server, &token).await.0, kick::BAD_TOKEN);
    let old = login(&server, "traveler", PASSWORD).await;
    assert_eq!(old.error().1, "wrong_login");
    let new = login(&server, "traveler", password.as_str().unwrap()).await;
    Client::join(&server, Via::WebSocket, &new.token()).await;

    assert_eq!(reset("손님").await.error(), (409, "not_registered".into()));
    assert_eq!(reset("없음").await.error(), (404, "not_found".into()));
    server.shutdown().await.unwrap();
}

async fn everything_an_operator_does_is_logged(place: Place) {
    let server = place.open().await;
    let mut operator = operator(&server).await;
    let token = member(&server, "나그네", "traveler").await;
    Client::join(&server, Via::WebSocket, &token).await;
    operator.say("/정지 나그네 5 욕설").await;
    operator.hear("막았습니다").await;
    operator.say("/공지 안내").await;
    operator.hear("안내").await;
    // 하지 못한 일은 남지 않는다.
    operator.say("/채금 없는이 5").await;
    operator.hear("없는 이름").await;
    order(&server, "/admin/signups", json!({ "open": false })).await;
    let reset = "/admin/characters/나그네/password";
    let password = admin(&server, reset, Some(json!({}))).await.json();

    let found = admin(&server, "/admin/characters/나그네", None)
        .await
        .json();
    assert_eq!(found["account"], "traveler");
    assert_eq!(
        (&found["online"], &found["guest"]),
        (&json!(false), &json!(false))
    );
    assert_eq!(found["ban"], json!({ "minutes_left": 5, "reason": "욕설" }));
    assert_eq!(found["mute"], Value::Null);

    let response = admin(&server, "/admin/log", None).await;
    let password = password["password"].as_str().unwrap();
    assert!(!response.body.contains(password));
    let log: Vec<Value> = response.json().as_array().unwrap().clone();
    let line = |l: &Value| {
        json!([
            l["actor"],
            l["action"],
            l["target"],
            l["minutes"],
            l["reason"]
        ])
    };
    let lines: Vec<Value> = log.iter().map(line).collect();
    let expected = [
        json!(["/admin", "reset_password", "나그네", null, ""]),
        json!(["/admin", "close_signups", null, null, ""]),
        json!(["지킴이", "notice", null, null, "안내"]),
        json!(["지킴이", "ban", "나그네", 5, "욕설"]),
        json!(["/admin", "admin_on", "지킴이", null, ""]),
    ];
    assert_eq!(lines, expected);
    // 명령은 채팅 기록에 남지 않으므로 신고에도 섞이지 않는다.
    let at = log[0]["at"].as_str().unwrap();
    assert!(at.len() == 20 && at.ends_with('Z'), "{at}");
    let missing = post(&server, "/admin/notice", "", json!({ "text": " " })).await;
    assert_eq!(missing.error(), (400, "bad_request".into()));
    server.shutdown().await.unwrap();
}
