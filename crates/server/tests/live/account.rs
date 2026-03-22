//! 가입, 로그인, 비밀번호 변경, 탈퇴. 게임에 접속해 있을 때도 어긋나지 않아야 한다.

use std::time::Duration;

use protocol::{ClientMsg, ServerMsg, dir, kick};
use serde_json::json;
use server::Server;

use crate::both::Place;
use crate::client::{
    BOTH, Client, PASSWORD, Response, Via, guest, login, member, post, post_guest,
};

on_both_stores!(
    registering_in_play_keeps_the_connection_and_the_character,
    a_login_somewhere_else_ends_the_first_connection,
    a_new_password_ends_connections_made_with_other_tokens,
    withdrawing_in_play_ends_everything,
    names_ids_and_passwords_are_checked_before_registering,
    nobody_can_start_with_a_name_that_looks_like_an_operator,
    closed_signups_still_let_guests_register,
    wrong_passwords_are_limited,
    others_cannot_lock_the_owner_out_of_the_account,
    the_owner_too_can_be_wrong_only_so_often,
    a_stolen_token_cannot_lock_the_owner_out,
);

async fn register(server: &Server, token: &str, id: &str) -> Response {
    let body = json!({ "id": id, "password": PASSWORD });
    post(server, "/api/register", token, body).await
}

/// 이 토큰으로는 더 들어올 수 없다.
async fn assert_dead(server: &Server, token: &str) {
    let mut client = Client::connect(server, Via::WebSocket).await;
    client.hello(token).await;
    assert_eq!(client.kicked().await, Some(kick::BAD_TOKEN));
}

/// 끊기지 않고 게임을 하고 있다.
async fn assert_playing(client: &mut Client, seq: u16) -> (i16, i16) {
    client.walk(seq, dir::DOWN).await
}

/// 차단한 사람이 `count`명이라고 알려 올 때의 목록.
async fn blocked(client: &mut Client, count: usize) -> Vec<String> {
    let list = |msg: &ServerMsg| match msg {
        ServerMsg::Blocked { names } => (names.len() == count).then(|| names.clone()),
        _ => None,
    };
    client.expect("Blocked", list).await
}

async fn registering_in_play_keeps_the_connection_and_the_character(place: Place) {
    let server = place.open().await;
    for (via, (name, id)) in BOTH
        .into_iter()
        .zip([("하나", "hero_1"), ("둘이", "hero_2")])
    {
        let old = guest(&server, name).await;
        let (mut client, _) = Client::join(&server, via, &old).await;
        assert_playing(&mut client, 1).await;

        let registered = register(&server, &old, &id.to_uppercase()).await;
        assert_eq!(registered.json()["name"], name);
        let new = registered.token();
        assert_ne!(old, new);
        let place = assert_playing(&mut client, 2).await;
        assert_dead(&server, &old).await;
        let again = register(&server, &new, "another").await;
        assert_eq!(again.error(), (409, "already_registered".into()));

        // 새 토큰으로 돌아오면 하던 곳에서 이어진다.
        drop(client);
        let (mut client, me) = Client::join(&server, via, &new).await;
        assert_eq!((me.1, me.2), place);
        let found = login(&server, id, PASSWORD).await;
        assert_eq!(found.json()["name"], name);
        assert_playing(&mut client, 1).await;
    }
    server.shutdown().await.unwrap();
}

async fn a_login_somewhere_else_ends_the_first_connection(place: Place) {
    let server = place.open().await;
    let first = member(&server, "나그네", "traveler").await;
    let (mut here, me) = Client::join(&server, Via::WebSocket, &first).await;
    let second = login(&server, "Traveler", PASSWORD).await.token();
    // 로그인만 한 것으로는 끊기지 않는다.
    assert_playing(&mut here, 1).await;
    let (mut there, now) = Client::join(&server, Via::WebTransport, &second).await;
    assert_eq!((now.1, now.2), (me.1, me.2 + 1));
    assert_eq!(here.kicked().await, Some(kick::REPLACED));

    // 로그아웃하면 그 토큰만 무효가 된다.
    assert_eq!(
        post(&server, "/api/logout", &second, json!({}))
            .await
            .status,
        204
    );
    let again = post(&server, "/api/logout", &second, json!({})).await;
    assert_eq!(again.error(), (401, "unauthorized".into()));
    assert_playing(&mut there, 1).await;
    assert_dead(&server, &second).await;

    // 토큰은 최근 5개까지만 살아 있다.
    let mut tokens = vec![first];
    for _ in 0..5 {
        tokens.push(login(&server, "traveler", PASSWORD).await.token());
    }
    assert_dead(&server, &tokens[0]).await;
    for token in &tokens[1..] {
        Client::join(&server, Via::WebSocket, token).await;
    }
    server.shutdown().await.unwrap();
}

