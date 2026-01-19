use protocol::hit_kind::{HEAL, NORMAL, SKILL};

use super::*;
use crate::roster::PeerVitals;
use crate::rules::tests::RULES;

const ME: u16 = 1;
/// 체력 56, 6틱에 한 칸.
const INK_DROP: u8 = 1;

fn enter(id: u16) -> ServerMsg {
    ServerMsg::EnterPlayer {
        id,
        x: 1,
        y: 1,
        dir: 0,
        job: 0,
        level: 1,
        hp_pct: 100,
        weapon: 0,
        flags: 0,
        name: "봇".into(),
    }
}

fn monster(id: u16) -> ServerMsg {
    ServerMsg::EnterMonster {
        id,
        kind: INK_DROP,
        x: 1,
        y: 1,
        dir: 0,
        hp_pct: 100,
    }
}

fn leave(ids: &[u16]) -> ServerMsg {
    ServerMsg::Leave { ids: ids.to_vec() }
}

fn moves(ids: &[u16]) -> ServerMsg {
    ServerMsg::Moves {
        moves: ids
            .iter()
            .map(|&id| Move {
                id,
                x: 2,
                y: 1,
                dir: 3,
            })
            .collect(),
    }
}

fn welcome() -> ServerMsg {
    ServerMsg::Welcome {
        version: 1,
        self_id: ME,
        map_hash: 0,
        x: 1,
        y: 1,
        dir: 0,
        job: 0,
        guest: true,
        admin: false,
        name: "나".into(),
    }
}

fn stats() -> ServerMsg {
    ServerMsg::Stats {
        level: 1,
        exp: 0,
        exp_need: 20,
        hp: 72,
        max_hp: 72,
        mp: 22,
        max_mp: 22,
        atk: 10,
        def: 3,
        gold: 0,
        hp_potion: 0,
        mp_potion: 0,
    }
}

fn hit(src: u16, dst: u16, amount: u16, kind: u8, hp_pct: u8) -> ServerMsg {
    ServerMsg::Hit {
        src,
        dst,
        amount,
        kind,
        hp_pct,
    }
}

fn death(id: u16) -> ServerMsg {
    ServerMsg::Death { id }
}

fn skill_fx(src: u16) -> ServerMsg {
    ServerMsg::SkillFx {
        src,
        skill: 4,
        x: 1,
        y: 1,
    }
}

fn frozen(id: u16) -> ServerMsg {
    ServerMsg::Status {
        id,
        status: status::FROZEN,
        ms: 2000,
    }
}

struct Session {
    view: View<'static>,
    sightings: Sightings,
    found: Vec<Finding>,
}

impl Session {
    /// WebSocket
    fn new() -> Self {
        Self::open(false)
    }

    /// WebTransport
    fn lossy() -> Self {
        Self::open(true)
    }

    fn open(lossy: bool) -> Self {
        let mut s = Self {
            view: View::new(&RULES, lossy),
            sightings: Sightings::new(),
            found: Vec::new(),
        };
        s.stream(1, &[welcome(), stats()]);
        s
    }

    fn stream(&mut self, tick: u32, msgs: &[ServerMsg]) {
        self.view.reliable(tick, msgs, &mut self.found);
    }

    fn datagram(&mut self, tick: u32, ids: &[u16]) {
        self.view
            .datagram(100, tick, &[moves(ids)], &mut self.found);
    }

    fn audit(&mut self, others: &[Peer]) {
        let others = others.iter().copied();
        self.view
            .audit((1, 1), others, &self.sightings, &mut self.found);
    }

    fn kinds(&self) -> Vec<Violation> {
        self.found.iter().map(|f| f.kind).collect()
    }
}

