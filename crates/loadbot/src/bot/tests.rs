use std::collections::HashSet;
use std::pin::pin;

use protocol::{ItemStack, slot};
use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;

use super::*;
use crate::map::tests::split_map;
use crate::rules::{Boons, Dresser, Life, Wish, exp_need};

fn shared() -> Shared {
    Shared {
        api: Api::new("http://127.0.0.1:1", None).unwrap(),
        map: split_map(),
        rules: Rules::load().unwrap(),
        stats: Stats::new(1),
        roster: Roster::new(1),
        sightings: Sightings::new(),
        behavior: Behavior::Walk,
        place: Place::Anywhere,
        chat_rate: 0.0,
        name_tag: 0,
        wt: None,
    }
}

/// 겉모습을 고르지 않고 만든 봇. 접속하면 첫 모습이다.
fn plain(shared: &Shared, id: usize) -> Bot<'_> {
    let mut bot = Bot::new(shared, id, false);
    bot.own = Own::new(&shared.rules);
    bot
}

fn walking(shared: &Shared) -> Bot<'_> {
    let mut bot = plain(shared, 0);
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

/// 마을에 서 있는 30레벨. 나무 언월도를 들었다.
struct Veteran {
    level: u8,
    boons: Boons,
    items: Vec<ItemStack>,
}

impl Veteran {
    const AT: Pos = (128, 128);

    fn new() -> Self {
        Self {
            level: 30,
            boons: Boons::default(),
            items: vec![ItemStack {
                uid: 1,
                item: 1,
                plus: 0,
                slot: slot::MAIN,
            }],
        }
    }

    fn stats(&self, rules: &Rules) -> ServerMsg {
        let full = rules.ability(self.level, &self.items, &self.boons).unwrap();
        ServerMsg::Stats {
            level: self.level,
            exp: 0,
            exp_need: exp_need(self.level),
            hp: full.max_hp,
            max_hp: full.max_hp,
            mp: full.max_mp,
            max_mp: full.max_mp,
            atk: full.atk,
            def: full.def,
            gold: 0,
            hp_potion: 0,
            mp_potion: 0,
        }
    }

    fn greeting(&self, shared: &Shared) -> Vec<ServerMsg> {
        let mut msgs = greeting(shared);
        if let ServerMsg::Welcome { x, y, .. } = &mut msgs[0] {
            (*x, *y) = Self::AT;
        }
        msgs[1] = self.stats(&shared.rules);
        msgs
    }

    /// `asked`에 온 답들. 첫 번째로 되는 것만 이루어진다.
    fn answer(&mut self, asked: &[ClientMsg], rules: &Rules) -> Vec<ServerMsg> {
        let (mut refused, mut told) = (Vec::new(), Vec::new());
        for msg in asked {
            let &ClientMsg::Rebirth { boon, weapon } = msg else {
                panic!("{msg:?}");
            };
            let life = Life {
                level: self.level,
                boons: &self.boons,
            };
            match rules.reborn(Wish { boon, weapon }, &life) {
                Ok(boons) => {
                    (self.level, self.boons) = (1, boons);
                    told = vec![
                        ServerMsg::Reborn {
                            id: 0,
                            rebirths: boons.total(),
                            step_ms: rules.step_ms(boons.speed).unwrap(),
                        },
                        ServerMsg::Inventory {
                            items: self.items.clone(),
                        },
                        ServerMsg::Focus {
                            counts: vec![0; 9],
                            band: 0,
                        },
                        boons.msg(),
                        self.stats(rules),
                    ];
                }
                Err(code) => refused.push(ServerMsg::Reject { code }),
            }
        }
        [refused, told].concat()
    }
}