async fn a_new_password_ends_connections_made_with_other_tokens(place: Place) {
    let server = place.open().await;
    let first = member(&server, "나그네", "traveler").await;
    let second = login(&server, "traveler", PASSWORD).await.token();
    let change = async |token: &str, old: &str, new: &str| {
        let body = json!({ "old": old, "new": new });
        post(&server, "/api/password", token, body).await
    };
    for (old, new, refusal) in [
        ("틀린 비밀번호", "another one", (401, "wrong_login")),
        (PASSWORD, "짧은것", (400, "invalid_password")),
        (PASSWORD, "Traveler", (400, "same_as_id")),
    ] {
        let (status, code) = change(&first, old, new).await.error();
        assert_eq!((status, code.as_str()), refusal);
    }

    // 바꾼 기기의 접속은 이어진다.
    let (mut client, _) = Client::join(&server, Via::WebSocket, &first).await;
    let third = change(&first, PASSWORD, "another one").await.token();
    assert_playing(&mut client, 1).await;
    for dead in [&first, &second] {
        assert_dead(&server, dead).await;
    }
    let refused = login(&server, "traveler", PASSWORD).await;
    assert_eq!(refused.error(), (401, "wrong_login".into()));

    // 다른 기기에서 바꾸면 끊긴다.
    let fourth = login(&server, "traveler", "another one").await.token();
    let fifth = change(&fourth, "another one", PASSWORD).await.token();
    assert_eq!(client.kicked().await, Some(kick::BAD_TOKEN));
    assert_dead(&server, &third).await;
    Client::join(&server, Via::WebSocket, &fifth).await;
    server.shutdown().await.unwrap();
}

async fn withdrawing_in_play_ends_everything(place: Place) {
    let server = place.open().await;
    let withdraw = async |token: &str, password: &str| {
        let body = json!({ "password": password });
        post(&server, "/api/withdraw", token, body).await
    };
    for via in BOTH {
        let token = member(&server, "나그네", "traveler").await;
        let (mut client, _) = Client::join(&server, via, &token).await;
        client
            .send(&ClientMsg::Block {
                name: "이웃".into(),
                on: true,
            })
            .await;
        assert_eq!(blocked(&mut client, 1).await, ["이웃"]);
        let refused = withdraw(&token, "틀린 비밀번호").await;
        assert_eq!(refused.error(), (401, "wrong_login".into()));
        assert_playing(&mut client, 1).await;

        assert_eq!(withdraw(&token, PASSWORD).await.status, 204);
        assert_eq!(client.kicked().await, Some(kick::DELETED));
        assert_dead(&server, &token).await;
        let refused = login(&server, "traveler", PASSWORD).await;
        assert_eq!(refused.error(), (401, "wrong_login".into()));

        // 같은 이름으로 다시 시작하면 처음부터다.
        let token = member(&server, "나그네", "traveler").await;
        let (mut client, _) = Client::join(&server, via, &token).await;
        assert!(blocked(&mut client, 0).await.is_empty());
        drop(client);
        // 나간 직후에 탈퇴해도 늦은 저장이 되살리지 않는다.
        assert_eq!(withdraw(&token, PASSWORD).await.status, 204);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_dead(&server, &token).await;
    }
    member(&server, "나그네", "traveler").await;
    server.shutdown().await.unwrap();
}

