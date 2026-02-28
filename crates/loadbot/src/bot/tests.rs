use std::collections::HashSet;
use std::pin::pin;

use protocol::{ItemStack, slot};
use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;

use super::*;
use crate::map::tests::split_map;

fn shared() -> Shared {
    Shared {
        api: Api::new("http://127.0.0.1:1", None).unwrap(),
        map: split_map(),
        rules: Rules::load().unwrap(),
        stats: Stats::new(1),
        roster: Roster::new(1),
        sightings: Sightings::new(),
        behavior: Behavior::Walk,
        chat_rate: 0.0,
        name_tag: 0,
        wt: None,
    }
}

fn walking(shared: &Shared) -> Bot<'_> {
    let mut bot = Bot::new(shared, 0, false);
    bot.at = (50, 50);
    bot
}

fn sent_seq(msg: Option<ClientMsg>) -> Option<u16> {
    match msg {
        Some(ClientMsg::Step { seq, .. }) => Some(seq),
        _ => None,
    }
}

#[test]
fn nicknames_are_unique_and_valid() {
    let names: HashSet<_> = (0..5_000).map(|id| nickname(123_456, id)).collect();
    assert_eq!(names.len(), 5_000);
    assert!(names.iter().all(|n| n.chars().count() == 8));
    assert_ne!(nickname(1, 0), nickname(2, 0));
}

#[test]
fn at_most_three_steps_wait_for_an_answer() {
    let shared = shared();
    let mut bot = walking(&shared);
    let sent: Vec<_> = (0..5).map(|_| sent_seq(bot.next_step())).collect();
    assert_eq!(sent, [Some(1), Some(2), Some(3), None, None]);
    let first = bot.pending[0].to;
    bot.on_ack(1, first, true);
    assert_eq!(sent_seq(bot.next_step()), Some(4));
    assert_eq!(shared.stats.violations(), []);
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_never_comes_is_counted_once() {
    let shared = shared();
    let mut bot = walking(&shared);
    bot.next_step();
    assert!(bot.next_ping().is_some());
    for _ in 0..30 {
        tokio::time::advance(Duration::from_millis(300)).await;
        bot.next_step();
    }
    assert_eq!(bot.next_ping(), None);
    assert_eq!(
        shared.stats.violations(),
        [(Violation::AckTimeout, 1), (Violation::PongTimeout, 1)]
    );
}

#[test]
fn a_rejection_moves_back_and_waits_for_steps_already_sent() {
    let shared = shared();
    let mut bot = walking(&shared);
    for _ in 0..3 {
        bot.next_step();
    }
    bot.on_ack(1, (50, 50), false);
    bot.on_ack(2, (50, 50), false);
    assert_eq!(bot.next_step(), None);
    // 거절을 보내는 사이 도착한 이동은 서버가 새 자리에서 받아들인다.
    bot.on_ack(3, (51, 50), true);
    assert_eq!(bot.at, (51, 50));
    assert_eq!(sent_seq(bot.next_step()), Some(4));
    assert_eq!(shared.stats.violations(), []);
}

#[test]
fn wrong_answers_are_violations() {
    let shared = shared();
    let mut bot = walking(&shared);
    bot.next_step();
    bot.on_ack(9, (50, 50), true);
    bot.on_ack(1, (200, 200), true);
    assert_eq!(bot.at, (200, 200));
    assert_eq!(
        shared.stats.violations(),
        [(Violation::UnexpectedAck, 1), (Violation::AckPosition, 1)]
    );
}

fn frame(tick: u32, msgs: &[ServerMsg]) -> Inbound {
    let mut payload = protocol::begin_frame(tick);
    msgs.iter()
        .for_each(|msg| protocol::Wire::put(msg, &mut payload));
    Inbound {
        payload: payload.into(),
        datagram: false,
    }
}

fn step_ack(seq: u16, (x, y): Pos, ok: bool) -> ServerMsg {
    ServerMsg::StepAck { seq, x, y, ok }
}

/// 방금 접속해 (50, 50)에 선 사람에게 오는 것.
fn greeting(shared: &Shared) -> Vec<ServerMsg> {
    vec![
        ServerMsg::Welcome {
            version: PROTOCOL_VERSION,
            self_id: 0,
            map_hash: shared.map.hash,
            x: 50,
            y: 50,
            dir: 0,
            guest: true,
            admin: false,
            name: "봇".into(),
        },
        ServerMsg::Stats {
            level: 1,
            exp: 0,
            exp_need: 20,
            hp: 61,
            max_hp: 61,
            mp: 34,
            max_mp: 34,
            atk: 14,
            def: 1,
            gold: 0,
            hp_potion: 0,
            mp_potion: 0,
        },
        ServerMsg::Inventory {
            items: vec![ItemStack {
                uid: 1,
                item: 1,
                plus: 0,
                slot: slot::MAIN,
            }],
        },
        ServerMsg::Focus {
            counts: vec![0; 9],
            band: 0,
        },
        ServerMsg::Blocked { names: Vec::new() },
    ]
}

#[tokio::test(start_paused = true)]
async fn death_excuses_refused_steps_but_not_a_missing_revival() {
    let shared = shared();
    shared.stats.measuring.store(true, Relaxed);
    let mut bot = walking(&shared);
    let refused = |seq| step_ack(seq, (50, 50), false);
    bot.receive(frame(1, &greeting(&shared))).unwrap();
    bot.next_step();
    bot.next_step();
    bot.receive(frame(2, &[refused(1), ServerMsg::Death { id: 0 }]))
        .unwrap();
    bot.receive(frame(3, &[refused(2)])).unwrap();
    assert_eq!(shared.stats.step_rejected.load(Relaxed), 0);
    assert_eq!(shared.stats.hunting.deaths.load(Relaxed), 1);

    let revive_timeouts = || {
        let found = shared.stats.violations();
        found.iter().any(|v| v.0 == Violation::ReviveTimeout)
    };
    // 한 번은 걸어 보고, 거절당하면 부활할 때까지 가만히 있는다.
    assert_eq!(sent_seq(bot.next_step()), Some(3));
    assert_eq!(bot.next_step(), None);
    bot.receive(frame(4, &[refused(3)])).unwrap();
    assert_eq!(shared.stats.step_rejected.load(Relaxed), 0);
    tokio::time::advance(Duration::from_secs(4)).await;
    assert_eq!(bot.next_step(), None);
    assert!(!revive_timeouts());
    tokio::time::advance(Duration::from_secs(2)).await;
    assert_eq!(bot.next_step(), None);
    assert!(revive_timeouts());
}

#[test]
fn a_dash_drops_the_steps_that_were_waiting() {
    let shared = shared();
    shared.stats.measuring.store(true, Relaxed);
    let mut bot = walking(&shared);
    bot.receive(frame(1, &greeting(&shared))).unwrap();
    bot.next_step();
    bot.next_step();
    let landed = ServerMsg::Teleport {
        id: 0,
        x: 54,
        y: 50,
    };
    let dropped = [1, 2].map(|seq| step_ack(seq, (54, 50), false));
    bot.receive(frame(2, &[landed])).unwrap();
    assert_eq!(bot.next_step(), None, "버려진 걸음의 답을 기다린다");
    bot.receive(frame(3, &dropped)).unwrap();
    assert_eq!((bot.at, bot.confirmed), ((54, 50), (54, 50)));
    assert_eq!(shared.stats.step_rejected.load(Relaxed), 0);

    assert_eq!(sent_seq(bot.next_step()), Some(3));
    bot.receive(frame(4, &[step_ack(3, (54, 50), false)]))
        .unwrap();
    assert_eq!(shared.stats.step_rejected.load(Relaxed), 1);
}

#[tokio::test(start_paused = true)]
async fn a_deal_without_an_answer_is_found() {
    let shared = shared();
    let mut bot = walking(&shared);
    bot.receive(frame(1, &greeting(&shared))).unwrap();
    bot.own.asked(&ClientMsg::Buy { entry: 1, count: 1 });
    let found = || {
        let found = shared.stats.violations();
        found.contains(&(Violation::DealTimeout, 1))
    };
    tokio::time::advance(Duration::from_secs(4)).await;
    bot.next_step();
    assert!(!found());
    tokio::time::advance(Duration::from_secs(2)).await;
    bot.next_step();
    bot.next_step();
    assert!(found());
}

/// 붙어만 있고 아무 말도 하지 않는 서버. 두 번째 것을 들고 있는 동안 끊기지 않는다.
async fn silent_server() -> (Conn, impl Sized) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let accept = async {
        let (stream, _) = listener.accept().await.unwrap();
        accept_async(stream).await.unwrap()
    };
    let (conn, server) = tokio::join!(Conn::websocket(&url), accept);
    (conn.unwrap(), server)
}