#[test]
fn a_normal_session_has_no_findings() {
    let mut s = Session::new();
    s.stream(2, &[enter(2), enter(3), monster(9)]);
    s.stream(3, &[moves(&[2, 9])]);
    s.stream(3, &[ServerMsg::Pong { t: 1 }]);
    s.stream(4, &[leave(&[2, 9]), enter(4)]);
    s.stream(9, &[enter(2)]);
    assert_eq!(s.kinds(), []);
}

fn move_to(id: u16, x: u8, y: u8, dir: u8) -> ServerMsg {
    ServerMsg::Moves {
        moves: vec![Move { id, x, y, dir }],
    }
}

#[test]
fn walking_is_step_by_step() {
    let mut s = Session::new();
    s.stream(10, &[enter(2), enter(3)]);
    // 데이터그램 몇 개를 잃어버려 여러 칸을 건너뛴 것은 괜찮다.
    s.stream(11, &[move_to(2, 2, 1, 3)]);
    s.stream(41, &[move_to(2, 12, 1, 3)]);
    // 늦게 온 옛 이동은 자리를 바꾸지 않는다.
    s.view
        .datagram(20, 12, &[move_to(2, 2, 2, 0)], &mut s.found);
    s.stream(42, &[move_to(2, 12, 2, 0)]);
    assert_eq!(s.kinds(), []);

    s.stream(43, &[move_to(2, 0, 0, 0)]);
    s.stream(44, &[move_to(3, 1, 1, 9)]);
    assert_eq!(s.kinds(), [Violation::ImpossibleMove; 2]);
}

#[test]
fn a_late_step_may_catch_up_but_running_is_found() {
    let mut s = Session::new();
    s.stream(10, &[enter(2)]);
    // 늦게 온 요청 때문에 두 칸을 붙여 걷고 다시 3틱 간격이 된다.
    for (tick, x) in [(20, 2), (21, 3), (23, 4), (26, 5), (29, 6)] {
        s.stream(tick, &[move_to(2, x, 1, 3)]);
    }
    assert_eq!(s.kinds(), []);
    for (tick, x) in [(31, 7), (33, 8), (35, 9), (37, 10)] {
        s.stream(tick, &[move_to(2, x, 1, 3)]);
    }
    assert!(s.kinds().contains(&Violation::ImpossibleMove));
}

fn peer(id: u16, at: Pos) -> Peer {
    Peer {
        id,
        at,
        vitals: None,
    }
}

#[test]
fn missing_people_and_stale_positions_are_found() {
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(30, &[]);
    // 멀리 있는 사람은 보이지 않아도 된다.
    s.audit(&[peer(2, (5, 1)), peer(3, (60, 1)), peer(4, (1, 20))]);
    assert_eq!(s.kinds(), []);
    s.audit(&[peer(2, (5, 1)), peer(3, (4, 4))]);
    assert_eq!(s.kinds(), [Violation::HiddenPlayer]);
    s.audit(&[peer(2, (1, 40))]);
    assert_eq!(
        s.kinds(),
        [Violation::HiddenPlayer, Violation::WrongPosition]
    );

    // 50명이 보이면 나머지는 보이지 않는 것이 맞다.
    let mut s = Session::new();
    let fifty: Vec<_> = (100..150).map(enter).collect();
    s.stream(2, &fifty);
    let crowd: Vec<_> = (100..200).map(|id| peer(id, (1, 1))).collect();
    s.audit(&crowd);
    assert_eq!(s.kinds(), []);
}

#[test]
fn a_revival_heard_before_the_revived_is_fine() {
    // 둘 다 (2, 1)에 쓰러져 있다가 마을로 옮겨졌는데, 본인들은 아직 모른다.
    let truth = [peer(2, (2, 1)), peer(3, (2, 1))];
    let mut s = Session::new();
    s.stream(2, &[enter(2), enter(3)]);
    s.stream(
        50,
        &[
            leave(&[3]),
            ServerMsg::Teleport {
                id: 2,
                x: 128,
                y: 128,
            },
        ],
    );
    s.stream(69, &[]);
    s.audit(&truth);
    assert_eq!(s.kinds(), []);
    s.stream(70, &[]);
    s.audit(&truth);
    assert_eq!(
        s.kinds(),
        [Violation::WrongPosition, Violation::HiddenPlayer]
    );
}

