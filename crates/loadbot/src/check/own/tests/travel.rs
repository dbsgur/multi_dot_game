//! 내가 청한 이동과 가 본 안전지대.

use super::*;

const WRONG: [Violation; 1] = [Violation::BadTravel];
/// 동양 나루터의 번호와 그 한가운데.
const EAST: u8 = 4;
const PIER: Pos = (336, 119);
/// 서양 성채의 번호.
const WEST: u8 = 5;

fn visited(zones: u8) -> ServerMsg {
    ServerMsg::Visited { zones }
}

fn refused(code: u8) -> ServerMsg {
    ServerMsg::Reject { code }
}

fn step(seq: u16, (x, y): Pos, ok: bool) -> ServerMsg {
    ServerMsg::StepAck { seq, x, y, ok }
}

/// 동양까지 가 본, `at`에 선 사람.
fn pilgrim(at: Pos) -> Me {
    let mut me = Me::at(at, Truth::new(1));
    me.own.visited = Visited(0b11);
    me
}

fn travel(me: &mut Me, zone: u8) {
    me.own.asked(&ClientMsg::Travel { zone });
}

/// `zone`으로 보내 달라고 한 다음 틱에 `msgs`가 왔을 때 나온 위반과 아직 답을 기다리는지.
fn told(me: &mut Me, zone: u8, msgs: &[ServerMsg]) -> (Vec<Violation>, bool) {
    travel(me, zone);
    me.next(1, msgs);
    let kinds = me.found.drain().map(|found| found.kind).collect();
    (kinds, me.own.is_waiting())
}

#[test]
fn a_known_town_is_reached_near_its_middle() {
    let land = |at| told(&mut pilgrim(TOWN), EAST, &[teleport(ME, at)]);
    assert_eq!(land(PIER), (vec![], false));
    assert_eq!(land((344, 127)), (vec![], false));
    let wrong = (WRONG.to_vec(), false);
    assert_eq!(land((345, 119)), wrong, "아홉 칸");
    assert_eq!(land((-80, 119)).0, [WRONG[0], Violation::BadVisited]);
    let mut me = pilgrim(TOWN);
    assert_eq!(told(&mut me, EAST, &[]), (vec![], true), "아직이다");
    me.next(1, &[teleport(ME, PIER)]);
    assert_eq!((me.kinds(), me.own.is_waiting()), (vec![], false));
}

#[test]
fn each_refusal_must_give_the_first_reason_and_nobody_goes_anyway() {
    let rested = || {
        let mut me = pilgrim(TOWN);
        me.next(40, &[]);
        me
    };
    let tired = || {
        let mut me = rested();
        assert_eq!(told(&mut me, EAST, &[teleport(ME, PIER)]).0, []);
        me
    };
    let cases = [
        (pilgrim(FIELD), EAST, reject::OUT_OF_RANGE),
        (rested(), WEST, reject::NOT_FOUND),
        (rested(), 1, reject::NOT_FOUND),
        (rested(), 99, reject::NOT_FOUND),
        (rested(), 0, reject::OUT_OF_RANGE),
        (tired(), 0, reject::COOLDOWN),
        (tired(), WEST, reject::NOT_FOUND),
    ];
    for (mut me, zone, code) in cases {
        assert_eq!(told(&mut me, zone, &[refused(code)]), (vec![], false));
        let codes = [reject::OUT_OF_RANGE, reject::NOT_FOUND, reject::COOLDOWN];
        for wrong in codes.into_iter().filter(|&wrong| wrong != code) {
            let found = told(&mut me, zone, &[refused(wrong)]);
            assert_eq!(found, (WRONG.to_vec(), false), "{code}이어야 할 {wrong}");
        }
        let (kinds, waits) = told(&mut me, zone, &[teleport(ME, (128, 128))]);
        assert_eq!((kinds, waits), (WRONG.to_vec(), false), "그래도 보냄");
    }
    let could = told(&mut rested(), EAST, &[refused(reject::NOT_FOUND)]);
    assert_eq!(could, (WRONG.to_vec(), false), "가 본 곳인데 거절");
}

#[test]
fn three_seconds_must_pass_between_two_journeys() {
    let back_after = |ticks: u32, msgs: &[ServerMsg]| {
        let mut me = pilgrim(TOWN);
        assert_eq!(told(&mut me, EAST, &[teleport(ME, PIER)]).0, []);
        me.next(ticks - 1, &[]);
        told(&mut me, 0, msgs).0
    };
    let (home, tired) = ([teleport(ME, TOWN)], [refused(reject::COOLDOWN)]);
    assert_eq!(
        (back_after(30, &home), back_after(29, &tired)),
        (vec![], vec![])
    );
    assert_eq!(back_after(29, &home), WRONG);
    assert_eq!(back_after(30, &tired), WRONG);
}

