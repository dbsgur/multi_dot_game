use protocol::dir::{DOWN, LEFT, RIGHT, UP};
use protocol::hit_kind;

use super::hunt::{NOTICE_PERIOD, WANDER};
use super::*;
use crate::data::GameData;
use crate::map::square;
use crate::world::World;
use crate::world::testing::{KATANA, STAFF, Sim, hits};
use crate::zone::{Zone, is_quiet};

const RABBIT: u8 = 1;
const BOAR: u8 = 4;
const TURTLE: u8 = 6;
const FOX: u8 = 7;
/// 지팡이의 범위 스킬.
const FIREBALL: u8 = 41;
/// 처음 나온 몬스터가 먼저 공격하지 않는 시간이 지나도록.
const SETTLED: u32 = REST_TICKS + NOTICE_PERIOD;

fn kind(id: u8) -> &'static Kind {
    let kinds = &crate::data::GameData::load().monsters;
    kinds.iter().find(|kind| kind.id == id).unwrap()
}

fn mood(sim: &Sim) -> Mood {
    sim.monster(0).mood
}

/// 몬스터가 `slot`번 자리에서 `ticks` 동안 서 있던 칸들.
fn trail(sim: &mut Sim, slot: usize, ticks: u32) -> Vec<Pos> {
    let mut trail = vec![sim.monster(slot).pos];
    for _ in 0..ticks {
        sim.advance();
        trail.push(sim.monster(slot).pos);
    }
    trail.dedup();
    trail
}

#[test]
fn sleeps_until_someone_comes_near() {
    let mut sim = Sim::with_monsters(&[(RABBIT, 90, 90)]);
    let far = sim.join_at("가", 150, 90);
    assert_eq!(trail(&mut sim, 0, 600).len(), 1);
    sim.leave(far);
    sim.join_at("나", 95, 90);
    assert!(trail(&mut sim, 0, 600).len() > 1);
}

#[test]
fn wanders_around_home_inside_its_zone() {
    // 초급 구역의 왼쪽 위 모서리.
    let mut sim = Sim::with_monsters(&[(RABBIT, 73, 73)]);
    sim.join_at("가", 80, 80);
    let mut seen = std::collections::HashSet::new();
    for pos in trail(&mut sim, 0, 20_000) {
        assert!(pos.distance(Pos::new(73, 73)) <= 3);
        assert_eq!(Some(zone_at(pos)), Zone::named("beginner"));
        seen.insert(pos);
    }
    assert!(seen.len() > 8, "{seen:?}");
}

#[test]
fn reappears_near_home_inside_its_zone() {
    // 초급 구역과 맞닿은 중급 구역.
    let home = Pos::new(72, 90);
    let mut sim = Sim::with_monsters(&[(BOAR, home.x, home.y)]);
    let mut seen = std::collections::HashSet::new();
    for _ in 0..500 {
        let id = sim.monster(0).id;
        sim.world.monsters.remove(0, 0);
        sim.world.ids.give_back(id);
        sim.world.respawn(0);
        let pos = sim.monster(0).pos;
        assert!(pos.distance(home) <= 2);
        assert_eq!(Some(zone_at(pos)), Zone::named("middle"));
        seen.insert(pos);
    }
    assert_eq!(seen.len(), 15);
}

#[test]
fn comes_to_a_quiet_road_only_when_chasing() {
    // 동양의 첫 사냥터에서, 문 둘레의 조용한 네모(y 138까지) 바로 아래.
    let data = GameData::moved_to(Pos::new(290, 300));
    let home = Pos::new(270, 139);
    let mut sim = Sim::with_data(data, &[(RABBIT, home.x, home.y)]);
    let id = sim.join_as("가", KATANA, 30, 270, 132);
    let mut seen = std::collections::HashSet::new();
    for _ in 0..300 {
        for pos in trail(&mut sim, 0, 40) {
            assert!(!is_quiet(pos), "{pos:?}");
            seen.insert(pos);
        }
        let old = sim.monster(0).id;
        sim.world.monsters.remove(0, 0);
        sim.world.ids.give_back(old);
        sim.world.respawn(0);
    }
    assert!(seen.iter().any(|pos| pos.y == 139) && seen.len() > 8);

    sim.world.provoke(0, id);
    let chase = trail(&mut sim, 0, 60);
    assert!(chase.into_iter().any(is_quiet));
}

