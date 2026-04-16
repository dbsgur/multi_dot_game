use protocol::ServerMsg;
use protocol::hit_kind::NORMAL;

use super::*;
use crate::check::testing::*;
use crate::roster::{PeerDress, PeerLook, PeerVitals};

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
fn a_place_just_left_in_a_crowd_may_be_empty_until_the_next_count() {
    let crowd: Vec<_> = (100..200).map(|id| peer(id, (1, 1))).collect();
    let mut s = Session::new();
    s.stream(2, &(100..150).map(enter).collect::<Vec<_>>());
    // 둘이 나갔고 아직 아무도 그 자리에 오지 않았다.
    s.stream(50, &[leave(&[100]), leave(&[101])]);
    s.stream(59, &[]);
    s.audit(&crowd);
    assert_eq!(s.kinds(), []);
    // 목록을 다시 셌을 텐데도 비어 있으면 누군가가 보이지 않는 것이다.
    s.stream(60, &[]);
    s.audit(&crowd);
    assert_eq!(s.kinds(), [Violation::HiddenPlayer]);

    // 하나가 나갔는데 둘이 비었다.
    let mut s = Session::new();
    s.stream(2, &(100..149).map(enter).collect::<Vec<_>>());
    s.stream(50, &[leave(&[100])]);
    s.audit(&crowd);
    assert_eq!(s.kinds(), [Violation::HiddenPlayer]);
}

#[test]
fn nobody_near_disappears_without_a_word_unless_they_log_out() {
    // 다른 봇 2번이 아직 접속해 있다고 할 때.
    let left = |mut s: Session, msgs: &[ServerMsg]| {
        s.stream(20, msgs);
        s.audit(&[]);
        assert_eq!(s.kinds(), [], "아직 모른다");
        s.stream(80, &[]);
        s.audit(&[peer(2, (336, 119))]);
        s.kinds()
    };
    let beside = || {
        let mut s = Session::new();
        s.stream(2, &[walked((120, 128)), enter_at(2, (128, 128))]);
        s
    };
    let gone = [leave(&[2])];
    assert_eq!(left(beside(), &gone), [Violation::Vanished]);
    let told = [teleport(2, (336, 119)), leave(&[2])];
    assert_eq!(left(beside(), &told), [], "건너갔다고 알렸다");

    // 걸어서 나갈 만큼 멀거나, 이동이 사라질 수 있거나, 더 가까운 사람이 많다.
    let mut far = beside();
    far.stream(3, &[walked((97, 128))]);
    assert_eq!(left(far, &gone), []);
    let mut lossy = Session::lossy();
    lossy.stream(2, &[enter(2)]);
    assert_eq!(left(lossy, &gone), []);
    let mut crowded = beside();
    crowded.stream(3, &(100..149).map(enter).collect::<Vec<_>>());
    assert_eq!(left(crowded, &[leave(&[2]), enter(150)]), []);

    // 끊긴 사람은 명단에 없다. 번호가 다시 쓰일 만큼 지나면 잊는다.
    let mut s = beside();
    s.stream(20, &gone);
    s.stream(171, &[]);
    s.audit(&[]);
    s.audit(&[peer(2, (336, 119))]);
    assert_eq!(s.kinds(), []);
}

#[test]
fn the_fast_may_have_walked_farther_apart_before_the_news_comes() {
    let hidden = |step_ms| {
        let mut s = Session::new();
        s.stream(50, &[]);
        let far = Peer {
            step_ms,
            ..peer(3, (20, 1))
        };
        s.view.audit(
            ((1, 1), step_ms),
            [far].into_iter(),
            &s.sightings,
            &mut s.found,
        );
        s.kinds() == [Violation::HiddenPlayer]
    };
    assert!(hidden(300), "느리면 그대로 범위 안이다");
    assert!(!hidden(150), "방금까지 범위 밖이었을 수 있다");
}