#[test]
fn of_two_wishes_in_one_tick_only_the_first_comes_true() {
    let twice = |second, more: &[ServerMsg]| {
        let mut me = pilgrim(TOWN);
        travel(&mut me, EAST);
        let mut msgs = more.to_vec();
        msgs.push(teleport(ME, PIER));
        told(&mut me, second, &msgs)
    };
    assert_eq!(twice(0, &[refused(reject::COOLDOWN)]), (vec![], false));
    let here = refused(reject::OUT_OF_RANGE);
    assert_eq!(twice(EAST, &[here]), (vec![], false), "이미 거기다");
    assert_eq!(twice(0, &[]), (vec![], true), "둘째의 답이 아직이다");
}

#[test]
fn steps_waiting_in_line_are_refused_before_one_leaves() {
    let leave = |msgs: &[ServerMsg]| {
        let mut me = pilgrim(TOWN);
        for seq in 1..=2 {
            me.own.asked(&ClientMsg::Step { seq, dir: 0 });
        }
        travel(&mut me, EAST);
        me.own.asked(&ClientMsg::Step { seq: 3, dir: 0 });
        me.next(1, &[msgs, &[teleport(ME, PIER)]].concat());
        me.kinds()
    };
    let both = [1, 2].map(|seq| step(seq, TOWN, false));
    assert_eq!(leave(&both), [], "셋째는 옮긴 뒤에 닿았다");
    assert_eq!(leave(&both[..1]), WRONG);
    let walked = [step(1, TOWN, false), step(2, (336, 120), true)];
    assert_eq!(leave(&walked), WRONG, "옮긴 틱에 걸음");
}

#[test]
fn a_town_is_told_once_when_one_first_sets_foot_in_it() {
    // 동양 나루터의 왼쪽 문 앞.
    let enter = |news: &[ServerMsg]| {
        let mut me = Me::at((303, 119), Truth::new(1));
        me.next(1, &[&[step(1, (304, 119), true)], news].concat());
        me
    };
    let wrong = [Violation::BadVisited];
    let mut me = enter(&[visited(0b11)]);
    assert_eq!(me.kinds(), []);
    me.next(1, &[step(2, (305, 119), true)]);
    assert_eq!(me.kinds(), []);
    me.next(1, &[step(3, (306, 119), true), visited(0b11)]);
    assert_eq!(me.kinds(), wrong, "두 번");

    let mut me = enter(&[]);
    assert_eq!(me.kinds(), wrong, "알리지 않음");
    me.next(1, &[step(2, (305, 119), true)]);
    assert_eq!(me.kinds(), wrong, "한 번만 찾는다");
    for zones in [0b101, 0b10, 0b111, 1] {
        assert_eq!(enter(&[visited(zones)]).kinds(), wrong, "{zones:#b}");
    }
    let mut me = Me::at(TOWN, Truth::new(1));
    me.next(1, &[step(1, (128, 129), true), visited(0b11)]);
    assert_eq!(me.kinds(), wrong, "가지 않은 곳");
}

#[test]
fn the_first_town_and_where_one_arrives_are_known_and_nothing_unknown_is() {
    let greeted = |at, zones| {
        let mut own = Own::new(&RULES);
        let mut out = Findings::default();
        let truth = Truth::new(1);
        let greeting = [
            welcome(at),
            truth.stats(),
            truth.list(),
            ServerMsg::Focus {
                counts: vec![0; 9],
                band: 0,
            },
            truth.boons.msg(),
            ServerMsg::Blocked { names: Vec::new() },
            visited(zones),
        ];
        own.frame(1, &greeting, &View::new(&RULES, false), &mut out);
        out.kinds()
    };
    for (at, zones) in [(TOWN, 1), (TOWN, 0b11111), (FIELD, 1), (PIER, 0b11)] {
        assert_eq!(greeted(at, zones), [], "{at:?} {zones:#b}");
    }
    for (at, zones) in [(TOWN, 0), (TOWN, 0b10), (TOWN, 0b100001), (PIER, 1)] {
        let found = greeted(at, zones);
        assert_eq!(found, [Violation::BadVisited], "{at:?} {zones:#b}");
    }
}

#[test]
fn the_dead_go_nowhere() {
    let mut me = pilgrim(FIELD);
    travel(&mut me, EAST);
    let fatal = hit(8, ME, 99, NORMAL, 0);
    me.then(1, &[fatal, death(ME)], |t| t.hp = 0);
    assert!(!me.own.is_waiting(), "답이 오지 않는다");
    travel(&mut me, EAST);
    assert!(!me.own.is_waiting());
    assert_eq!(me.kinds(), []);
    me.next(1, &[refused(reject::OUT_OF_RANGE)]);
    assert_eq!(me.kinds(), [Violation::UnexpectedReject]);
}

#[tokio::test(start_paused = true)]
async fn a_journey_without_an_answer_is_given_up() {
    let mut me = pilgrim(TOWN);
    travel(&mut me, EAST);
    assert_eq!(me.own.give_up_waiting(Instant::now()), None);
    tokio::time::advance(std::time::Duration::from_secs(1)).await;
    assert!(me.own.give_up_waiting(Instant::now()).is_some());
    assert!(!me.own.is_waiting());
}