#[test]
fn beginner_monsters_only_strike_back() {
    let mut sim = Sim::with_monsters(&[(RABBIT, 91, 90)]);
    sim.world.monsters.all[0].move_at = u32::MAX;
    let id = sim.join_as("가", KATANA, 10, 90, 90);
    for _ in 0..300 {
        assert!(hits(&sim.tick(id)).is_empty());
    }
    let target = sim.monster(0).id;
    for _ in 0..40 {
        sim.world.monsters.all[0].hp = 56;
        sim.attack(id, target);
        if hits(&sim.tick(id)).iter().any(|hit| hit.0 == target) {
            return;
        }
    }
    panic!("맞아도 반격하지 않는다");
}

#[test]
fn strikes_back_half_an_interval_after_the_first_blow() {
    let mut sim = Sim::with_monsters(&[(FOX, 21, 20)]);
    let id = sim.join_as("가", KATANA, 30, 20, 20);
    let target = sim.monster(0).id;
    sim.attack(id, target);
    assert_eq!(hits(&sim.tick(id))[0].0, id);
    for _ in 1..kind(FOX).attack_ticks / 2 {
        assert!(hits(&sim.tick(id)).is_empty());
    }
    assert_eq!(hits(&sim.tick(id))[0].0, target);
}

#[test]
fn comes_running_one_step_after_the_first_blow() {
    let mut sim = Sim::with_monsters(&[(RABBIT, 95, 90)]);
    let id = sim.join_as("가", STAFF, 1, 90, 90);
    sim.advance();
    // 어슬렁거리다 한참 쉬는 중이다.
    sim.world.monsters.all[0].move_at = u32::MAX;
    let target = sim.monster(0).id;
    sim.attack(id, target);
    assert_eq!(hits(&sim.tick(id)).len(), 1);
    sim.advance_by(kind(RABBIT).move_ticks - 1);
    assert_eq!(sim.monster(0).pos, Pos::new(95, 90));
    sim.advance();
    assert_eq!(sim.monster(0).pos, Pos::new(94, 90));
}

#[test]
fn others_attack_first_within_their_range() {
    let range = kind(BOAR).aggro_range;
    for (distance, noticed) in [(range, true), (range + 1, false)] {
        let mut sim = Sim::with_monsters(&[(BOAR, 60, 60)]);
        sim.world.monsters.all[0].move_at = u32::MAX;
        sim.join_as("가", KATANA, 30, 60 - i16::from(distance), 60);
        sim.advance_by(SETTLED);
        assert_eq!(mood(&sim) == Mood::Chase, noticed, "{distance}칸");
    }
}

#[test]
fn nobody_is_attacked_first_in_an_easier_zone_than_the_monsters_own() {
    // 중급 구역의 몬스터 코앞, 초급 구역 안.
    let mut sim = Sim::with_monsters(&[(BOAR, 72, 90)]);
    let id = sim.join_as("가", KATANA, 30, 73, 90);
    for _ in 0..300 {
        assert!(hits(&sim.tick(id)).is_empty());
    }
    // 먼저 건드리면 구역을 가리지 않는다.
    sim.world.provoke(0, id);
    assert_eq!(mood(&sim), Mood::Chase);
    let hurt = (0..100).any(|_| !hits(&sim.tick(id)).is_empty());
    assert!(hurt);
}

