//! 보스가 맞고, 쫓고, 때리고, 내려친다.

use super::*;

/// 지팡이의 범위 스킬.
const FIREBALL: u8 = 41;
const SLAM_EVERY: u32 = 80;
const WARNING: u32 = 15;

/// 그 틱에 표시된 내려치기 (x, y, 넓이, ms).
fn slams(msgs: &[ServerMsg]) -> Vec<(i16, i16, u8, u16)> {
    let slams = msgs.iter().filter_map(|msg| match *msg {
        ServerMsg::Slam { x, y, radius, ms } => Some((x, y, radius, ms)),
        _ => None,
    });
    slams.collect()
}

/// `id`가 맞은 피해들. 저절로 회복한 것은 뺀다.
fn blows(msgs: &[ServerMsg], id: u16) -> Vec<u32> {
    let all = hits(msgs).into_iter();
    all.filter(|hit| hit.1 == id && hit.3 == hit_kind::NORMAL)
        .map(|hit| hit.2)
        .collect()
}

/// 보스가 나타난 뒤 `elapsed`틱이 될 때까지.
fn advance_to(sim: &mut Sim, elapsed: u32) {
    let since = sim.world.boss.since.unwrap();
    sim.advance_by(since + elapsed - sim.world.tick);
}

/// 여러 번 맞아도 쓰러지지 않는 30레벨.
fn sturdy(sim: &mut Sim, name: &str, x: i16, y: i16) -> u16 {
    let id = sim.join_as(name, STAFF, 30, x, y);
    (sim.player(id).stats.max_hp, sim.player(id).hp) = (60_000, 60_000);
    id
}

#[test]
fn is_hit_the_same_way_as_any_monster() {
    let mut sim = arena();
    let id = sim.join_as("가", STAFF, 30, 224, 236);
    sim.advance_by(5);
    let target = boss(&sim).id;
    let def = sim.world.boss_kind().def;
    let atk = sim.player(id).stats.atk;
    sim.attack(id, target);
    let struck = hits(&sim.tick(id));
    assert_eq!(
        (struck[0].0, struck[0].1, struck[0].2),
        (id, target, u32::from(atk - def))
    );
    sim.advance_by(10);
    sim.skill(id, FIREBALL, target);
    let struck = hits(&sim.tick(id));
    assert!(
        struck
            .iter()
            .any(|hit| (hit.0, hit.1, hit.3) == (id, target, hit_kind::SKILL)),
        "{struck:?}"
    );
}

#[test]
fn waits_two_seconds_then_strikes_whoever_stands_within_eight_tiles() {
    let mut sim = Sim::new();
    let near = sturdy(&mut sim, "가", 220, 236);
    summon(&mut sim);
    let atk = sim.world.data.monsters[boss(&sim).kind].atk;
    let def = sim.player(near).stats.def;
    let mut struck = Vec::new();
    for tick in 1..60 {
        let msgs = sim.tick(near);
        struck.extend(blows(&msgs, near).iter().map(|&amount| {
            assert_eq!(amount, u32::from(atk - def));
            tick
        }));
    }
    assert_eq!(struck, [20, 35, 50]);
    assert_eq!(boss(&sim).pos, ALTAR, "닿으면 움직이지 않는다");
}

#[test]
fn comes_closer_but_never_strays_more_than_six_tiles() {
    let mut sim = arena();
    // 노리는 거리의 끝인 14칸. 6칸을 나와야 8칸 안에 든다.
    let id = sturdy(&mut sim, "가", 214, 236);
    let mut farthest = 0;
    for _ in 0..100 {
        sim.advance();
        farthest = farthest.max(boss(&sim).pos.distance(ALTAR));
    }
    assert_eq!((boss(&sim).pos, farthest), (Pos::new(222, 236), 6));

    // 한 칸만 더 물러나면 노리지 않고 제단으로 돌아간다. 체력은 그대로고, 그동안에도 맞는다.
    hit(&mut sim, id, 1035);
    let hp = boss(&sim).hp;
    put(&mut sim, id, 213, 236);
    sim.advance_by(12);
    let on_the_way = boss(&sim).pos;
    assert!(on_the_way != ALTAR && on_the_way.x > 222);
    assert!(boss(&sim).can_be_hurt());
    assert_eq!(boss(&sim).hp, hp);
    hit(&mut sim, id, 1035);
    assert_eq!(boss(&sim).hp, hp - 1000);
    sim.advance_by(100);
    assert_eq!(boss(&sim).pos, ALTAR);
    assert_eq!(boss(&sim).hp, hp - 1000);
}

