//! 여럿이 때리는 보스의 체력이 누구에게 어떻게 보이는지.

use super::*;
use crate::rng::Rng;

/// 이 칸에서는 보스가 보이지만 `EAST`에 있는 사람은 보이지 않는다.
const WEST: (i16, i16) = (200, 236);
const EAST: (i16, i16) = (240, 236);

/// 체력만 다시 알리는 `Hit`.
fn summary(sim: &Sim) -> (u16, u16, u16, u8, u8) {
    let boss = boss(sim);
    (boss.id, boss.id, 0, hit_kind::HEAL, boss.hp_pct())
}

/// 체력을 `hp`로 맞추고 그것을 모두에게 알린다.
fn set_hp(sim: &mut Sim, hp: u32) {
    boss_mut(sim).hp = hp;
    sim.world.boss.hp_moved = true;
    sim.advance();
}

#[test]
fn only_those_who_see_the_attacker_see_the_blow() {
    let mut sim = arena();
    let [one, two] = ["가", "나"].map(|name| sim.join_as(name, KATANA, 30, EAST.0, EAST.1));
    let far = sim.join_as("다", KATANA, 30, WEST.0, WEST.1);
    for id in [one, two] {
        hit(&mut sim, id, 1);
    }
    sim.advance_by(6);
    let imugi = boss(&sim).id;
    assert_eq!(sim.sees(far), [imugi]);
    assert_eq!(sim.sees(one).len(), 2);

    let max = boss(&sim).max_hp;
    hit(&mut sim, one, 35 + max / 50);
    hit(&mut sim, two, 35 + max / 50);
    let last = summary(&sim);
    assert_eq!(last.4, 95);
    sim.advance();
    assert_eq!(hits(sim.last(far)), [last]);
    for id in [one, two] {
        let seen = hits(sim.last(id));
        let from: Vec<u16> = seen.iter().map(|hit| hit.0).collect();
        assert_eq!(from, [one, two, imugi]);
        assert_eq!(seen[2], last, "체력은 맞은 것들 뒤에 한 번 온다");
    }

    // 보이는 비율이 그대로면 멀리 있는 사람에게는 아무것도 가지 않는다.
    set_hp(&mut sim, max / 2 + 50);
    hit(&mut sim, one, 1);
    sim.advance();
    assert!(hits(sim.last(far)).is_empty());
    assert_eq!(hits(sim.last(two)).len(), 1);
}

#[test]
fn a_newcomer_and_a_blow_in_one_tick_are_told_once() {
    let mut sim = arena();
    let id = sim.join_as("가", KATANA, 1, EAST.0, EAST.1);
    let newcomer = sim.join_as("나", KATANA, 2, EAST.0, EAST.1);
    let far = sim.join_as("다", KATANA, 30, WEST.0, WEST.1);
    hit(&mut sim, id, 1);
    sim.advance_by(6);
    // 맞아서 52%가 되었다가, 새 사람의 몫이 늘면서 반올림되어 53%로 돌아온다.
    set_hp(&mut sim, 5325);
    assert_eq!(boss(&sim).hp_pct(), 53);
    hit(&mut sim, id, 1);
    assert_eq!(boss(&sim).hp_pct(), 52);
    let slot = slot_of(&sim, newcomer);
    sim.world.fight_boss(slot, KATANA);
    assert_eq!(boss(&sim).hp_pct(), 53);
    sim.advance();
    let last = summary(&sim);
    assert_eq!(hits(sim.last(far)), [last]);
    assert_eq!(hits(sim.last(id)).last(), Some(&last));
}

#[test]
fn everyone_sees_the_last_blow() {
    let mut sim = arena();
    let [one, two] = ["가", "나"].map(|name| sim.join_as(name, KATANA, 30, EAST.0, EAST.1));
    let far = sim.join_as("다", KATANA, 30, WEST.0, WEST.1);
    sim.advance_by(5);
    let target = boss(&sim).id;
    hit(&mut sim, one, 20_000);
    slay(&mut sim, two);
    sim.advance();
    for (id, count) in [(one, 2), (two, 2), (far, 1)] {
        let msgs = sim.last(id);
        let seen = hits(msgs);
        assert_eq!(seen.len(), count, "{seen:?}");
        let last = seen.last().unwrap();
        assert_eq!((last.0, last.1, last.4), (two, target, 0));
        assert!(msgs.contains(&ServerMsg::Death { id: target }));
        assert!(!sim.sees(id).contains(&target));
    }
}

#[test]
fn every_screen_agrees_with_the_boss_message() {
    let mut rng = Rng::new(7);
    let mut sim = arena();
    let ids: Vec<u16> = (0..30)
        .map(|i| {
            let level = 1 + rng.below(30) as u8;
            let id = sim.join_as(&format!("p{i}"), KATANA, level, EAST.0, EAST.1);
            sim.player(id).stats.def = 1000;
            id
        })
        .collect();
    // 접속하면서 받는 `Boss`는 들어오던 때의 체력이다.
    sim.advance();
    let (mut entered, mut unseen, mut compared) = (0, 0, 0);
    for _ in 0..3000 {
        for &id in &ids {
            match rng.below(120) {
                // 보스가 보이지 않는 곳, 보이지만 멀리 있는 곳, 싸우는 곳.
                0 => put(&mut sim, id, 180, 236),
                1 => put(&mut sim, id, WEST.0, WEST.1),
                2..5 => put(&mut sim, id, EAST.0, EAST.1),
                5..15 => hit(&mut sim, id, 35 + rng.below(400) as u32),
                _ => {}
            }
        }
        if boss(&sim).hp < 10_000 {
            let max = boss(&sim).max_hp;
            boss_mut(&mut sim).hp = max;
            sim.world.boss.hp_moved = true;
        }
        sim.advance();
        let imugi = boss(&sim).id;
        for &id in &ids {
            let msgs = sim.last(id);
            let own = |msg: &&ServerMsg| matches!(msg, ServerMsg::EnterMonster { id, .. } if *id == imugi);
            entered += msgs.iter().filter(own).count();
            let Some(seen) = sim.clients[&id].others.get(&imugi) else {
                continue;
            };
            assert_eq!(seen.hp_pct, boss(&sim).hp_pct());
            let blows = hits(msgs).into_iter().filter(|hit| hit.1 == imugi);
            let retold: Vec<bool> = blows.map(|hit| hit.0 == imugi).collect();
            let first = retold.iter().position(|&own| own);
            assert!(
                first.is_none_or(|at| at + 1 == retold.len()),
                "마지막에 하나만"
            );
            unseen += usize::from(hits(msgs) == [summary(&sim)]);
            for (_, _, hp, max_hp) in told(msgs) {
                let shown = u64::from(hp) * 100 / u64::from(max_hp);
                assert_eq!(u64::from(seen.hp_pct), shown);
                compared += 1;
            }
        }
    }
    assert!(
        entered > 300 && unseen > 300 && compared > 1000,
        "{entered} {unseen} {compared}"
    );
}