#[test]
fn follows_and_hits_at_its_own_pace() {
    let kind = kind(FOX);
    let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
    let id = sim.join_as("가", KATANA, 30, 26, 20);
    sim.player(id).stats.def = 1000;
    sim.advance_by(REST_TICKS - 1);
    assert_eq!(mood(&sim), Mood::Idle, "나오자마자 덤비지는 않는다");
    let (mut walked, mut struck) = (Vec::new(), Vec::new());
    let mut at = sim.monster(0).pos;
    for tick in 0..100 {
        let msgs = sim.tick(id);
        if sim.monster(0).pos != at {
            at = sim.monster(0).pos;
            walked.push(tick);
        }
        struck.extend(hits(&msgs).iter().map(|_| tick));
    }
    assert_eq!(at, Pos::new(25, 20), "옆 칸에서 멈춘다");
    assert_eq!(walked.len(), 5);
    assert!(walked.windows(2).all(|w| w[1] - w[0] == kind.move_ticks));
    assert!(struck.len() >= 4);
    assert!(struck.windows(2).all(|w| w[1] - w[0] == kind.attack_ticks));
    assert_eq!(sim.monster(0).dir, RIGHT);
}

#[test]
fn walks_around_a_wall() {
    let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
    for y in 17..=23 {
        sim.wall(23, y);
    }
    let id = sim.join_as("가", KATANA, 30, 26, 20);
    let trail = trail(&mut sim, 0, 100);
    assert_eq!(trail.last().unwrap().distance(sim.player(id).pos), 1);
    assert!(trail.iter().any(|pos| pos.y < 17 || pos.y > 23));
}

/// 몬스터를 화나게 한 뒤 계속 달아난다.
fn lead_away(sim: &mut Sim, id: u16, dir: u8, ticks: u32) {
    sim.world.provoke(0, id);
    for seq in 0..ticks {
        sim.step(id, seq as u16, dir);
        sim.advance();
        if mood(sim) != Mood::Chase {
            return;
        }
    }
    panic!("끝까지 쫓아온다");
}

#[test]
fn gives_up_beyond_twelve_tiles_and_heals_on_the_way_home() {
    let home = Pos::new(20, 20);
    let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
    let id = sim.join_as("가", STAFF, 30, 21, 20);
    sim.player(id).stats.def = 1000;
    sim.world.monsters.all[0].hp = 100;
    lead_away(&mut sim, id, RIGHT, 200);
    let max_hp = kind(FOX).hp;
    let monster = sim.monster(0);
    let target = monster.id;
    assert_eq!(monster.pos.distance(home), 13);
    assert_eq!((monster.mood, monster.hp), (Mood::Return, max_hp));
    assert!(monster.damage.is_empty(), "예전에 때린 사람은 잊는다");
    assert_eq!(
        hits(sim.last(id)),
        [(target, target, max_hp - 100, hit_kind::HEAL, 100)]
    );

    // 돌아가는 동안은 공격도, 범위 스킬도 맞지 않는다.
    sim.attack(id, target);
    sim.skill(id, FIREBALL, target);
    assert!(hits(&sim.tick(id)).is_empty());
    assert!(
        sim.world
            .monsters
            .hittable(sim.monster(0).pos, 1)
            .is_empty()
    );
    // 멀리 떨어지지 않게 따라가 준다.
    for seq in 1000..1020 {
        sim.step(id, seq, LEFT);
        sim.advance_by(3);
    }
    assert_eq!(mood(&sim), Mood::Idle);
    assert!(sim.monster(0).pos.distance(home) <= WANDER);
}

#[test]
fn settles_next_to_home_when_someone_else_took_it() {
    let mut sim = Sim::with_monsters(&[(FOX, 20, 20), (FOX, 22, 20)]);
    let id = sim.join_as("가", KATANA, 30, 25, 20);
    sim.player(id).stats.def = 1000;
    sim.hold_monsters();
    sim.world.monsters.all[0].statuses.clear();
    lead_away(&mut sim, id, RIGHT, 200);
    for _ in 0..2 {
        sim.world.monsters.walk(1, LEFT, 0);
    }
    for seq in 1000..1020 {
        sim.step(id, seq, LEFT);
        sim.advance_by(3);
    }
    assert_eq!(sim.monster(1).pos, Pos::new(20, 20));
    assert_ne!(mood(&sim), Mood::Return);
    check_tiles(&sim.world);
}