#[test]
fn goes_after_whoever_hurt_it_most_then_the_nearest() {
    let mut sim = arena();
    let near = sturdy(&mut sim, "가", 226, 236);
    let hurt = sturdy(&mut sim, "나", 222, 236);
    let most = sturdy(&mut sim, "다", 218, 236);
    let far = sturdy(&mut sim, "라", 212, 236);
    sim.advance();
    let target = |sim: &Sim| {
        let found = sim.world.pick_target(sim.world.boss.slot);
        found.map(|slot| sim.world.player(slot).id)
    };
    assert_eq!(target(&sim), Some(near));
    for (id, power) in [(far, 5000), (most, 3000), (hurt, 1000)] {
        hit(&mut sim, id, power);
    }
    assert_eq!(target(&sim), Some(most), "제단에서 14칸 밖은 노리지 않는다");
    sim.player(most).revive_at = Some(u32::MAX);
    assert_eq!(target(&sim), Some(hurt));
}

#[test]
fn slams_every_eight_seconds_and_warns_a_second_and_a_half_before() {
    let mut sim = arena();
    let id = sturdy(&mut sim, "가", 226, 236);
    let since = sim.world.boss.since.unwrap();
    let (mut warned, mut struck) = (Vec::new(), Vec::new());
    let damage = u32::from(170 - sim.player(id).stats.def);
    for _ in 0..4 * SLAM_EVERY {
        let msgs = sim.tick(id);
        let elapsed = sim.world.tick - since;
        warned.extend(slams(&msgs).iter().map(|&(x, y, radius, ms)| {
            assert_eq!(ms, 1500);
            (elapsed, x, y, radius)
        }));
        for amount in blows(&msgs, id) {
            assert_eq!(amount, damage);
            struck.push(elapsed);
        }
    }
    // 보스 둘레 3칸과, 가장 먼 사람의 자리 2칸을 번갈아 한다.
    assert_eq!(
        warned,
        [
            (65, 228, 236, 3),
            (145, 226, 236, 2),
            (225, 228, 236, 3),
            (305, 226, 236, 2)
        ]
    );
    assert_eq!(struck, [80, 160, 240, 320]);
}

#[test]
fn a_slam_hits_everyone_still_there_and_only_them() {
    let mut sim = arena();
    let stays = sturdy(&mut sim, "가", 225, 236);
    let walks_out = sturdy(&mut sim, "나", 225, 237);
    let walks_in = sturdy(&mut sim, "다", 224, 238);
    let fallen = sturdy(&mut sim, "라", 226, 236);
    advance_to(&mut sim, SLAM_EVERY - WARNING);
    assert_eq!(slams(sim.last(stays)), [(228, 236, 3, 1500)]);
    put(&mut sim, walks_out, 224, 237);
    put(&mut sim, walks_in, 225, 238);
    sim.player(fallen).hp = 0;
    sim.player(fallen).revive_at = Some(u32::MAX);
    sim.advance_by(WARNING);
    let mut struck: Vec<u16> = hits(sim.last(stays)).iter().map(|hit| hit.1).collect();
    struck.sort_unstable();
    assert_eq!(struck, [stays, walks_in]);
}

#[test]
fn standing_far_away_and_shooting_is_not_safe() {
    let mut sim = arena();
    let archer = sturdy(&mut sim, "가", 211, 236);
    let nearer = sturdy(&mut sim, "나", 219, 236);
    for id in [archer, nearer] {
        hit(&mut sim, id, 100);
    }
    // 보스 둘레에 아무도 없으므로 첫 번째부터 먼 사람을 노린다.
    advance_to(&mut sim, SLAM_EVERY - WARNING);
    let warned = sim.clients[&archer].pos.unwrap();
    assert_eq!(slams(sim.last(archer)), [(warned.x, warned.y, 2, 1500)]);
    sim.advance_by(WARNING);
    let damage = u32::from(170 - sim.player(archer).stats.def);
    let struck = hits(sim.last(archer));
    assert_eq!(struck.len(), 1);
    assert_eq!((struck[0].1, struck[0].2), (archer, damage));
}

#[test]
fn the_far_slam_picks_the_farthest_living_fighter_in_the_arena() {
    let mut sim = arena();
    // 번호가 작은 순서로 들어온다. 앞의 둘은 거리가 같다.
    let first = sturdy(&mut sim, "가", 212, 230);
    let second = sturdy(&mut sim, "나", 244, 240);
    let dead = sturdy(&mut sim, "다", 210, 236);
    let outside = sturdy(&mut sim, "라", 208, 236);
    let watcher = sturdy(&mut sim, "마", 209, 236);
    for id in [first, second, dead, outside] {
        hit(&mut sim, id, 100);
    }
    put(&mut sim, outside, 207, 236);
    sim.player(dead).revive_at = Some(u32::MAX);
    let aim = |sim: &Sim| sim.world.aim_slam(false);
    assert_eq!(aim(&sim), Some((Pos::new(212, 230), 2)));
    put(&mut sim, first, 213, 230);
    assert_eq!(aim(&sim), Some((Pos::new(244, 240), 2)));

    // 구경꾼만 남으면 이번에는 하지 않는다.
    for id in [first, second] {
        put(&mut sim, id, 100, 100);
    }
    assert_eq!(aim(&sim), None);
    assert_eq!(sim.world.aim_slam(true), None);
    put(&mut sim, watcher, 225, 236);
    assert_eq!(sim.world.aim_slam(true), Some((ALTAR, 3)));
}

