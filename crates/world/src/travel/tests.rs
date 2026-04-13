use protocol::dir::{LEFT, RIGHT};
use protocol::{ClientMsg, boon};

use super::*;
use crate::bag::starting_weapon;
use crate::map::Pos;
use crate::player::CharacterSave;
use crate::world::testing::{Sim, refusals};

const TOWN: u8 = 0;
const EAST: u8 = 4;
const HELL: u8 = 7;
/// 처음 마을과 동양, 지옥의 안전지대에 가 본 것.
const BEEN: u8 = 0b10011;

fn traveller(x: i16, y: i16, visited: u8) -> CharacterSave {
    CharacterSave {
        level: 30,
        pos: Some(Pos::new(x, y)),
        visited,
        ..CharacterSave::new_guest("나그네".into(), 1)
    }
}

fn visits(msgs: &[ServerMsg]) -> Vec<u8> {
    let visits = msgs.iter().filter_map(|msg| match msg {
        ServerMsg::Visited { zones } => Some(*zones),
        _ => None,
    });
    visits.collect()
}

/// 옮겨 간 사람과 자리.
fn landings(msgs: &[ServerMsg]) -> Vec<(u16, Pos)> {
    let landings = msgs.iter().filter_map(|msg| match msg {
        ServerMsg::Teleport { id, x, y } => Some((*id, Pos::new(*x, *y))),
        _ => None,
    });
    landings.collect()
}

fn zone(id: u8) -> Zone {
    Zone::numbered(id).unwrap()
}

fn is_spawn(sim: &Sim, place: Zone, pos: Pos) -> bool {
    sim.world.map.spawns(place).contains(&pos)
}

#[test]
fn the_first_step_into_a_safe_zone_is_remembered() {
    let mut sim = Sim::new();
    let id = sim.join(traveller(302, 120, 0));
    assert_eq!(
        visits(&sim.tick(id)),
        [1],
        "처음 마을은 언제나 가 본 곳이다"
    );
    let mut told = Vec::new();
    for (seq, dir) in (1..).zip([RIGHT, RIGHT, RIGHT, LEFT, LEFT, RIGHT]) {
        sim.step(id, seq, dir);
        for _ in 0..3 {
            told.extend(visits(&sim.tick(id)));
        }
    }
    assert_eq!(sim.player(id).pos, Pos::new(304, 120));
    assert_eq!(told, [0b11]);
    assert_eq!(sim.world.save(id).unwrap().visited, 0b11);
}

#[test]
fn a_traveller_lands_in_the_middle_of_the_other_safe_zone() {
    let mut sim = Sim::new();
    let id = sim.join(traveller(120, 120, BEEN));
    let friend = sim.join(traveller(121, 120, 1));
    sim.advance_by(2);
    sim.step(id, 1, RIGHT);
    sim.step(id, 2, RIGHT);
    let msgs = sim.ask(id, ClientMsg::Travel { zone: EAST });
    let landed = sim.player(id).pos;
    assert!(is_spawn(&sim, zone(EAST), landed));
    assert_eq!(landings(&msgs), [(id, landed)]);
    assert_eq!(landings(sim.last(friend)), [(id, landed)]);
    let refused = msgs
        .iter()
        .filter(|msg| matches!(msg, ServerMsg::StepAck { ok: false, .. }));
    assert_eq!(refused.count(), 2, "걷던 걸음은 이어지지 않는다");

    // 새 자리에서 이어 걷는다.
    sim.step(id, 3, LEFT);
    sim.advance();
    assert_eq!(sim.player(id).pos, Pos::new(landed.x - 1, landed.y));
    assert!(!sim.clients[&friend].others.contains_key(&id));
}

#[test]
fn a_step_asked_before_the_landing_is_told_waits_for_it() {
    let mut sim = Sim::new();
    let id = sim.join(traveller(120, 120, BEEN));
    let friend = sim.join(traveller(121, 120, 1));
    sim.advance_by(2);
    sim.world.handle(id, ClientMsg::Travel { zone: EAST });
    sim.step(id, 1, LEFT);
    let landed = sim.player(id).pos;
    sim.advance();
    assert_eq!(sim.player(id).pos, landed);
    assert_eq!(sim.clients[&friend].others[&id].pos, landed);
    sim.advance();
    assert_eq!(sim.player(id).pos, Pos::new(landed.x - 1, landed.y));
}

/// 한 걸음은 세 틱이다. 도착을 기다리느라 늦은 것은 첫걸음뿐이어야 한다.
#[test]
fn a_step_that_waited_for_the_landing_does_not_delay_the_rest() {
    let mut sim = Sim::new();
    let id = sim.join(traveller(120, 120, BEEN));
    sim.advance();
    sim.world.handle(id, ClientMsg::Travel { zone: EAST });
    let mut walked = Vec::new();
    for tick in 0..10 {
        if tick % 3 == 0 {
            sim.step(id, tick, LEFT);
        }
        let mut msgs = sim.tick(id).into_iter();
        if msgs.any(|msg| matches!(msg, ServerMsg::StepAck { ok: true, .. })) {
            walked.push(tick);
        }
    }
    assert_eq!(walked, [1, 3, 6, 9]);
}