#[test]
fn town_is_a_refuge() {
    let mut sim = Sim::with_monsters(&[(RABBIT, 101, 120)]);
    let id = sim.join_as("가", KATANA, 30, 103, 120);
    sim.advance();
    sim.world.provoke(0, id);
    sim.step(id, 1, RIGHT);
    for _ in 0..200 {
        assert!(hits(&sim.tick(id)).is_empty());
        assert!(!zone_at(sim.monster(0).pos).is_safe());
    }
    assert_ne!(mood(&sim), Mood::Chase);
}

#[test]
fn chases_whoever_hurt_it_most() {
    let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
    let near = sim.join_as("가", KATANA, 30, 21, 20);
    let strong = sim.join_as("나", KATANA, 30, 24, 20);
    let slot = |sim: &Sim, id| sim.world.slot(id);
    sim.advance();
    assert_eq!(
        sim.world.pick_target(0),
        slot(&sim, near),
        "가장 가까운 사람"
    );
    sim.world.monsters.all[0].blame(near, 10);
    sim.world.monsters.all[0].blame(strong, 20);
    assert_eq!(sim.world.pick_target(0), slot(&sim, strong));
    sim.player(strong).revive_at = Some(u32::MAX);
    assert_eq!(sim.world.pick_target(0), slot(&sim, near));
    sim.leave(near);
    assert_eq!(sim.world.pick_target(0), None);
}

#[test]
fn cannot_be_shot_safely_from_where_it_cannot_go() {
    let mut sim = Sim::with_monsters(&[(TURTLE, 50, 50)]);
    // 벽으로 둘러싸인 곳에서 쏜다.
    let nest = Pos::new(55, 50);
    for pos in square(nest, 2).filter(|pos| pos.distance(nest) == 2) {
        sim.wall(pos.x, pos.y);
    }
    let id = sim.join_as("가", STAFF, 30, 55, 50);
    sim.player(id).stats.atk = 20;
    let mut healed = false;
    for _ in 0..200 {
        let target = sim.monster(0).id;
        sim.attack(id, target);
        let msgs = sim.tick(id);
        healed |= hits(&msgs).iter().any(|hit| hit.3 == hit_kind::HEAL);
    }
    assert!(healed);
}

#[test]
fn a_pack_fights_together() {
    let home = |x, pack| Home {
        kind: usize::from(FOX) - 1,
        pos: Pos::new(x, 20),
        pack,
    };
    let homes = vec![home(20, 0..2), home(22, 0..2), home(24, 2..3)];
    let mut sim = Sim::with_homes(GameData::load(), homes.clone());
    let id = sim.join_as("가", STAFF, 1, 24, 17);
    let target = sim.monster(0).id;
    sim.attack(id, target);
    assert_eq!(hits(&sim.tick(id)).len(), 1);
    assert_eq!(sim.monster(1).mood, Mood::Chase);
    assert_eq!(sim.monster(1).damage, [(id, 0)]);
    assert_eq!(sim.monster(2).mood, Mood::Idle, "다른 무리");

    // 한 마리의 눈에만 띄어도 함께 온다.
    let mut sim = Sim::with_homes(GameData::load(), homes);
    let range = kind(FOX).aggro_range;
    for monster in &mut sim.world.monsters.all {
        monster.move_at = u32::MAX;
    }
    sim.join_as("가", KATANA, 30, 20 - i16::from(range), 20);
    sim.advance_by(SETTLED);
    assert_eq!(sim.monster(1).mood, Mood::Chase);
    assert_eq!(sim.monster(2).mood, Mood::Idle);
}

#[test]
fn a_mob_never_shares_a_tile() {
    let spots: Vec<_> = square(Pos::new(20, 20), 3)
        .map(|p| (FOX, p.x, p.y))
        .collect();
    let mut sim = Sim::with_monsters(&spots);
    let id = sim.join_as("가", KATANA, 30, 26, 20);
    sim.player(id).stats.def = 1000;
    for seq in 0..400 {
        sim.player(id).hp = 100;
        sim.step(id, seq, [RIGHT, UP, LEFT, DOWN][usize::from(seq / 40 % 4)]);
        sim.advance();
        check_tiles(&sim.world);
    }
}