#[test]
fn stream_rules_are_checked_in_message_order() {
    let mut s = Session::new();
    s.stream(
        5,
        &[
            moves(&[2]),
            enter(2),
            enter(2),
            leave(&[2, 2]),
            moves(&[ME]),
        ],
    );
    s.stream(4, &[]);
    assert_eq!(
        s.kinds(),
        [
            Violation::UnknownMove,
            Violation::DuplicateEnter,
            Violation::UnknownLeave,
            Violation::SelfMove,
            Violation::TickBackwards,
        ]
    );
}

#[test]
fn welcome_must_come_first_and_once() {
    let frames: [&[ServerMsg]; 4] = [
        &[enter(2), welcome(), stats()],
        &[welcome(), stats(), welcome(), stats()],
        &[welcome(), enter(2), stats()],
        &[welcome()],
    ];
    for frame in frames {
        let mut found = Vec::new();
        View::new(&RULES, false).reliable(1, frame, &mut found);
        let kinds: Vec<_> = found.iter().map(|f| f.kind).collect();
        assert_eq!(kinds, [Violation::WelcomeOrder], "{frame:?}");
    }
}

#[test]
fn caps_are_checked_after_the_whole_frame() {
    let mut s = Session::new();
    let fifty: Vec<_> = (100..150).map(enter).collect();
    s.stream(2, &fifty);
    s.stream(3, &[enter(200), leave(&[100])]);
    assert_eq!(s.kinds(), []);
    s.stream(4, &[enter(201)]);
    assert_eq!(s.kinds(), [Violation::PlayerCap]);
}

#[test]
fn monsters_have_their_own_cap() {
    let mut s = Session::new();
    let monsters: Vec<_> = (100..164).map(monster).collect();
    s.stream(2, &monsters);
    assert_eq!(s.kinds(), []);
    s.stream(3, &[monster(300)]);
    assert_eq!(s.kinds(), [Violation::MonsterCap]);
}

#[test]
fn a_datagram_may_overtake_the_enter_it_depends_on() {
    let mut s = Session::new();
    s.datagram(5, &[2]);
    s.stream(5, &[enter(2)]);
    s.stream(6, &[]);
    assert_eq!(s.kinds(), []);
}

#[test]
fn a_datagram_may_arrive_after_the_leave() {
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(6, &[leave(&[2])]);
    s.datagram(5, &[2]);
    // 그 사이 다시 들어와도 마찬가지다.
    s.stream(8, &[enter(2)]);
    s.datagram(5, &[2]);
    assert_eq!(s.kinds(), []);
}

#[test]
fn a_datagram_for_a_never_visible_id_is_found_once_the_stream_catches_up() {
    let mut s = Session::new();
    s.datagram(5, &[2]);
    s.stream(5, &[]);
    assert_eq!(s.kinds(), []);
    s.stream(6, &[enter(2)]);
    assert_eq!(s.kinds(), [Violation::UnknownMove]);
}

#[test]
fn a_datagram_between_leave_and_enter_is_a_violation() {
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(5, &[leave(&[2])]);
    s.stream(9, &[enter(2)]);
    s.datagram(7, &[2]);
    assert_eq!(s.kinds(), [Violation::UnknownMove]);
}

#[test]
fn a_datagram_holds_exactly_one_moves_within_the_size_limit() {
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.view.datagram(100, 3, &[], &mut s.found);
    s.view
        .datagram(100, 3, &[ServerMsg::Pong { t: 0 }], &mut s.found);
    s.view.datagram(1101, 3, &[moves(&[2])], &mut s.found);
    assert_eq!(s.kinds(), [Violation::BadDatagram; 3]);
}