#[tokio::test]
async fn screens_are_compared_until_the_signal_to_stop_but_never_after() {
    let mut shared = shared();
    shared.roster = Roster::new(2);
    // 바로 곁에 있는데 보이지 않는 사람. 견줄 때마다 위반이다.
    shared.roster.set(1, 7, (51, 50));
    let hidden = || {
        let found = shared.stats.violations().into_iter();
        let mut hidden = found.filter(|v| v.0 == Violation::HiddenPlayer);
        hidden.next().map_or(0, |v| v.1)
    };
    let (mut conn, _server) = silent_server().await;
    let mut bot = walking(&shared);
    bot.receive(frame(1, &greeting(&shared))).unwrap();

    tokio::time::pause();
    let almost = AUDIT_EVERY - Duration::from_millis(1);
    // 신호와 견줄 때가 함께 왔을 때 무엇을 먼저 할지 운에 맡기면 스무 번 안에 견주게 된다.
    for _ in 0..20 {
        let (send, mut stop) = watch::channel(false);
        let mut playing = pin!(bot.play_until(&mut stop, &mut conn));
        assert!(timeout(almost, &mut playing).await.is_err());
        send.send_replace(true);
        tokio::time::advance(Duration::from_millis(2)).await;
        playing.await.unwrap();
        assert_eq!(hidden(), 0);
    }

    let (_send, mut stop) = watch::channel(false);
    let playing = bot.play_until(&mut stop, &mut conn);
    assert!(timeout(AUDIT_EVERY, playing).await.is_err());
    assert_eq!(hidden(), 1);
}