/// 옮겼다고 알리는 틱의 `Moves`는 브라우저가 버리므로, 그 틱에 돌아서면 함께 건너간 사람이 모른다.
#[test]
fn a_heal_asked_before_the_landing_is_told_waits_for_it() {
    const HEALING_TOUCH: u8 = 65;
    let mut turned = 0;
    for dir in 0..4 {
        let mut sim = Sim::new();
        let [healer, friend] = [("가", 9), ("나", 1)].map(|(name, weapon)| {
            sim.join(CharacterSave {
                name: name.into(),
                dir,
                items: vec![starting_weapon(1, weapon)],
                ..traveller(120, 120, BEEN)
            })
        });
        sim.advance_by(2);
        sim.player(friend).hp = 10;
        for id in [healer, friend] {
            sim.world.handle(id, ClientMsg::Travel { zone: EAST });
        }
        sim.skill(healer, HEALING_TOUCH, friend);
        let healed = |msgs: &[ServerMsg]| {
            let mut msgs = msgs.iter();
            msgs.any(|msg| matches!(msg, ServerMsg::SkillFx { .. }))
        };
        assert!(!healed(&sim.tick(healer)));
        assert!(healed(&sim.tick(healer)));
        sim.advance();
        let faces = sim.player(healer).dir;
        turned += u8::from(faces != dir);
        assert_eq!(sim.clients[&friend].others[&healer].dir, faces);
    }
    assert!(turned > 0);
}

#[test]
fn leaving_and_coming_back_does_not_skip_the_wait() {
    let mut sim = Sim::new();
    let id = sim.join(traveller(120, 120, BEEN));
    sim.advance();
    assert_eq!(
        landings(&sim.ask(id, ClientMsg::Travel { zone: EAST })).len(),
        1
    );
    let save = sim.leave(id);
    let id = sim.join(save);
    let msgs = sim.ask(id, ClientMsg::Travel { zone: HELL });
    assert_eq!(refusals(&msgs), [reject::COOLDOWN]);
    sim.advance_by(3 * TICKS_PER_SEC);
    assert_eq!(
        landings(&sim.ask(id, ClientMsg::Travel { zone: HELL })).len(),
        1
    );
}

#[test]
fn only_a_visited_safe_zone_can_be_reached_and_only_from_another() {
    let refuses = |save: CharacterSave, to: u8, code: u8| {
        let mut sim = Sim::new();
        let id = sim.join(save);
        sim.advance();
        let before = sim.world.save(id);
        let msgs = sim.ask(id, ClientMsg::Travel { zone: to });
        assert_eq!(refusals(&msgs), [code], "{to}");
        assert_eq!(sim.world.save(id), before);
    };
    refuses(traveller(103, 120, BEEN), EAST, reject::OUT_OF_RANGE);
    refuses(traveller(120, 120, BEEN), TOWN, reject::OUT_OF_RANGE);
    // 서양에는 안 가 봤다. 1은 안전지대가 아니고 200은 없는 구역이다.
    for to in [5, 1, 200] {
        refuses(traveller(120, 120, BEEN), to, reject::NOT_FOUND);
    }
}

#[test]
fn the_dead_do_not_travel() {
    let mut sim = Sim::new();
    let id = sim.join(traveller(120, 120, BEEN));
    sim.advance();
    (sim.player(id).hp, sim.player(id).revive_at) = (0, Some(1000));
    let msgs = sim.ask(id, ClientMsg::Travel { zone: EAST });
    assert!(landings(&msgs).is_empty() && refusals(&msgs).is_empty());
}

#[test]
fn travelling_again_takes_three_seconds() {
    let mut sim = Sim::new();
    let id = sim.join(traveller(120, 120, BEEN));
    sim.advance();
    sim.ask(id, ClientMsg::Travel { zone: EAST });
    let mut waited = 1;
    while !refusals(&sim.ask(id, ClientMsg::Travel { zone: HELL })).is_empty() {
        waited += 1;
    }
    assert_eq!(waited, TRAVEL_TICKS);
    assert!(is_spawn(
        &sim,
        zone(HELL),
        sim.world.save(id).unwrap().pos.unwrap()
    ));
}