#[test]
fn the_last_step_is_told_again() {
    let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
    let id = sim.join_as("가", KATANA, 30, 26, 20);
    sim.player(id).stats.def = 1000;
    let mut told = Vec::new();
    for _ in 0..100 {
        sim.world.tick(|_, output| {
            if let Some(frame) = output.stream_frame() {
                let (tick, msgs) = protocol::decode_frame(&frame).unwrap();
                told.extend(msgs.into_iter().filter_map(|msg| match msg {
                    ServerMsg::Moves { moves } => Some((tick, moves)),
                    _ => None,
                }));
            }
        });
    }
    let monster = sim.monster(0);
    let (tick, moves) = told.last().unwrap();
    assert_eq!(monster.moved_at.unwrap() + SETTLE_TICKS, *tick);
    assert_eq!((moves[0].id, moves[0].x), (monster.id, monster.pos.x));
}

/// 몬스터의 자리에 대해 언제나 맞아야 하는 것.
pub(crate) fn check_tiles(world: &World) {
    let alive = || {
        let all = world.monsters.all.iter();
        all.filter(|m| !matches!(m.mood, Mood::Dead { .. }))
    };
    let mut tiles: Vec<usize> = alive().map(|m| index_of(m.pos)).collect();
    for monster in alive() {
        assert!(can_stand(&world.map, monster.pos), "{:?}", monster.pos);
        assert!(monster.hp > 0);
        assert!(monster.hp <= monster.max_hp);
        assert!(monster.pos.distance(monster.home.pos) <= LEASH + 1);
        assert_eq!(monster.mood == Mood::Return, !monster.can_be_hurt());
        assert!(world.monsters.find(monster.id).is_some());
    }
    tiles.sort_unstable();
    assert!(tiles.windows(2).all(|w| w[0] != w[1]), "한 칸에 둘");
    let occupied = world.monsters.occupied.iter().filter(|&&on| on).count();
    assert_eq!(occupied, tiles.len());
}

#[test]
fn outer_lands_refill_faster_once_half_a_kind_is_gone() {
    let (tiger, imp) = (9, 38);
    // 여섯 가운데 차례로 죽을 때마다 다시 나올 때까지의 틱.
    let waits = |id: u8| -> Vec<u32> {
        let homes: Vec<_> = (0..6).map(|n| (id, 20 + 4 * n, 20)).collect();
        let mut sim = Sim::with_monsters(&homes);
        let next = |slot: u16| {
            let wait = sim.world.monsters.wait(slot, kind(id));
            sim.world.monsters.remove(slot, 1000);
            wait
        };
        (0..6).map(next).collect()
    };
    // 셋이 남을 때까지는 그대로이고, 둘만 남기는 것부터 빨라진다.
    assert_eq!(waits(imp), [150, 150, 150, 50, 50, 50]);
    assert_eq!(waits(tiger), [250; 6]);
}

#[test]
fn slain_monsters_of_the_outer_lands_wait_less_as_they_run_out() {
    let imp = 38;
    let homes: Vec<_> = (0..4).map(|n| (imp, 20 + 4 * n, 20)).collect();
    let mut sim = Sim::with_monsters(&homes);
    let id = sim.join_as("가", KATANA, 30, 26, 30);
    let slot = sim.world.slot(id).unwrap();
    let waits = [0, 1, 2, 3].map(|target| {
        sim.world.wound(slot, target, u32::MAX, hit_kind::NORMAL);
        match sim.monster(target.into()).mood {
            Mood::Dead { respawn_at } => respawn_at - sim.world.tick,
            mood => panic!("쓰러지지 않음: {mood:?}"),
        }
    });
    assert_eq!(waits, [150, 150, 50, 50]);
}