#[test]
fn everyone_around_the_altar_is_warned_once_even_out_of_its_sight() {
    let mut sim = Sim::new();
    // 보스를 남쪽으로 끌고 가면 북쪽에 물러난 사람에게는 보스가 보이지 않는다.
    let tank = sturdy(&mut sim, "가", 228, 249);
    let north = sturdy(&mut sim, "나", 228, 221);
    let edge = sturdy(&mut sim, "다", 228, 214);
    let outside = sturdy(&mut sim, "라", 228, 213);
    let west = sturdy(&mut sim, "마", 200, 245);
    summon(&mut sim);
    let (imugi, since) = (boss(&sim).id, sim.world.boss.since.unwrap());
    let mut unseen = 0;
    for _ in 0..10 * SLAM_EVERY {
        hit(&mut sim, tank, 100);
        let slot = slot_of(&sim, north);
        sim.world.fight_boss(slot, KATANA);
        sim.advance();
        let elapsed = sim.world.tick - since;
        let due = (elapsed + WARNING).is_multiple_of(SLAM_EVERY);
        // 제단에서 멀어도 보스가 보이면 받는다.
        for id in [tank, north, edge, west] {
            assert_eq!(slams(sim.last(id)).len(), usize::from(due), "{elapsed}");
        }
        assert!(slams(sim.last(outside)).is_empty());
        unseen += usize::from(due && !sim.sees(north).contains(&imugi));
    }
    assert!(unseen >= 5, "{unseen}");
}

#[test]
fn a_bystander_next_to_the_farthest_fighter_is_warned_of_every_blow() {
    let mut sim = arena();
    let fighter = sturdy(&mut sim, "가", 228, 216);
    let bystander = sturdy(&mut sim, "나", 228, 214);
    let outside = sturdy(&mut sim, "다", 228, 213);
    // 남쪽으로 끌려가 있어 셋 모두에게 보이지 않는다.
    let (slot, south) = (sim.world.boss.slot, Pos::new(228, 241));
    sim.world.monsters.grid.relocate(slot, ALTAR, south);
    boss_mut(&mut sim).pos = south;
    boss_mut(&mut sim).move_at = u32::MAX;
    let (mut warned, mut struck) = (Vec::new(), Vec::new());
    for _ in 0..10 * SLAM_EVERY {
        let by = slot_of(&sim, fighter);
        sim.world.fight_boss(by, KATANA);
        sim.advance();
        let now = sim.world.tick;
        for mark in slams(sim.last(bystander)) {
            assert_eq!(mark, (228, 216, 2, 1500));
            warned.push(now + WARNING);
        }
        struck.extend(blows(sim.last(bystander), bystander).iter().map(|_| now));
        assert!(slams(sim.last(outside)).is_empty());
        assert!(blows(sim.last(outside), outside).is_empty());
        for id in [fighter, bystander, outside] {
            assert!(!sim.sees(id).contains(&boss(&sim).id));
        }
    }
    assert_eq!(struck.len(), 10);
    assert_eq!(warned, struck);
}

#[test]
fn nothing_lands_after_it_is_gone() {
    let mut sim = arena();
    let id = sturdy(&mut sim, "가", 226, 236);
    advance_to(&mut sim, SLAM_EVERY - WARNING);
    assert_eq!(slams(sim.last(id)).len(), 1);
    slay(&mut sim, id);
    sim.advance();
    for _ in 0..200 {
        assert!(blows(&sim.tick(id), id).is_empty());
    }
}

#[test]
fn a_fallen_fighter_can_come_back() {
    let mut sim = Sim::new();
    let id = sim.join_as("가", KATANA, 10, 226, 236);
    summon(&mut sim);
    while !sim.player(id).is_dead() {
        sim.advance();
    }
    assert_eq!(boss(&sim).max_hp, max_hp(&[10]));
    sim.advance_by(40);
    assert!(zone_at(sim.player(id).pos).is_safe());
    assert_eq!(boss(&sim).pos, ALTAR);
    assert_eq!(boss(&sim).mood, Mood::Idle);
    assert_eq!(boss(&sim).max_hp, max_hp(&[10]), "30초는 기다려 준다");
}