#[test]
fn a_revival_heard_before_the_revived_is_fine() {
    // 둘 다 (2, 1)에 쓰러져 있다가 마을로 옮겨졌는데, 본인들은 아직 모른다.
    let truth = [peer(2, (2, 1)), peer(3, (2, 1))];
    let mut s = Session::new();
    s.stream(2, &[enter(2), enter(3)]);
    let fall = |id| hit(9, id, 90, NORMAL, 0);
    s.stream(20, &[fall(2), fall(3), death(2), death(3)]);
    let home = [2, 3].map(|id| teleport(id, (128, 128)));
    s.stream(50, &[&home[..], &[leave(&[3])]].concat());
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
fn health_level_weapon_and_death_are_compared_with_the_truth() {
    let truth = |level, hp_pct, dead, since| Peer {
        vitals: Some(PeerVitals {
            level,
            rebirths: 0,
            speed: 0,
            hp_pct,
            weapon: GLAIVE,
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
    let mut other_hand = truth(1, 100, false, 30);
    other_hand.vitals.as_mut().unwrap().weapon = 7;
    s.audit(&[other_hand]);
    let mut other_life = truth(1, 100, false, 30);
    other_life.vitals.as_mut().unwrap().rebirths = 1;
    s.audit(&[other_life]);
    let mut other_pace = truth(1, 100, false, 30);
    other_pace.vitals.as_mut().unwrap().speed = 1;
    s.audit(&[other_pace]);
    assert_eq!(s.kinds(), [Violation::WrongVitals; 6]);

    // 내가 먼저 소식을 들었을 수도 있다.
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(50, &[hit(9, 2, 5, NORMAL, 93)]);
    s.audit(&[truth(1, 100, false, 2)]);
    assert_eq!(s.kinds(), []);
}

#[test]
fn a_look_is_compared_with_what_its_owner_was_told() {
    let truth = |look, since| Peer {
        look: Some(PeerLook { look, since }),
        ..peer(2, (1, 1))
    };
    let elf = 0b001;
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(50, &[]);
    s.audit(&[truth(0, 0)]);
    // 방금 바뀐 것은 아직 오는 중일 수 있다.
    s.audit(&[truth(elf, 31)]);
    assert_eq!(s.kinds(), []);
    s.audit(&[truth(elf, 30)]);
    assert_eq!(s.kinds(), [Violation::BadLook], "알려 오지 않았다");

    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(40, &[ServerMsg::Look { id: 2, look: elf }]);
    s.stream(59, &[]);
    s.audit(&[truth(0, 0)]);
    assert_eq!(s.kinds(), [], "내가 먼저 소식을 들었을 수도 있다");
    s.stream(60, &[]);
    s.audit(&[truth(elf, 40)]);
    assert_eq!(s.kinds(), []);
    s.audit(&[truth(0, 0)]);
    assert_eq!(
        s.kinds(),
        [Violation::BadLook],
        "바뀌지 않았는데 바뀌어 보인다"
    );
}

#[test]
fn worn_gear_is_compared_with_what_its_owner_wears() {
    let truth = |worn, since| Peer {
        dress: Some(PeerDress { worn, since }),
        ..peer(2, (1, 1))
    };
    let robe = (55, 0);
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(50, &[]);
    s.audit(&[truth((0, 0), 0)]);
    // 방금 바뀐 것은 아직 오는 중일 수 있다.
    s.audit(&[truth(robe, 31)]);
    assert_eq!(s.kinds(), []);
    s.audit(&[truth(robe, 30)]);
    assert_eq!(s.kinds(), [Violation::WrongDress], "알려 오지 않았다");

    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    let dressed = ServerMsg::Gear {
        id: 2,
        armor: 55,
        accessory: 0,
    };
    s.stream(40, &[dressed]);
    s.stream(60, &[]);
    s.audit(&[truth(robe, 40)]);
    assert_eq!(s.kinds(), []);
    s.audit(&[truth((0, 0), 0)]);
    assert_eq!(
        s.kinds(),
        [Violation::WrongDress],
        "입지 않았는데 입어 보인다"
    );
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
        other.audit_at(me, &[]);
        std::mem::take(&mut other.found).kinds()
    };
    assert_eq!(kinds_at(&mut other, 51, (60, 1)), [], "멀다");
    let hidden = [Violation::HiddenMonster];
    assert_eq!(kinds_at(&mut other, 52, (9, 1)), hidden);
    assert_eq!(kinds_at(&mut other, 61, (9, 1)), [], "이제는 모른다");
}

#[test]
fn an_idle_monster_lives_in_its_own_land_and_off_the_roads() {
    // 먹물 토끼는 초급 사냥터에 산다. `me`에서 `ticks`틱 동안 `at`의 것을 보았다.
    let stood = |at: Pos, hp_pct, me, ticks: u32| {
        let mut s = Session::new();
        s.stream(2, &[monster_at(9, at, hp_pct)]);
        s.stream(2 + ticks, &[]);
        s.audit_at(me, &[]);
        s.kinds()
    };
    let me = (90, 60);
    assert_eq!(stood((100, 75), 100, me, 50), []);
    assert_eq!(stood((100, 70), 100, me, 50), [], "세 칸은 어슬렁거린다");
    let stray = [Violation::StrayMonster];
    assert_eq!(stood((100, 69), 100, me, 50), stray, "중급 사냥터");
    // 쫓거나 돌아가는 중일 수 있다.
    assert_eq!(stood((100, 69), 100, me, 49), []);
    assert_eq!(stood((100, 69), 90, me, 50), []);
    assert_eq!(stood((100, 69), 100, (92, 65), 50), []);
    let mut s = Session::new();
    s.stream(2, &[monster(9), enter(2)]);
    s.stream(60, &[]);
    s.audit_at((20, 1), &[]);
    assert_eq!(s.kinds(), [], "옆에 사람이 있다");

    // 몬스터만 보이고, 그 옆에서 맞고 있는 사람은 내 화면 밖이다.
    let beside = |them: Pos| {
        let mut s = Session::new();
        s.stream(2, &[monster_at(9, (100, 69), 100)]);
        s.stream(52, &[]);
        s.audit_at(me, &[peer(2, them)]);
        s.kinds()
    };
    assert_eq!(beside((101, 68)), []);
    assert_eq!(beside((108, 69)), []);
    assert_eq!(beside((109, 69)), stray, "멀리 있는 사람은 쫓지 않는다");
}

#[test]
fn a_death_seen_by_many_is_counted_once() {
    let mut a = Session::new();
    let mut b = Session::new();
    for s in [&mut a, &mut b] {
        s.stream(2, &[monster(9)]);
        s.stream(3, &[hit(ME, 9, 70, NORMAL, 0), death(9)]);
    }
    let sightings = Sightings::new();
    assert_eq!(a.view.publish(3, &sightings), 1);
    assert_eq!(b.view.publish(3, &sightings), 0);
}

#[test]
fn only_what_another_bot_really_told_counts_as_a_comparison() {
    let compare = |s: &mut Session, others: &[Peer]| {
        let others = others.iter().copied();
        let me = ((1, 1), STEP_MS);
        let compared = s.view.audit(me, others, &s.sightings, &mut s.found);
        (compared.people, compared.places, compared.monsters)
    };
    let mut s = Session::new();
    s.stream(2, &[enter(2), monster(9)]);
    s.view.publish(2, &s.sightings);
    s.stream(21, &[]);
    let near = [peer(2, (1, 1)), peer(3, (60, 1))];
    assert_eq!(compare(&mut s, &near), (1, 0, 0), "자리는 아직 모른다");
    s.stream(50, &[]);
    assert_eq!(compare(&mut s, &near), (1, 1, 0), "몬스터는 나만 보았다");
    assert_eq!(s.kinds(), []);

    // 그 몬스터가 다른 봇에게도 보이는지.
    let mut other = Session::new();
    other.sightings = s.sightings;
    other.stream(51, &[monster(9)]);
    assert_eq!(compare(&mut other, &[]), (0, 0, 1));
    assert_eq!(other.kinds(), []);
}
