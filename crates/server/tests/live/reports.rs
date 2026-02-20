//! 채팅 신고가 저장되고 운영자에게 닿는 길.

use std::time::{Duration, Instant};

use protocol::{ClientMsg, ServerMsg, channel, dir, report as reason};
use serde_json::json;
use server::Server;
use sqlx::{Connection, Executor};

use crate::both::Place;
use crate::client::{Client, PASSWORD, Via, admin, config_on, guest, member, post};
use crate::database::Database;
use crate::moderation::{operator, order};

on_both_stores!(
    reports_reach_the_operators_with_what_was_said,
    a_reused_name_is_not_blamed_for_what_the_last_owner_said,
    a_new_report_is_told_to_operators_only,
    waiting_reports_are_told_to_an_operator_who_arrives,
);

async fn send_report(me: &mut Client, name: &str) {
    me.send(&ClientMsg::Report {
        name: name.to_owned(),
        reason: reason::ABUSE,
        text: "욕을\n했어요".to_owned(),
    })
    .await;
}

/// 신고하고 `answer`가 든 답을 기다린다.
async fn report(me: &mut Client, name: &str, answer: &str) {
    send_report(me, name).await;
    assert_eq!(me.hear(answer).await.0, channel::SYSTEM);
}

/// 신고 줄에 맡긴 것이 모두 끝날 때까지 들은 말.
async fn heard_until_reports_settle(client: &mut Client) -> Vec<String> {
    send_report(client, "없는이름").await;
    let mut heard = Vec::new();
    loop {
        let (_, text) = client.hear("").await;
        if text.contains("없는 이름") {
            return heard;
        }
        heard.push(text);
    }
}

async fn reports_reach_the_operators_with_what_was_said(place: Place) {
    let server = place.open().await;
    let mut operator = operator(&server).await;
    let (bad, me) = (
        guest(&server, "Villain").await,
        guest(&server, "나그네").await,
    );
    let (mut bad, _) = Client::join(&server, Via::WebSocket, &bad).await;
    let (mut me, _) = Client::join(&server, Via::WebTransport, &me).await;
    for line in ["첫마디", "둘째마디"] {
        bad.say(line).await;
        me.hear(line).await;
    }
    // 신고하기 전에 나가도 한 말은 남는다.
    drop(bad);

    report(&mut me, "villain", "신고했습니다").await;
    report(&mut me, "Villain", "하루에 한 번").await;
    report(&mut me, "없는이름", "없는 이름").await;
    report(&mut me, "없는 이름\0", "없는 이름").await;
    report(&mut me, "나그네", "자신은").await;

    let filed = admin(&server, "/admin/reports", None).await.json();
    assert_eq!(filed["total"], 1);
    let first = &filed["reports"][0];
    assert_eq!(first["reporter"], "나그네");
    assert_eq!(first["target"], "Villain");
    assert_eq!(first["reason"], "abuse");
    assert_eq!(first["text"], "욕을 했어요");
    assert_eq!(first["lines"], json!(["첫마디", "둘째마디"]));

    let id = &first["id"];
    operator.say("/신고").await;
    let (_, line) = operator.hear("Villain").await;
    assert!(
        line.contains(&format!("[{id}번]")) && line.contains("욕을 했어요"),
        "{line}"
    );
    operator.hear("둘째마디").await;
    operator.hear("처리할 신고 1건").await;
    operator.say(&format!("/처리 {id}")).await;
    operator.hear("처리했습니다").await;
    operator.say("/신고").await;
    operator.hear("처리할 신고가 없습니다").await;
    let close = format!("/admin/reports/{id}/close");
    let again = admin(&server, &close, Some(json!({}))).await;
    assert_eq!(again.error(), (404, "not_found".into()));

    // 1시간에 5번까지.
    for i in 0..5 {
        guest(&server, &format!("악당{i}")).await;
        let answer = ["신고했습니다", "5번까지"][usize::from(i == 4)];
        report(&mut me, &format!("악당{i}"), answer).await;
    }
    server.shutdown().await.unwrap();
}