#[test]
fn a_fight_seen_from_start_to_end_has_no_findings() {
    let mut s = Session::new();
    s.stream(2, &[enter(2), monster(9), monster(10)]);
    s.stream(3, &[hit(ME, 9, 8, NORMAL, 85), stats()]);
    s.stream(4, &[hit(9, 2, 10, NORMAL, 86), hit(2, 9, 20, SKILL, 50)]);
    // 돌아가면서 체력을 채운다.
    s.stream(5, &[hit(9, 9, 28, HEAL, 100)]);
    // 보이지 않는 사람이 범위 안의 둘을 때리고 하나를 죽인다.
    s.stream(
        6,
        &[
            skill_fx(77),
            hit(77, 9, 60, SKILL, 0),
            hit(77, 10, 14, SKILL, 75),
            frozen(10),
            death(9),
            ServerMsg::Reward { exp: 11, gold: 0 },
            ServerMsg::LevelUp { id: 2, level: 2 },
            stats(),
        ],
    );
    // 보이지 않는 대상을 보이는 사람이 때린다. 다시 나온 몬스터는 새 번호다.
    s.stream(7, &[hit(2, 78, 5, NORMAL, 0), monster(11)]);
    assert_eq!(s.kinds(), []);
}

#[test]
fn combat_messages_come_in_a_fixed_order() {
    let mut s = Session::new();
    s.stream(2, &[enter(2), monster(9)]);
    s.stream(3, &[hit(2, 9, 5, NORMAL, 91), skill_fx(2)]);
    s.stream(4, &[stats(), hit(2, 9, 5, NORMAL, 82)]);
    s.stream(5, &[stats(), stats()]);
    assert_eq!(s.kinds(), [Violation::CombatOrder; 3]);
}

#[test]
fn combat_far_away_is_not_told() {
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(3, &[skill_fx(77)]);
    s.stream(4, &[hit(77, 78, 5, NORMAL, 50)]);
    s.stream(5, &[frozen(78)]);
    s.stream(6, &[ServerMsg::LevelUp { id: 77, level: 2 }]);
    assert_eq!(s.kinds(), [Violation::UnseenCombat; 4]);
}

#[test]
fn a_dead_monster_is_gone_without_a_leave() {
    let mut s = Session::new();
    s.stream(2, &[monster(9)]);
    s.stream(3, &[hit(ME, 9, 60, NORMAL, 0), death(9)]);
    assert_eq!(s.view.monster_at(9), None);
    assert_eq!(s.kinds(), []);
    s.stream(4, &[leave(&[9])]);
    s.stream(5, &[moves(&[9])]);
    s.stream(6, &[monster(9)]);
    assert_eq!(
        s.kinds(),
        [
            Violation::LeaveAfterDeath,
            Violation::HeldMove,
            Violation::DeadIdReused
        ]
    );
}

#[test]
fn a_datagram_sent_before_the_death_is_fine() {
    let mut s = Session::lossy();
    s.stream(2, &[monster(9)]);
    s.stream(5, &[hit(ME, 9, 60, NORMAL, 0), death(9)]);
    s.datagram(5, &[9]);
    assert_eq!(s.kinds(), []);
    s.datagram(6, &[9]);
    s.stream(7, &[]);
    assert_eq!(s.kinds(), [Violation::HeldMove]);
}

#[test]
fn deaths_match_the_hit_that_caused_them() {
    let mut s = Session::new();
    s.stream(2, &[enter(2), monster(9), monster(10)]);
    s.stream(3, &[death(9)]);
    s.stream(4, &[hit(ME, 10, 60, NORMAL, 0)]);
    assert_eq!(s.kinds(), [Violation::DeathMismatch; 2]);

    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(3, &[hit(9, 2, 90, NORMAL, 0), death(2)]);
    s.stream(4, &[death(77)]);
    s.stream(5, &[death(2)]);
    assert_eq!(s.kinds(), [Violation::UnknownDeath; 2]);
}

