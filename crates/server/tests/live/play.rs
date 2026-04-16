//! 접속해서 걷고 말하기.

use std::time::Duration;

use crate::client::{BOTH, Client, Via, config, get, guest, post_guest};
use protocol::{ClientMsg, ServerMsg, channel, dir, kick, look, reject};
use serde_json::json;
use server::Server;

fn chat(text: &str) -> ClientMsg {
    ClientMsg::Chat {
        text: text.to_owned(),
    }
}

/// 두 사람이 서로 보일 만큼 가까운 곳(마을 한가운데)에서 시작한다.
async fn two_players(server: &Server, a: Via, b: Via) -> [(Client, (u16, i16, i16)); 2] {
    let (first, second) = (guest(server, "먼저온").await, guest(server, "나중온").await);
    let mut a = Client::join(server, a, &first).await;
    let mut b = Client::join(server, b, &second).await;
    let (a_id, b_id) = (a.1.0, b.1.0);
    for (me, other) in [(&mut a.0, b_id), (&mut b.0, a_id)] {
        me.expect("EnterPlayer", |msg| match msg {
            ServerMsg::EnterPlayer { id, .. } => (*id == other).then_some(()),
            _ => None,
        })
        .await;
    }
    [a, b]
}

#[tokio::test(flavor = "multi_thread")]
async fn players_see_each_other_walk_and_talk() {
    for via in BOTH {
        for other in BOTH {
            let server = Server::start(config()).await.unwrap();
            let [(mut a, (id, x, y)), (mut b, _)] = two_players(&server, via, other).await;

            a.step(1, dir::RIGHT).await;
            let ack = a
                .expect("StepAck", |msg| match msg {
                    ServerMsg::StepAck { seq, x, y, ok } => Some((*seq, *x, *y, *ok)),
                    _ => None,
                })
                .await;
            assert_eq!(ack, (1, x + 1, y, true));

            let moved = |msg: &ServerMsg| match msg {
                ServerMsg::Moves { moves } => {
                    moves.iter().find(|m| m.id == id).map(|m| (m.x, m.y, m.dir))
                }
                _ => None,
            };
            assert_eq!(b.expect("Moves", moved).await, (x + 1, y, dir::RIGHT));
            assert_eq!(b.datagrams > 0, other == Via::WebTransport);
            if other == Via::WebTransport {
                // 멈춘 뒤에는 스트림으로 한 번 더 온다.
                let datagrams = b.datagrams;
                assert_eq!(b.expect("다시 알림", moved).await, (x + 1, y, dir::RIGHT));
                assert_eq!(b.datagrams, datagrams);
            }

            a.send(&chat("안녕하세요 fuck")).await;
            for client in [&mut a, &mut b] {
                let heard = client
                    .expect("Chat", |msg| match msg {
                        ServerMsg::Chat {
                            channel: channel::SAY,
                            id,
                            name,
                            text,
                        } => Some((*id, name.clone(), text.clone())),
                        _ => None,
                    })
                    .await;
                assert_eq!(heard, (id, "먼저온".into(), "안녕하세요 ****".into()));
            }

            drop(a);
            b.expect("Leave", |msg| match msg {
                ServerMsg::Leave { ids } => ids.contains(&id).then_some(()),
                _ => None,
            })
            .await;
            server.shutdown().await.unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_steady_walker_is_never_refused() {
    let server = Server::start(config()).await.unwrap();
    for via in BOTH {
        let name = format!("{via:?}")[3..8].to_owned();
        let token = guest(&server, &name).await;
        let (mut client, (_, x, y)) = Client::join(&server, via, &token).await;
        let mut clock = tokio::time::interval(Duration::from_millis(300));
        for seq in 1..=20 {
            clock.tick().await;
            client
                .step(seq, [dir::LEFT, dir::RIGHT][usize::from(seq % 2)])
                .await;
        }
        let acks: Vec<_> = client
            .collect(Duration::from_secs(1))
            .await
            .into_iter()
            .filter_map(|msg| match msg {
                ServerMsg::StepAck { seq, x, y, ok } => Some((seq, x, y, ok)),
                _ => None,
            })
            .collect();
        let expected: Vec<_> = (1..=20)
            .map(|seq| (seq, x + (seq % 2) as i16, y, true))
            .collect();
        assert_eq!(acks, expected);
    }
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn pings_are_answered_without_waiting_for_a_tick() {
    let server = Server::start(config()).await.unwrap();
    for (via, name) in BOTH.into_iter().zip(["핑하나", "핑둘이"]) {
        let token = guest(&server, name).await;
        let (mut client, _) = Client::join(&server, via, &token).await;
        for t in 1..=5 {
            let sent = std::time::Instant::now();
            client.send(&ClientMsg::Ping { t }).await;
            let pong = |msg: &ServerMsg| {
                matches!(msg, ServerMsg::Pong { t: got } if *got == t).then_some(())
            };
            client.expect("Pong", pong).await;
            assert!(
                sent.elapsed() < Duration::from_millis(80),
                "{:?}",
                sent.elapsed()
            );
        }
    }
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_connection_replaces_the_first_and_keeps_its_place() {
    for via in BOTH {
        let server = Server::start(config()).await.unwrap();
        let token = guest(&server, "나그네").await;
        let (mut first, (_, x, y)) = Client::join(&server, via, &token).await;
        for seq in 1..=3 {
            first.step(seq, dir::DOWN).await;
            first
                .expect("StepAck", |m| {
                    matches!(m, ServerMsg::StepAck { ok: true, .. }).then_some(())
                })
                .await;
        }

        // 저장이 끝나기 전에 들어와도 걸어간 자리에서 이어진다.
        for _ in 0..3 {
            let (second, me) = Client::join(&server, via, &token).await;
            assert_eq!((me.1, me.2), (x, y + 3));
            assert_eq!(first.kicked().await, Some(kick::REPLACED));
            first = second;
        }
        let info = get(&server, "/api/info").await.json();
        assert_eq!(info["online"], 1);
        server.shutdown().await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_chosen_look_is_worn_from_the_start_and_a_new_one_is_kept() {
    const ELF_WOMAN: u32 = look::RACE.put(1) | look::SEX.put(1);
    const ORC: u32 = look::RACE.put(2);
    let worn = |msg: &ServerMsg| match msg {
        ServerMsg::Welcome { look, .. } => Some(*look),
        _ => None,
    };
    for via in BOTH {
        let server = Server::start(config()).await.unwrap();
        let body = json!({ "nickname": "나그네", "weapon": 2, "look": ELF_WOMAN });
        let token = post_guest(&server, body).await.token();
        let mut client = Client::connect(&server, via).await;
        client.hello(&token).await;
        assert_eq!(client.expect("Welcome", worn).await, ELF_WOMAN);

        // 옆에 선 사람도 들어오면서 보고, 바꾸면 함께 듣는다.
        let (mut other, _) = Client::join(&server, via, &guest(&server, "구경꾼").await).await;
        let seen = other.expect("EnterPlayer", |msg| match msg {
            ServerMsg::EnterPlayer { name, look, .. } if name == "나그네" => Some(*look),
            _ => None,
        });
        assert_eq!(seen.await, ELF_WOMAN);
        client.send(&ClientMsg::Look { look: ORC }).await;
        for who in [&mut client, &mut other] {
            let told = who.expect("Look", |msg| match msg {
                ServerMsg::Look { look, .. } => Some(*look),
                _ => None,
            });
            assert_eq!(told.await, ORC);
        }

        drop(client);
        let mut client = Client::connect(&server, via).await;
        client.hello(&token).await;
        assert_eq!(client.expect("Welcome", worn).await, ORC);
        server.shutdown().await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_logins_leave_exactly_one() {
    let server = Server::start(config()).await.unwrap();
    let token = guest(&server, "나그네").await;
    let mut clients = Vec::new();
    for i in 0..8 {
        clients.push(Client::connect(&server, BOTH[i % 2]).await);
    }
    let results = clients.into_iter().map(|mut client| {
        let token = token.clone();
        tokio::spawn(async move {
            client.hello(&token).await;
            let welcomed = client.collect(Duration::from_secs(4)).await;
            let kicked = welcomed.iter().any(|m| {
                matches!(
                    m,
                    ServerMsg::Kick {
                        reason: kick::REPLACED,
                        ..
                    }
                )
            });
            (client, kicked)
        })
    });
    let mut alive = Vec::new();
    for result in results.collect::<Vec<_>>() {
        let (client, kicked) = result.await.unwrap();
        if !kicked {
            alive.push(client);
        }
    }
    assert_eq!(alive.len(), 1);
    assert_eq!(get(&server, "/api/info").await.json()["online"], 1);
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_has_its_own_limit() {
    let server = Server::start(config()).await.unwrap();
    let token = guest(&server, "수다쟁이").await;
    let (mut client, _) = Client::join(&server, Via::WebSocket, &token).await;
    for _ in 0..6 {
        client.send(&chat("안녕")).await;
    }
    client
        .expect("Reject", |msg| {
            matches!(
                msg,
                ServerMsg::Reject {
                    code: reject::CHAT_LIMIT
                }
            )
            .then_some(())
        })
        .await;
    server.shutdown().await.unwrap();
}