async fn a_reused_name_is_not_blamed_for_what_the_last_owner_said(place: Place) {
    let server = place.open().await;
    let withdraw = async |token: &str| {
        let body = json!({ "password": PASSWORD });
        let withdrawn = post(&server, "/api/withdraw", token, body).await;
        assert_eq!(withdrawn.status, 204);
    };
    for (reporter, leaves_first) in [("나그네", false), ("이웃", true)] {
        let first = member(&server, "Villain", "villain").await;
        let (mut client, _) = Client::join(&server, Via::WebTransport, &first).await;
        client.say("앞사람의 말").await;
        client.hear("앞사람의 말").await;
        if leaves_first {
            drop(client);
            let found = async || admin(&server, "/admin/characters/Villain", None).await;
            while found().await.json()["online"] == true {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
        withdraw(&first).await;

        let second = member(&server, "villain", "newcomer").await;
        let (mut client, _) = Client::join(&server, Via::WebSocket, &second).await;
        client.say("새 사람의 말").await;
        client.hear("새 사람의 말").await;
        let token = guest(&server, reporter).await;
        let (mut me, _) = Client::join(&server, Via::WebSocket, &token).await;
        report(&mut me, "villain", "신고했습니다").await;
        let filed = admin(&server, "/admin/reports", None).await.json();
        let last = filed["reports"].as_array().unwrap().last().unwrap();
        assert_eq!(last["reporter"], reporter);
        assert_eq!(last["lines"], json!(["새 사람의 말"]));
        withdraw(&second).await;
    }
    server.shutdown().await.unwrap();
}

async fn a_new_report_is_told_to_operators_only(place: Place) {
    let server = place.open().await;
    let mut operator = operator(&server).await;
    guest(&server, "Villain").await;
    guest(&server, "악당").await;
    let (me, other) = (guest(&server, "나그네").await, guest(&server, "이웃").await);
    let (mut me, _) = Client::join(&server, Via::WebTransport, &me).await;
    let (mut other, _) = Client::join(&server, Via::WebSocket, &other).await;

    for (target, waiting) in [("Villain", 1), ("악당", 2)] {
        report(&mut me, target, "신고했습니다").await;
        // 저장하지 않은 신고는 알리지 않는다.
        report(&mut me, target, "하루에 한 번").await;
        let (channel, text) = operator.hear("").await;
        let told = format!("새 신고가 들어왔습니다. 처리할 신고 {waiting}건 (/신고)");
        assert_eq!((channel, text), (channel::SYSTEM, told));
    }
    for client in [&mut operator, &mut me, &mut other] {
        let heard = heard_until_reports_settle(client).await;
        assert!(heard.is_empty(), "{heard:?}");
    }
    server.shutdown().await.unwrap();
}

async fn waiting_reports_are_told_to_an_operator_who_arrives(place: Place) {
    let server = place.open().await;
    guest(&server, "Villain").await;
    let token = guest(&server, "나그네").await;
    let (mut me, _) = Client::join(&server, Via::WebSocket, &token).await;
    report(&mut me, "Villain", "신고했습니다").await;
    let waiting = "처리할 신고 1건 (/신고)";

    let mut operator = operator(&server).await;
    assert_eq!(heard_until_reports_settle(&mut operator).await, [waiting]);
    // 접속해 있다가 운영자가 되어도 같다.
    let rights = "/admin/characters/나그네/admin";
    order(&server, rights, json!({ "on": true })).await;
    let heard = heard_until_reports_settle(&mut me).await;
    assert!(heard[0].contains("운영자가 되었습니다"), "{heard:?}");
    assert_eq!(heard[1..], [waiting]);

    // 밀린 것이 없거나 운영자가 아니면 아무 말도 하지 않는다.
    order(&server, rights, json!({ "on": false })).await;
    me.hear("권한이 없어졌습니다").await;
    let (mut me, _) = Client::join(&server, Via::WebTransport, &token).await;
    assert!(heard_until_reports_settle(&mut me).await.is_empty());
    let filed = admin(&server, "/admin/reports", None).await.json();
    let close = format!("/admin/reports/{}/close", filed["reports"][0]["id"]);
    order(&server, &close, json!({})).await;
    order(&server, rights, json!({ "on": true })).await;
    me.hear("운영자가 되었습니다").await;
    assert!(heard_until_reports_settle(&mut me).await.is_empty());
    server.shutdown().await.unwrap();
}

/// 신고를 읽고 쓰는 일이 막혀 있어도 게임은 이어지고, 알림은 저장된 순서대로 온다.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn a_slow_database_delays_the_news_but_not_the_game() {
    let db = Database::new().await;
    let server = Server::start(config_on(&db.options())).await.unwrap();
    for name in ["Villain", "악당"] {
        guest(&server, name).await;
    }
    let token = guest(&server, "나그네").await;
    let (mut me, _) = Client::join(&server, Via::WebSocket, &token).await;
    report(&mut me, "Villain", "신고했습니다").await;

    let mut other = db.connect().await;
    let mut held = other.begin().await.unwrap();
    held.execute("LOCK TABLE reports").await.unwrap();
    let mut operator = operator(&server).await;
    send_report(&mut me, "악당").await;
    for seq in 1..=2 {
        let asked = Instant::now();
        operator.walk(seq, dir::DOWN).await;
        let took = asked.elapsed();
        assert!(took < Duration::from_millis(600), "{took:?}");
    }
    let early = operator.collect(Duration::from_millis(100)).await;
    let is_news = |msg: &ServerMsg| matches!(msg, ServerMsg::Chat { .. });
    assert!(!early.iter().any(is_news), "{early:?}");

    held.commit().await.unwrap();
    for told in [
        "처리할 신고 1건 (/신고)",
        "새 신고가 들어왔습니다. 처리할 신고 2건 (/신고)",
    ] {
        assert_eq!(operator.hear("").await.1, told);
    }
    me.hear("신고했습니다").await;
    server.shutdown().await.unwrap();
}