#[test]
fn what_was_visited_outlives_leaving_and_rebirth() {
    let mut sim = Sim::new();
    // 없는 안전지대의 비트는 버린다.
    let id = sim.join(traveller(330, 120, BEEN | 0b1110_0000));
    sim.advance();
    sim.rebirth(id, boon::SPEED, 0);
    let msgs = sim.tick(id);
    // 환생하면 처음 마을에서 1레벨로 시작한다.
    let landed = sim.player(id).pos;
    assert_eq!(sim.player(id).level, 1);
    assert!(is_spawn(&sim, Zone::HOME, landed));
    assert_eq!(landings(&msgs), [(id, landed)]);
    let save = sim.leave(id);
    assert_eq!(save.visited, BEEN);
    let id = sim.join(save);
    assert_eq!(visits(&sim.tick(id)), [BEEN]);
}

#[test]
fn waking_after_leaving_counts_as_a_visit_too() {
    let mut sim = Sim::new();
    let id = sim.join(CharacterSave {
        hp: 0,
        ..traveller(390, -100, 1)
    });
    let at = sim.player(id).pos;
    assert!(is_spawn(&sim, zone(EAST), at));
    assert_eq!(visits(&sim.tick(id)), [0b11]);
}

/// 같은 틱에 비, 걸음, 공격, 이동, 환생이 겹쳐도 마지막에 있는 곳은 하나다.
#[test]
fn everything_at_once_ends_in_one_place() {
    let mut sim = Sim::with_monsters(&[(1, 103, 120)]);
    let id = sim.join(traveller(104, 120, BEEN));
    let friend = sim.join(traveller(106, 120, 1));
    sim.advance_by(2);
    let target = sim.monster(0).id;
    sim.world.handle(id, ClientMsg::Travel { zone: EAST });
    sim.step(id, 1, LEFT);
    sim.attack(id, target);
    sim.skill(id, 1, target);
    sim.rebirth(id, boon::SPEED, 0);
    sim.step(id, 2, LEFT);
    let msgs = sim.tick(id);
    let at = sim.player(id).pos;
    assert!(is_spawn(&sim, Zone::HOME, at));
    let last = |msgs: &[ServerMsg]| landings(msgs).last().copied();
    assert_eq!(last(&msgs), Some((id, at)));
    assert_eq!(last(sim.last(friend)), Some((id, at)));
    assert_eq!(sim.player(id).level, 1);
    assert_eq!(sim.monster(0).hp, sim.monster(0).max_hp);
    sim.advance_by(5);
    let at = sim.player(id).pos;
    assert_eq!(sim.clients[&id].pos, Some(at));
    assert_eq!(sim.clients[&friend].others[&id].pos, at);
}

/// 사냥터에서 싸우다 환생해도 처음 마을로 옮겨져 가득 찬 채 시작하고, 몬스터는 더 쫓지 않는다.
#[test]
fn rebirth_in_the_field_brings_one_home() {
    let mut sim = Sim::with_monsters(&[(1, 99, 128)]);
    let id = sim.join(traveller(100, 128, 1));
    sim.advance_by(2);
    let target = sim.monster(0).id;
    sim.attack(id, target);
    sim.advance_by(3);
    sim.rebirth(id, boon::SPEED, 0);
    let msgs = sim.tick(id);
    assert!(refusals(&msgs).is_empty(), "{msgs:?}");
    let at = sim.player(id).pos;
    assert!(is_spawn(&sim, Zone::HOME, at));
    assert_eq!(landings(&msgs), [(id, at)]);
    let player = sim.player(id);
    assert_eq!((player.level, player.hp), (1, player.stats.max_hp));
    sim.advance_by(50);
    let player = sim.player(id);
    assert_eq!((player.pos, player.hp), (at, player.stats.max_hp));
    assert_eq!(sim.clients[&id].pos, Some(at));
}

#[test]
fn rebirth_in_the_first_town_does_not_move_anyone() {
    let mut sim = Sim::new();
    let id = sim.join(traveller(110, 140, 1));
    sim.advance();
    sim.rebirth(id, boon::SPEED, 0);
    assert!(landings(&sim.tick(id)).is_empty());
    assert_eq!(sim.player(id).pos, Pos::new(110, 140));
}

#[test]
fn the_fallen_wake_in_the_safe_zone_of_their_land() {
    let cases = [
        ((60, 60), "town"),
        ((390, -100), "east_town"),
        ((-100, 300), "west_town"),
        ((20, -100), "heaven_town"),
        ((200, 380), "hell_town"),
        // 우주에서는 가장 가까운 곳이다.
        ((128, -300), "heaven_town"),
        ((600, 100), "east_town"),
        ((-300, 100), "west_town"),
        ((100, 600), "hell_town"),
    ];
    for ((x, y), home) in cases {
        let mut sim = Sim::new();
        let id = sim.join(traveller(x, y, 1));
        (sim.player(id).hp, sim.player(id).revive_at) = (0, Some(3));
        sim.advance_by(4);
        let (home, pos) = (Zone::named(home).unwrap(), sim.player(id).pos);
        assert!(is_spawn(&sim, home, pos), "({x}, {y}) {pos:?}");
        assert!(sim.player(id).visited.has(home));
    }
}
