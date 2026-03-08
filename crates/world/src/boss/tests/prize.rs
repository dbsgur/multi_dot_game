//! 보스를 잡은 보상.

use super::*;
use crate::loot::pick_grade;

const TOO_SHORT: &str = "30초 이상 함께 싸우면 보상을 받습니다";

/// `id`가 여러 구간에 걸쳐 `points`점을 얻게 한다.
fn earn(sim: &mut Sim, id: u16, points: u8) {
    let (now, player) = (sim.world.tick, sim.player(id));
    let (name, level) = (name_key(&player.name), player.level);
    for window in 0..points {
        let fighters = &mut sim.world.boss.fighters;
        fighters.fought(name.clone(), (level, 100), now, u32::from(window), 6);
    }
}

/// 받은 `Reward`마다 (경험치, 골드).
fn rewards(msgs: &[ServerMsg]) -> Vec<(u32, u32)> {
    let rewards = msgs.iter().filter_map(|msg| match *msg {
        ServerMsg::Reward { exp, gold, help } => {
            assert!(!help);
            Some((exp, gold))
        }
        _ => None,
    });
    rewards.collect()
}

/// 받은 장비마다 (단계, 등급).
fn loot(msgs: &[ServerMsg]) -> Vec<(u8, u8)> {
    let items = msgs.iter().filter_map(|msg| match *msg {
        ServerMsg::Loot { item, .. } => GameData::load().item(item),
        _ => None,
    });
    items.map(|item| (item.tier, item.grade)).collect()
}

#[test]
fn everyone_with_thirty_seconds_is_paid_however_little_they_hurt_it() {
    let mut sim = arena();
    let killer = sim.join_as("가", KATANA, 20, 227, 236);
    let healer = sim.join_as("나", KATANA, 20, 226, 236);
    let dead = sim.join_as("다", KATANA, 20, 225, 236);
    let away = sim.join_as("라", KATANA, 20, 128, 128);
    let short = sim.join_as("마", KATANA, 20, 224, 236);
    let watcher = sim.join_as("바", KATANA, 20, 223, 236);
    let gone = sim.join_as("사", KATANA, 20, 222, 236);
    for id in [healer, dead, away, gone] {
        earn(&mut sim, id, 6);
    }
    earn(&mut sim, killer, 5);
    earn(&mut sim, short, 4);
    sim.player(dead).hp = 0;
    sim.player(dead).revive_at = Some(u32::MAX);
    sim.leave(gone);

    // 잡은 사람은 마지막 한 대로 여섯 점을 채운다.
    slay(&mut sim, killer);
    sim.advance();
    let expected = [(20 * 400 / 4, 2000)];
    for id in [killer, healer, dead, away] {
        assert_eq!(rewards(sim.last(id)), expected);
        assert_eq!(loot(sim.last(id)).len(), 1);
        assert!(notices(sim.last(id), channel::SYSTEM).is_empty());
    }
    assert_eq!(rewards(sim.last(short)), []);
    assert!(loot(sim.last(short)).is_empty());
    assert_eq!(notices(sim.last(short), channel::SYSTEM), [TOO_SHORT]);
    assert_eq!(rewards(sim.last(watcher)), []);
    assert!(notices(sim.last(watcher), channel::SYSTEM).is_empty());

    // 다음 보스는 점수를 이어받지 않는다.
    summon(&mut sim);
    assert_eq!(sim.world.boss.fighters.points("가"), None);
}

#[test]
fn a_reused_name_gets_nothing_for_what_the_last_owner_did() {
    let mut sim = arena();
    let gone = sim.join_as("Gildong", KATANA, 30, EDGE.0, EDGE.1);
    let killer = sim.join_as("가", KATANA, 20, 227, 236);
    for id in [gone, killer] {
        hit(&mut sim, id, 1035);
        earn(&mut sim, id, 6);
    }
    let health = (boss(&sim).hp, boss(&sim).max_hp);
    sim.leave(gone);
    sim.world.forget_withdrawn("gildong");
    let points = |sim: &Sim, name| sim.world.boss.fighters.points(name);
    assert_eq!(points(&sim, "gildong"), None);
    assert_eq!(points(&sim, "가"), Some(6), "남의 점수는 그대로다");
    assert_eq!((boss(&sim).hp, boss(&sim).max_hp), health);

    let heir = sim.join_as("GILDONG", KATANA, 20, 100, 100);
    let msgs = sim.tick(heir);
    assert!(
        !msgs
            .iter()
            .any(|m| matches!(m, ServerMsg::BossPoints { .. }))
    );
    slay(&mut sim, killer);
    let msgs = sim.tick(heir);
    assert_eq!(rewards(&msgs), []);
    assert!(loot(&msgs).is_empty());
    assert!(notices(&msgs, channel::SYSTEM).is_empty(), "싸운 적이 없다");
    assert_eq!(rewards(sim.last(killer)).len(), 1);
}

/// `level`인 사람이 보스를 잡고 받은 것과 그 뒤의 (레벨, 경험치, 골드).
fn prize_of(level: u8) -> (Vec<ServerMsg>, (u8, u32, u32)) {
    let mut sim = arena();
    let id = sim.join_as("가", KATANA, level, 227, 236);
    earn(&mut sim, id, 6);
    slay(&mut sim, id);
    let msgs = sim.tick(id);
    let player = sim.player(id);
    (msgs, (player.level, player.exp, player.gold))
}

#[test]
fn the_prize_grows_with_my_level() {
    for (level, exp, tier) in [
        (4, 95, 1),
        (5, 125, 1),
        (6, 180, 2),
        (15, 1125, 2),
        (16, 1280, 3),
        (29, 4205, 3),
    ] {
        let (msgs, after) = prize_of(level);
        let gold = 100 * u32::from(level);
        assert_eq!(rewards(&msgs), [(exp, gold)], "{level}레벨");
        assert_eq!(after, (level, exp, gold));
        assert_eq!(loot(&msgs)[0].0, tier, "{level}레벨");
    }
    // 1레벨은 최소 95를 받아 2레벨이 되고 75가 남는다.
    let (msgs, after) = prize_of(1);
    assert_eq!((rewards(&msgs), after), (vec![(95, 100)], (2, 75, 100)));
    assert!(msgs.iter().any(|m| matches!(m, ServerMsg::LevelUp { .. })));
}

#[test]
fn the_highest_level_still_gets_gold_and_gear() {
    let (msgs, after) = prize_of(30);
    assert_eq!(rewards(&msgs), [(0, 3000)]);
    assert_eq!(after, (30, 0, 3000));
    assert_eq!(loot(&msgs)[0].0, 3);
}

#[test]
fn grades_come_as_often_as_the_table_says() {
    let chances = GameData::load().boss.reward_grade_chance;
    let mut counts = [0; 3];
    for roll in 0..10_000 {
        let grade = pick_grade(chances, 1.0, (f64::from(roll) + 0.5) / 10_000.0);
        counts[usize::from(grade.expect("언제나 하나를 준다"))] += 1;
    }
    assert_eq!(counts, [5500, 3500, 1000]);
}

#[test]
fn the_kill_is_not_shared_by_damage() {
    let mut sim = arena();
    let id = sim.join_as("가", KATANA, 20, 227, 236);
    hit(&mut sim, id, 9000);
    slay(&mut sim, id);
    let msgs = sim.tick(id);
    assert_eq!(rewards(&msgs), []);
    assert_eq!(notices(&msgs, channel::SYSTEM), [TOO_SHORT]);
}