#[test]
fn a_dead_player_lies_still_until_the_teleport() {
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(3, &[hit(9, 2, 90, NORMAL, 0), death(2)]);
    // 멈춘 자리를 다시 알리는 것은 괜찮다.
    s.stream(5, &[move_to(2, 1, 1, 0)]);
    s.stream(33, &[ServerMsg::Teleport { id: 2, x: 9, y: 9 }]);
    s.stream(34, &[move_to(2, 10, 9, 3)]);
    s.stream(35, &[hit(9, 2, 9, NORMAL, 90), leave(&[2])]);
    assert_eq!(s.kinds(), []);

    s.stream(40, &[enter(2)]);
    s.stream(41, &[hit(9, 2, 90, NORMAL, 0), death(2)]);
    s.stream(42, &[move_to(2, 2, 1, 3)]);
    s.stream(43, &[hit(9, 2, 9, NORMAL, 0)]);
    assert_eq!(
        s.kinds(),
        [
            Violation::HeldMove,
            Violation::BadHit,
            Violation::DeathMismatch
        ]
    );
}

#[test]
fn a_step_after_revival_may_overtake_the_teleport() {
    let mut s = Session::lossy();
    s.stream(2, &[enter(2), enter(3)]);
    s.stream(
        3,
        &[
            hit(9, 2, 90, NORMAL, 0),
            hit(9, 3, 90, NORMAL, 0),
            death(2),
            death(3),
        ],
    );
    s.stream(8, &[move_to(2, 1, 1, 0), move_to(3, 1, 1, 0)]);
    let overtake = |s: &mut Session, id| {
        s.view
            .datagram(20, 34, &[move_to(id, 129, 128, 3)], &mut s.found);
    };
    overtake(&mut s, 2);
    overtake(&mut s, 3);
    let teleport = ServerMsg::Teleport {
        id: 2,
        x: 128,
        y: 128,
    };
    s.stream(33, &[teleport]);
    assert_eq!(s.kinds(), []);
    s.stream(35, &[]);
    assert_eq!(s.kinds(), [Violation::HeldMove], "3은 부활한 적이 없다");
    s.audit(&[peer(2, (129, 128))]);
    assert_eq!(s.found.len(), 1, "늦게 온 Teleport로 되돌아가지 않는다");
}

#[test]
fn frozen_monsters_do_not_walk() {
    let mut s = Session::new();
    s.stream(2, &[monster(9)]);
    s.stream(10, &[hit(ME, 9, 5, SKILL, 91), frozen(9), moves(&[9])]);
    s.stream(12, &[move_to(9, 2, 1, 0)]);
    s.stream(30, &[move_to(9, 3, 1, 3)]);
    assert_eq!(s.kinds(), []);
    s.stream(31, &[hit(ME, 9, 5, SKILL, 82), frozen(9)]);
    s.stream(50, &[move_to(9, 4, 1, 3)]);
    assert_eq!(s.kinds(), [Violation::HeldMove]);
}

#[test]
fn monsters_walk_at_their_own_speed_and_never_into_town() {
    let mut s = Session::new();
    s.stream(2, &[monster(9), monster(10)]);
    // 사이의 이동을 잃어버려도 6틱에 한 칸씩은 갈 수 있다.
    s.stream(3, &[move_to(9, 2, 1, 3)]);
    s.stream(15, &[move_to(9, 4, 1, 3)]);
    s.stream(21, &[move_to(9, 5, 1, 3)]);
    assert_eq!(s.kinds(), []);
    s.stream(26, &[move_to(9, 6, 1, 3)]);
    assert_eq!(s.kinds(), [Violation::ImpossibleMove]);

    let at_gate = |id, x| ServerMsg::EnterMonster {
        id,
        kind: INK_DROP,
        x,
        y: 128,
        dir: 0,
        hp_pct: 100,
    };
    let mut s = Session::new();
    s.stream(2, &[at_gate(9, 103), at_gate(10, 104)]);
    s.stream(9, &[move_to(9, 104, 128, 3)]);
    assert_eq!(s.kinds(), [Violation::MonsterInTown; 2]);
}