async fn names_ids_and_passwords_are_checked_before_registering(place: Place) {
    let server = place.open().await;
    member(&server, "나그네", "traveler").await;
    let guest = guest(&server, "손님").await;
    for (id, password, refusal) in [
        ("abc", PASSWORD, (400, "invalid_id")),
        ("\u{212A}ingdom", PASSWORD, (400, "invalid_id")),
        ("my id", PASSWORD, (400, "invalid_id")),
        ("TRAVELER", PASSWORD, (409, "id_taken")),
        ("another", "1234567", (400, "invalid_password")),
        ("longhero", "LongHero", (400, "same_as_id")),
    ] {
        for token in ["", &guest] {
            let mut body = json!({ "id": id, "password": password });
            if token.is_empty() {
                body["nickname"] = "새사람".into();
                body["weapon"] = 3.into();
            }
            let refused = post(&server, "/api/register", token, body).await;
            let (status, code) = refused.error();
            assert_eq!((status, code.as_str()), refusal, "{id}");
        }
    }
    for (nickname, weapon, refusal) in [
        ("나그네", 1, (409, "nickname_taken")),
        ("병신", 1, (400, "banned_nickname")),
        ("새 사람", 1, (400, "invalid_nickname")),
        ("새사람", 0, (400, "invalid_weapon")),
    ] {
        let body = json!({ "nickname": nickname, "weapon": weapon, "id": "another", "password": PASSWORD });
        let refused = post(&server, "/api/register", "", body).await;
        let (status, code) = refused.error();
        assert_eq!((status, code.as_str()), refusal);
    }
    let nameless = register(&server, "", "another").await;
    assert_eq!(nameless.error(), (400, "bad_request".into()));
    // 거절당한 것이 이름이나 아이디를 차지하고 있지 않다.
    member(&server, "새사람", "another").await;
    let expired = register(&server, "모르는토큰", "expired").await;
    assert_eq!(expired.error(), (401, "unauthorized".into()));
    server.shutdown().await.unwrap();
}

async fn nobody_can_start_with_a_name_that_looks_like_an_operator(place: Place) {
    let server = place.open().await;
    for nickname in ["운영자", "공식운영자", "GM", "xAdmin1"] {
        let mut body = json!({ "nickname": nickname, "weapon": 1 });
        let refused = post_guest(&server, body.clone()).await;
        assert_eq!(refused.error(), (400, "reserved_nickname".into()));
        body["id"] = "newcomer".into();
        body["password"] = PASSWORD.into();
        let refused = post(&server, "/api/register", "", body).await;
        assert_eq!(refused.error(), (400, "reserved_nickname".into()));
    }
    guest(&server, "공지영").await;
    member(&server, "gmail1", "newcomer").await;
    server.shutdown().await.unwrap();
}

async fn closed_signups_still_let_guests_register(place: Place) {
    let server = place.open().await;
    let token = guest(&server, "손님").await;
    let signups = async |open: bool| {
        let body = json!({ "open": open });
        let set = post(&server, "/admin/signups", "", body).await;
        assert_eq!(set.status, 204);
    };
    signups(false).await;
    let info = crate::client::get(&server, "/api/info").await.json();
    assert_eq!(info["signups_open"], false);
    let new = json!({ "nickname": "새사람", "weapon": 1 });
    let refused = post_guest(&server, new).await;
    assert_eq!(refused.error(), (403, "signups_closed".into()));
    let new = json!({ "nickname": "새사람", "weapon": 1, "id": "newbie", "password": PASSWORD });
    let refused = post(&server, "/api/register", "", new).await;
    assert_eq!(refused.error(), (403, "signups_closed".into()));

    register(&server, &token, "traveler").await.token();
    login(&server, "traveler", PASSWORD).await.token();
    signups(true).await;
    guest(&server, "새사람").await;
    server.shutdown().await.unwrap();
}