#[tokio::test(start_paused = true)]
async fn even_bots_are_reborn_once_however_often_they_ask() {
    let mut shared = shared();
    (shared.behavior, shared.place) = (Behavior::Town, Place::Town);
    shared.stats = Stats::new(60);
    shared.roster = Roster::new(60);
    let (mut twice, mut quicker) = (0, 0);
    for id in 0..60 {
        let mut bot = plain(&shared, id);
        let mut truth = Veteran::new();
        bot.receive(frame(1, &truth.greeting(&shared))).unwrap();
        assert_eq!(bot.pace(), Duration::from_millis(300));
        for tick in 2..40 {
            tokio::time::advance(Duration::from_millis(500)).await;
            let mut asked = Vec::from_iter(bot.next_act());
            asked.extend(bot.next_again());
            if asked.is_empty() || !matches!(asked[0], ClientMsg::Rebirth { .. }) {
                bot.own.give_up_waiting(Instant::now() + ANSWER_TIMEOUT);
                continue;
            }
            assert_eq!(bot.next_act(), None, "답을 기다린다");
            twice += usize::from(asked.len() == 2);
            let answer = truth.answer(&asked, &shared.rules);
            bot.receive(frame(tick, &answer)).unwrap();
        }
        let times = shared.stats.rebirths[id].load(Relaxed);
        assert_eq!(times, u64::from(id % 2 == 0), "봇 {id}");
        assert_eq!(shared.stats.veterans[id].load(Relaxed), id % 2 == 0);
        if truth.boons.speed == 1 {
            assert_eq!(bot.pace(), Duration::from_millis(200));
            quicker += 1;
        }
    }
    assert_eq!(shared.stats.violations(), []);
    assert!(twice > 5 && quicker > 0, "{twice}, {quicker}");
}

#[test]
fn only_my_own_ultimates_are_counted() {
    let shared = shared();
    shared.stats.measuring.store(true, Relaxed);
    let mut bot = walking(&shared);
    bot.receive(frame(1, &greeting(&shared))).unwrap();
    let cast = |src, skill| ServerMsg::SkillFx {
        src,
        skill,
        x: 50,
        y: 50,
    };
    bot.receive(frame(2, &[cast(0, 73), cast(0, 1), cast(5, 73)]))
        .unwrap();
    assert_eq!(shared.stats.hunting.ultimates.load(Relaxed), 1);
}

/// 벽이 x 100에 선 맵에서, (97, 50)에 서서 네 칸을 가는 이동 스킬을 썼을 때 나온 위반.
fn strode_to(to: Pos) -> Vec<(Violation, u64)> {
    let shared = shared();
    shared.stats.measuring.store(true, Relaxed);
    let mut bot = walking(&shared);
    let mut greeting = greeting(&shared);
    if let ServerMsg::Welcome { x, .. } = &mut greeting[0] {
        *x = 97;
    }
    let mut spent = greeting[1].clone();
    if let ServerMsg::Stats { mp, .. } = &mut spent {
        *mp -= 6;
    }
    bot.receive(frame(1, &greeting)).unwrap();
    let cast = [
        ServerMsg::Cooldown {
            skill: 82,
            ms: 8000,
        },
        ServerMsg::SkillFx {
            src: 0,
            skill: 82,
            x: 97,
            y: 50,
        },
        ServerMsg::Teleport {
            id: 0,
            x: to.0,
            y: to.1,
        },
        spent,
    ];
    bot.receive(frame(2, &cast)).unwrap();
    assert_eq!(shared.stats.hunting.strides.load(Relaxed), 1);
    assert_eq!((bot.at, bot.confirmed), (to, to));
    shared.stats.violations()
}