#[test]
fn hits_and_health_must_make_sense() {
    let one = |msg: ServerMsg| {
        let mut s = Session::new();
        s.stream(2, &[enter(2), monster(9)]);
        s.stream(3, &[msg]);
        s.kinds()
    };
    assert_eq!(one(hit(ME, 9, 0, NORMAL, 100)), [Violation::BadHit]);
    assert_eq!(one(hit(ME, 9, 5, 3, 91)), [Violation::BadHit]);
    assert_eq!(one(hit(2, ME, 5, NORMAL, 91)), [Violation::BadHit]);
    assert_eq!(one(hit(9, 2, 5, NORMAL, 101)), [Violation::BadHp]);
    assert_eq!(one(hit(ME, 9, 5, NORMAL, 50)), [Violation::BadHp]);

    // 다친 채로 나타나 남은 체력을 모르더라도 맞고 오를 수는 없다.
    let mut s = Session::new();
    let hurt = |id, hp_pct| ServerMsg::EnterMonster {
        id,
        kind: INK_DROP,
        x: 1,
        y: 1,
        dir: 0,
        hp_pct,
    };
    s.stream(2, &[hurt(9, 40)]);
    s.stream(3, &[hit(ME, 9, 5, NORMAL, 31)]);
    assert_eq!(s.kinds(), []);
    s.stream(4, &[hit(ME, 9, 5, NORMAL, 60)]);
    s.stream(5, &[hurt(10, 0)]);
    assert_eq!(s.kinds(), [Violation::BadHp; 2]);

    // 죽은 몬스터는 때리지 못한다.
    let mut s = Session::new();
    s.stream(2, &[enter(2), monster(9)]);
    s.stream(3, &[hit(ME, 9, 60, NORMAL, 0), death(9)]);
    s.stream(4, &[hit(9, 2, 9, NORMAL, 80)]);
    assert_eq!(s.kinds(), [Violation::BadHit]);
}

#[test]
fn people_enter_alive_or_marked_dead() {
    let with = |level, hp_pct, weapon, flags| ServerMsg::EnterPlayer {
        id: 2,
        x: 1,
        y: 1,
        dir: 0,
        job: 0,
        level,
        hp_pct,
        weapon,
        flags,
        name: "봇".into(),
    };
    let one = |msg| {
        let mut s = Session::new();
        s.stream(2, &[msg]);
        s.kinds()
    };
    assert_eq!(one(with(30, 0, 0, player_flag::DEAD)), []);
    assert_eq!(one(with(1, 0, 0, 0)), [Violation::BadHp]);
    assert_eq!(one(with(1, 50, 0, player_flag::DEAD)), [Violation::BadHp]);
    assert_eq!(one(with(31, 100, 0, 0)), [Violation::LostProgress]);
    assert_eq!(one(with(1, 100, 1, 0)), [Violation::NotYet]);
}

#[test]
fn later_stages_have_not_begun() {
    let mut s = Session::new();
    let boss = ServerMsg::EnterMonster {
        id: 9,
        kind: 10,
        x: 1,
        y: 1,
        dir: 0,
        hp_pct: 100,
    };
    s.stream(2, &[boss, ServerMsg::Inventory { items: Vec::new() }]);
    assert_eq!(s.kinds(), [Violation::NotYet; 2]);
}

#[test]
fn levels_of_others_only_go_up() {
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(3, &[ServerMsg::LevelUp { id: 2, level: 3 }]);
    assert_eq!(s.kinds(), []);
    s.stream(4, &[ServerMsg::LevelUp { id: 2, level: 3 }]);
    assert_eq!(s.kinds(), [Violation::LostProgress]);
}