async fn wrong_passwords_are_limited(mut place: Place) {
    place.config.login_failures_per_id = 3;
    place.config.login_failures_per_ip = 7;
    let server = place.open().await;
    let token = member(&server, "나그네", "traveler").await;
    member(&server, "이웃", "neighbor").await;
    let fail = async |id: &str| login(&server, id, "틀린 비밀번호").await.error();
    let wrong = (401, "wrong_login".to_owned());
    let limited = (429, "login_limit".to_owned());

    // 맞힌 것은 세지 않는다.
    for _ in 0..4 {
        login(&server, "neighbor", PASSWORD).await.token();
    }
    // 있는 아이디와 없는 아이디가 똑같이 답한다.
    for id in ["traveler", "nobody"] {
        for _ in 0..3 {
            assert_eq!(fail(id).await, wrong);
        }
        assert_eq!(fail(&id.to_uppercase()).await, limited);
    }
    let right = login(&server, "traveler", PASSWORD).await;
    assert_eq!(
        right.error(),
        limited,
        "맞는 비밀번호인지도 알려 주지 않는다"
    );

    login(&server, "neighbor", PASSWORD).await.token();
    assert_eq!(fail("neighbor").await, wrong);
    let right = login(&server, "neighbor", PASSWORD).await;
    assert_eq!(
        right.error(),
        limited,
        "여러 아이디를 맞혀 보는 주소도 막는다"
    );

    // 이미 들어와 있거나 토큰이 있는 사람은 영향이 없다.
    let (mut client, _) = Client::join(&server, Via::WebSocket, &token).await;
    let still = |msg: &ServerMsg| matches!(msg, ServerMsg::Stats { .. }).then_some(());
    client.expect("Stats", still).await;
    server.shutdown().await.unwrap();
}

async fn others_cannot_lock_the_owner_out_of_the_account(place: Place) {
    let server = place.open().await;
    let token = member(&server, "나그네", "traveler").await;
    for _ in 0..10 {
        let wrong = login(&server, "traveler", "틀린 비밀번호").await;
        assert_eq!(wrong.error(), (401, "wrong_login".into()));
    }
    let locked = login(&server, "traveler", PASSWORD).await;
    assert_eq!(locked.error(), (429, "login_limit".into()));

    let body = json!({ "old": PASSWORD, "new": "another one" });
    let changed = post(&server, "/api/password", &token, body).await;
    let body = json!({ "password": "another one" });
    let withdrawn = post(&server, "/api/withdraw", &changed.token(), body).await;
    assert_eq!(withdrawn.status, 204);
    server.shutdown().await.unwrap();
}

async fn the_owner_too_can_be_wrong_only_so_often(place: Place) {
    let server = place.open().await;
    let token = member(&server, "나그네", "traveler").await;
    let ask = async |path: &str, password: &str| {
        let body = json!({ "password": password, "old": password, "new": "another one" });
        post(&server, path, &token, body).await.error()
    };
    let paths = ["/api/password", "/api/withdraw"];
    for i in 0..10 {
        let refused = ask(paths[i % 2], "틀린 비밀번호").await;
        assert_eq!(refused, (401, "wrong_login".into()));
    }
    for path in paths {
        let limited = (429, "login_limit".to_owned());
        assert_eq!(ask(path, PASSWORD).await, limited, "{path}");
    }
    login(&server, "traveler", PASSWORD).await.token();
    server.shutdown().await.unwrap();
}

async fn a_stolen_token_cannot_lock_the_owner_out(place: Place) {
    let server = place.open().await;
    let ask = async |path: &str, token: &str, password: &str| {
        let body = json!({ "password": password, "old": password, "new": "another one" });
        post(&server, path, token, body).await
    };
    let paths = ["/api/password", "/api/withdraw"];
    for (name, id, path) in [("하나", "hero_1", paths[0]), ("둘이", "hero_2", paths[1])] {
        let stolen = member(&server, name, id).await;
        let mine = login(&server, id, PASSWORD).await.token();
        for i in 0..10 {
            let wrong = ask(paths[i % 2], &stolen, "틀린 비밀번호").await;
            assert_eq!(wrong.error(), (401, "wrong_login".into()));
        }
        for path in paths {
            let limited = ask(path, &stolen, PASSWORD).await;
            assert_eq!(limited.error(), (429, "login_limit".into()), "{path}");
        }
        let done = ask(path, &mine, PASSWORD).await;
        assert!(matches!(done.status, 200 | 204), "{path} {}", done.status);
        // 훔친 토큰은 이제 쓸 수 없다.
        let gone = ask(path, &stolen, PASSWORD).await;
        assert_eq!(gone.error(), (401, "unauthorized".into()));
    }

    // 새로 로그인해도 바꾸고 탈퇴할 수 있다.
    let fresh = login(&server, "hero_1", "another one").await.token();
    let changed = ask(paths[0], &fresh, "another one").await.token();
    assert_eq!(ask(paths[1], &changed, "another one").await.status, 204);
    server.shutdown().await.unwrap();
}