#[test]
fn a_move_stops_only_right_before_a_wall_and_never_jumps_over_it() {
    assert_eq!(strode_to((99, 50)), [], "벽 앞까지 두 칸");
    assert_eq!(strode_to((93, 50)), [], "반대쪽은 네 칸을 다 간다");
    assert_eq!(strode_to((97, 54)), []);
    let wrong = [(Violation::BadLeap, 1)];
    assert_eq!(strode_to((98, 50)), wrong, "까닭 없이 덜 갔다");
    assert_eq!(strode_to((94, 50)), wrong);
    assert_eq!(strode_to((101, 50)), wrong, "벽을 건너뛰었다");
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
            look: 0,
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
        Boons::default().msg(),
        ServerMsg::Blocked { names: Vec::new() },
        ServerMsg::Visited { zones: 1 },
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

#[test]
fn steps_dropped_on_the_way_to_another_town_are_not_held_against_the_server() {
    let shared = shared();
    shared.stats.measuring.store(true, Relaxed);
    let mut bot = plain(&shared, 0);
    let greeting = Veteran::new().greeting(&shared);
    bot.receive(frame(1, &greeting)).unwrap();
    bot.next_step();
    bot.sending(&ClientMsg::Travel { zone: 4 });
    // 보낸 뒤에 한 걸음 더 떼었다. 새 자리에서는 벽일 수도 있다.
    bot.next_step();
    let landed = ServerMsg::Teleport {
        id: 0,
        x: 336,
        y: 119,
    };
    let told = [step_ack(1, (128, 128), false), landed];
    bot.receive(frame(2, &told)).unwrap();
    assert_eq!(bot.next_step(), None, "남은 걸음의 답을 기다린다");
    bot.receive(frame(4, &[step_ack(2, (336, 119), false)]))
        .unwrap();
    assert_eq!((bot.at, bot.confirmed), ((336, 119), (336, 119)));
    assert_eq!(shared.stats.step_rejected.load(Relaxed), 0);
    assert!(sent_seq(bot.next_step()).is_some());
}

#[test]
fn the_dead_ask_once_to_be_sent_home_and_for_a_new_look_and_expect_no_answer() {
    let mut shared = shared();
    shared.behavior = Behavior::Hunt;
    let mut bot = walking(&shared);
    bot.receive(frame(1, &greeting(&shared))).unwrap();
    bot.receive(frame(2, &[ServerMsg::Death { id: 0 }]))
        .unwrap();
    assert_eq!(bot.next_act(), Some(ClientMsg::Travel { zone: 0 }));
    assert!(matches!(bot.next_again(), Some(ClientMsg::Look { look }) if look != 0));
    assert_eq!((bot.next_act(), bot.next_again()), (None, None));
    assert!(!bot.own.is_waiting());
    assert_eq!(bot.next_look(), None, "죽어서는 더 청하지 않는다");
    let rejected = |bot: &mut Bot<'_>, code| {
        bot.receive(frame(3, &[ServerMsg::Reject { code }]))
            .unwrap();
        let found = shared.stats.violations();
        found.iter().any(|v| v.0 == Violation::UnexpectedReject)
    };
    assert!(!rejected(&mut bot, protocol::reject::CHAT_LIMIT));
    assert!(rejected(&mut bot, protocol::reject::OUT_OF_RANGE));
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
    shared.roster.set(1, 7, (51, 50), 300);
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

#[test]
fn looks_are_asked_for_in_every_way_and_each_change_is_counted() {
    let shared = shared();
    shared.stats.measuring.store(true, Relaxed);
    let mut bot = Bot::new(&shared, 0, false);
    let mut me = Dresser {
        look: bot.own.look(),
        last: None,
    };
    let mut greeting = greeting(&shared);
    if let ServerMsg::Welcome { look, .. } = &mut greeting[0] {
        *look = me.look;
    }
    bot.receive(frame(1, &greeting)).unwrap();

    let (mut asked, mut changed, mut idle) = (0, 0, 0);
    let mut refused = HashSet::new();
    for tick in (2..).step_by(7).take(300) {
        let mut asks = Vec::from_iter(bot.next_look());
        asks.extend(bot.next_again());
        assert!(!asks.is_empty());
        assert_eq!(bot.next_look(), None, "답을 기다린다");
        asked += asks.len() as u64;
        let mut answer = Vec::new();
        for ask in asks {
            let ClientMsg::Look { look } = ask else {
                panic!("{ask:?}");
            };
            match me.wear(&shared.rules.looks, look, tick) {
                Ok(true) => {
                    me = Dresser {
                        look,
                        last: Some(tick),
                    };
                    changed += 1;
                    answer.push(ServerMsg::Look { id: 0, look });
                }
                Ok(false) => idle += 1,
                Err(code) => {
                    refused.insert(code);
                    answer.insert(0, ServerMsg::Reject { code });
                }
            }
        }
        bot.receive(frame(tick, &answer)).unwrap();
        assert_eq!(bot.own.look(), me.look);
    }
    assert_eq!(shared.stats.violations(), []);
    assert_eq!(shared.stats.looks[0].load(Relaxed), changed);
    assert_eq!(shared.stats.trading.looks.load(Relaxed), asked);
    assert!(changed > 100 && idle > 10, "{changed}, {idle}");
    assert_eq!(refused.len(), 2, "없는 겉모습과 너무 이른 것");
    assert!(asked > 350, "바꾸자마자 한 번 더 청하기도 한다: {asked}");

    // 다른 요청의 답을 기다릴 때는 청하지 않는다.
    bot.sending(&ClientMsg::Travel { zone: 4 });
    assert_eq!(bot.next_look(), None);
}