#[test]
fn health_level_and_death_are_compared_with_the_truth() {
    let truth = |level, hp_pct, dead, since| Peer {
        vitals: Some(PeerVitals {
            level,
            hp_pct,
            dead,
            since,
        }),
        ..peer(2, (1, 1))
    };
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(50, &[]);
    s.audit(&[truth(1, 100, false, 30)]);
    // 방금 바뀐 것은 아직 오는 중일 수 있다.
    s.audit(&[truth(2, 50, false, 31)]);
    assert_eq!(s.kinds(), []);
    s.audit(&[truth(2, 100, false, 30)]);
    s.audit(&[truth(1, 50, false, 30)]);
    s.audit(&[truth(1, 0, true, 30)]);
    assert_eq!(s.kinds(), [Violation::WrongVitals; 3]);

    // 내가 먼저 소식을 들었을 수도 있다.
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(50, &[hit(9, 2, 5, NORMAL, 93)]);
    s.audit(&[truth(1, 100, false, 2)]);
    assert_eq!(s.kinds(), []);
}

#[test]
fn monsters_are_compared_with_what_other_bots_saw() {
    let mut s = Session::new();
    s.stream(2, &[monster(9), monster(10), monster(11), monster(12)]);
    s.view.publish(2, &s.sightings);
    s.sightings.stood(9, 20, (2, 1));
    s.sightings.had(10, 20, 0);
    s.sightings.had(11, 20, 40);
    s.stream(39, &[]);
    s.audit(&[]);
    assert_eq!(s.kinds(), [], "아직 오는 중일 수 있다");
    s.stream(40, &[]);
    s.audit(&[]);
    let mut kinds: Vec<_> = s.kinds().iter().map(|kind| *kind as usize).collect();
    kinds.sort_unstable();
    let expected = [
        Violation::WrongPosition,
        Violation::WrongVitals,
        Violation::GhostMonster,
    ];
    assert_eq!(kinds, expected.map(|kind| kind as usize));
}

#[test]
fn a_monster_others_are_watching_nearby_must_be_visible() {
    let mut s = Session::new();
    s.stream(2, &[monster(9)]);
    s.view.publish(2, &s.sightings);
    s.stream(12, &[]);
    s.audit(&[]);
    assert_eq!(s.sightings.watched(1).count(), 0, "방금 나타난 것");
    s.stream(50, &[]);
    s.audit(&[]);
    assert_eq!(s.kinds(), []);

    // 같은 것을 다른 봇의 눈으로 본다.
    let mut other = Session::new();
    other.sightings = s.sightings;
    let kinds_at = |other: &mut Session, tick, me| {
        other.stream(tick, &[]);
        let none = std::iter::empty();
        other
            .view
            .audit(me, none, &other.sightings, &mut other.found);
        std::mem::take(&mut other.found)
            .iter()
            .map(|f| f.kind)
            .collect::<Vec<_>>()
    };
    assert_eq!(kinds_at(&mut other, 51, (60, 1)), [], "멀다");
    let hidden = [Violation::HiddenMonster];
    assert_eq!(kinds_at(&mut other, 52, (9, 1)), hidden);
    assert_eq!(kinds_at(&mut other, 61, (9, 1)), [], "이제는 모른다");
}

#[test]
fn a_death_seen_by_many_is_counted_once() {
    let mut a = Session::new();
    let mut b = Session::new();
    for s in [&mut a, &mut b] {
        s.stream(2, &[monster(9)]);
        s.stream(3, &[hit(ME, 9, 60, NORMAL, 0), death(9)]);
    }
    let sightings = Sightings::new();
    assert_eq!(a.view.publish(3, &sightings), 1);
    assert_eq!(b.view.publish(3, &sightings), 0);
}
