use protocol::hit_kind::{NORMAL, SKILL};

use super::*;
use crate::check::testing::*;
use crate::map::Coord;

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

#[test]
fn walking_is_step_by_step() {
    let mut s = Session::new();
    s.stream(10, &[enter(2), enter(3)]);
    // 데이터그램 몇 개를 잃어버려 여러 칸을 건너뛴 것은 괜찮다.
    s.stream(11, &[move_to(2, 2, 1, 3)]);
    s.stream(41, &[move_to(2, 12, 1, 3)]);
    // 늦게 온 옛 이동은 자리를 바꾸지 않는다.
    s.datagram(12, move_to(2, 2, 2, 0));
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

/// 늘 다음 걸음이 줄 서 있는 사람이 `ticks`틱 동안 서버의 규칙대로 `pace`ms마다 걸었다.
/// `idle`이 참인 틱에는 걸음이 늦게 와 쉬었다가 나중에 몰아 걷는다. 걸은 칸 수도 돌려준다.
fn stroll(told: u16, pace: i64, ticks: u32, idle: fn(u32) -> bool) -> (u32, Vec<Violation>) {
    let mut s = Session::new();
    s.stream(1, &[with_past(2, 1, 4, told)]);
    let (mut ready_at, mut steps) = (0, 0);
    let most = if pace < 100 { 2 } else { 1 };
    for tick in 2..2 + ticks {
        let now = i64::from(tick) * 100;
        let before = steps;
        while steps < before + most && now >= ready_at && !idle(tick) {
            ready_at = ready_at.max(now - 300) + pace;
            steps += 1;
        }
        if steps > before {
            s.stream(tick, &[move_to(2, 1 + steps as Coord, 1, 3)]);
        }
    }
    (steps, s.kinds())
}

#[test]
fn everyone_walks_at_the_speed_their_rebirths_gave_them() {
    let never = |_| false;
    for (pace, steps) in [(300, 200), (200, 300), (150, 400), (100, 600), (75, 800)] {
        let (walked, found) = stroll(pace, pace.into(), 600, never);
        assert!(
            (steps..=steps + 4).contains(&walked),
            "{pace}ms, {walked}칸"
        );
        assert_eq!(found, [], "{pace}ms");
        // 걸음이 늦게 와서 몰아 걸어도 된다.
        let late = |tick: u32| tick % 23 < 5 || tick % 7 == 0;
        assert_eq!(stroll(pace, pace.into(), 600, late).1, [], "{pace}ms");
        let (_, found) = stroll(pace, i64::from(pace) * 9 / 10, 600, never);
        assert!(found.contains(&Violation::ImpossibleMove), "{pace}ms");
    }
}

#[test]
fn nobody_takes_two_steps_in_a_tick_however_quick() {
    let mut s = Session::new();
    s.stream(2, &[with_past(2, 1, 2, 150)]);
    s.stream(9, &[move_to(2, 2, 1, 3)]);
    s.stream(10, &[move_to(2, 3, 1, 3)]);
    assert_eq!(s.kinds(), [], "늦은 걸음은 한 틱에 한 칸씩 온다");
    s.stream(20, &[move_to(2, 4, 1, 3)]);
    s.stream(21, &[move_to(2, 6, 1, 3)]);
    assert_eq!(s.kinds(), [Violation::ImpossibleMove]);
}

#[test]
fn only_the_quickest_take_two_steps_in_a_tick_and_never_three() {
    let mut s = Session::new();
    s.stream(2, &[with_past(2, 1, 4, 75)]);
    s.stream(9, &[move_to(2, 2, 1, 3)]);
    s.stream(10, &[move_to(2, 4, 1, 3)]);
    s.stream(11, &[move_to(2, 6, 1, 3)]);
    assert_eq!(s.kinds(), [], "늦은 걸음은 한 틱에 두 칸씩 온다");
    s.stream(20, &[move_to(2, 7, 1, 3)]);
    s.stream(21, &[move_to(2, 10, 1, 3)]);
    assert_eq!(s.kinds(), [Violation::ImpossibleMove]);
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
    s.datagram(5, moves(&[2]));
    s.stream(5, &[enter(2)]);
    s.stream(6, &[]);
    assert_eq!(s.kinds(), []);
}

#[test]
fn a_datagram_may_arrive_after_the_leave() {
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(6, &[leave(&[2])]);
    s.datagram(5, moves(&[2]));
    // 그 사이 다시 들어와도 마찬가지다.
    s.stream(8, &[enter(2)]);
    s.datagram(5, moves(&[2]));
    assert_eq!(s.kinds(), []);
}

#[test]
fn a_datagram_for_a_never_visible_id_is_found_once_the_stream_catches_up() {
    let mut s = Session::new();
    s.datagram(5, moves(&[2]));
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
    s.datagram(7, moves(&[2]));
    assert_eq!(s.kinds(), [Violation::UnknownMove]);
}

#[test]
fn a_datagram_holds_exactly_one_moves_within_the_size_limit() {
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.view.datagram(100, 3, &[], &mut s.found);
    s.datagram(3, ServerMsg::Pong { t: 0 });
    s.view.datagram(1101, 3, &[moves(&[2])], &mut s.found);
    assert_eq!(s.kinds(), [Violation::BadDatagram; 3]);
}

#[test]
fn a_dead_monster_is_gone_without_a_leave() {
    let mut s = Session::new();
    s.stream(2, &[monster(9)]);
    s.stream(3, &[hit(ME, 9, 70, NORMAL, 0), death(9)]);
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
    s.stream(5, &[hit(ME, 9, 70, NORMAL, 0), death(9)]);
    s.datagram(5, moves(&[9]));
    assert_eq!(s.kinds(), []);
    s.datagram(6, moves(&[9]));
    s.stream(7, &[]);
    assert_eq!(s.kinds(), [Violation::HeldMove]);
}

#[test]
fn a_dead_player_lies_still_until_revived_in_town() {
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(3, &[hit(9, 2, 90, NORMAL, 0), death(2)]);
    // 멈춘 자리를 다시 알리는 것은 괜찮다.
    s.stream(5, &[move_to(2, 1, 1, 0)]);
    s.stream(33, &[teleport(2, (120, 130))]);
    s.stream(34, &[move_to(2, 121, 130, 3)]);
    s.stream(35, &[hit(9, 2, 9, NORMAL, 90), leave(&[2])]);
    assert_eq!(s.kinds(), []);

    s.stream(40, &[enter(2)]);
    s.stream(41, &[hit(9, 2, 90, NORMAL, 0), death(2)]);
    s.stream(42, &[move_to(2, 2, 1, 3)]);
    s.stream(43, &[hit(9, 2, 9, NORMAL, 0)]);
    s.stream(73, &[teleport(2, (90, 90))]);
    assert_eq!(
        s.kinds(),
        [
            Violation::HeldMove,
            Violation::BadHit,
            Violation::DeathMismatch,
            Violation::BadLeap,
        ]
    );
}

#[test]
fn the_fallen_wake_in_the_middle_of_the_home_of_that_land() {
    let wake = |fell: Pos, at| {
        let mut s = Session::new();
        s.stream(2, &[enter_at(2, fell)]);
        s.stream(3, &[hit(9, 2, 90, NORMAL, 0), death(2)]);
        s.stream(33, &[teleport(2, at)]);
        s.kinds()
    };
    assert_eq!(wake((90, 90), (136, 120)), []);
    assert_eq!(wake((-100, 300), (-80, 119)), [], "서쪽");
    let wrong = [Violation::BadLeap];
    assert_eq!(wake((90, 90), (137, 128)), wrong, "아홉 칸");
    assert_eq!(wake((90, 90), (-80, 119)), wrong);
    assert_eq!(wake((-100, 300), (128, 128)), wrong);
}

#[test]
fn people_cross_only_from_town_to_the_middle_of_another() {
    let cross = |mut s: Session, from: Pos, at| {
        s.stream(2, &[enter_at(2, from)]);
        s.stream(9, &[teleport(2, at)]);
        s.kinds()
    };
    let wrong = [Violation::BadLeap];
    assert_eq!(cross(Session::new(), (110, 110), (336, 119)), []);
    assert_eq!(cross(Session::new(), (110, 110), (346, 119)), wrong);
    assert_eq!(cross(Session::new(), (103, 128), (336, 119)), wrong);
    let lossy = cross(Session::lossy(), (103, 128), (336, 119));
    assert_eq!(lossy, [], "이미 마을에 들어섰을 수 있다");
}

#[test]
fn the_living_leap_only_with_a_dash() {
    // 5는 언월도의 한 바퀴 베기, 4는 뛰어들기.
    let leap = |skill| {
        let mut s = Session::new();
        s.stream(2, &[at_level(2, 30), monster(9)]);
        let struck = hit(2, 9, 5, SKILL, 92);
        s.stream(3, &[skill_fx(2, skill), teleport(2, (5, 1)), struck]);
        s.stream(6, &[move_to(2, 6, 1, 3)]);
        s.kinds()
    };
    assert_eq!(leap(4), []);
    assert_eq!(leap(5), [Violation::BadLeap]);
}

#[test]
fn the_living_stride_only_straight_and_as_far_as_the_move_goes() {
    // 82는 언월도의 이동 스킬. (1, 1)에서 네 칸까지 곧게 간다.
    let stride = |skill, to: Pos| {
        let mut s = Session::new();
        s.stream(2, &[at_level(2, 30)]);
        s.stream(3, &[skill_fx(2, skill), teleport(2, to)]);
        s.stream(4, &[move_to(2, to.0, to.1, 3)]);
        s.kinds()
    };
    assert_eq!(stride(82, (5, 1)), []);
    assert_eq!(stride(82, (1, 3)), []);
    let wrong = [Violation::BadLeap];
    assert_eq!(stride(82, (6, 1)), wrong, "다섯 칸");
    assert_eq!(stride(82, (3, 3)), wrong, "비스듬히");
    assert_eq!(stride(3, (5, 1)), wrong, "옮기지 않는 스킬");
}

#[test]
fn a_step_after_revival_may_overtake_the_teleport() {
    let mut s = Session::lossy();
    s.stream(2, &[enter(2), enter(3)]);
    let fall = |id| hit(9, id, 90, NORMAL, 0);
    s.stream(3, &[fall(2), fall(3), death(2), death(3)]);
    s.stream(8, &[move_to(2, 1, 1, 0), move_to(3, 1, 1, 0)]);
    s.datagram(34, move_to(2, 129, 128, 3));
    s.datagram(34, move_to(3, 129, 128, 3));
    s.stream(33, &[teleport(2, (128, 128))]);
    assert_eq!(s.kinds(), []);
    s.stream(35, &[]);
    assert_eq!(s.kinds(), [Violation::HeldMove], "3은 부활한 적이 없다");
    s.audit(&[peer(2, (129, 128))]);
    assert_eq!(s.kinds().len(), 1, "늦게 온 Teleport로 되돌아가지 않는다");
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

    let mut s = Session::new();
    s.stream(
        2,
        &[
            monster_at(9, (103, 128), 100),
            monster_at(10, (104, 128), 100),
        ],
    );
    s.stream(9, &[move_to(9, 104, 128, 3)]);
    assert_eq!(s.kinds(), [Violation::MonsterInTown; 2]);
}

#[test]
fn people_enter_alive_or_marked_dead_with_a_weapon_they_can_hold() {
    let dressed = |level, hp_pct, weapon, flags, look| ServerMsg::EnterPlayer {
        id: 2,
        x: 1,
        y: 1,
        dir: 0,
        level,
        hp_pct,
        weapon,
        weapon_plus: 0,
        armor: 0,
        accessory: 0,
        flags,
        rebirths: 0,
        step_ms: 300,
        look,
        name: "봇".into(),
    };
    let with = |level, hp_pct, weapon, flags| dressed(level, hp_pct, weapon, flags, 0);
    let one = |msg| {
        let mut s = Session::new();
        s.stream(2, &[msg]);
        s.kinds()
    };
    // 3은 11레벨부터 드는 언월도, 55는 갑옷.
    assert_eq!(one(with(30, 0, GLAIVE, player_flag::DEAD)), []);
    assert_eq!(one(with(1, 0, GLAIVE, 0)), [Violation::BadHp]);
    let dead = player_flag::DEAD;
    assert_eq!(one(with(1, 50, GLAIVE, dead)), [Violation::BadHp]);
    assert_eq!(one(with(31, 100, GLAIVE, 0)), [Violation::LostProgress]);
    assert_eq!(one(with(11, 100, 3, 0)), []);
    assert_eq!(one(with(10, 100, 3, 0)), [Violation::UnknownKind]);
    assert_eq!(one(with(30, 100, 55, 0)), [Violation::UnknownKind]);
    // 엘프 여자는 있고, 넷째 인종은 없다.
    assert_eq!(one(dressed(1, 100, GLAIVE, 0, 0b101)), []);
    assert_eq!(one(dressed(1, 100, GLAIVE, 0, 0b011)), [Violation::BadLook]);
    assert_eq!(
        one(dressed(1, 100, GLAIVE, 0, 1 << 18)),
        [Violation::BadLook]
    );
}

#[test]
fn strangers_do_not_speak_and_nobody_borrows_a_name() {
    let say = |id, name: &str| ServerMsg::Chat {
        channel: channel::SAY,
        id,
        name: name.into(),
        text: "안녕하세요".into(),
    };
    let mut s = Session::new();
    s.stream(2, &[enter(2), monster(9)]);
    s.stream(3, &[say(2, "봇"), say(ME, "나")]);
    assert_eq!(s.kinds(), []);
    s.stream(4, &[say(2, "남"), say(3, "봇"), say(9, "봇")]);
    assert_eq!(s.kinds(), [Violation::BadChat; 3]);
}
