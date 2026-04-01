use protocol::dir::{DOWN, LEFT, RIGHT};
use protocol::hit_kind::NORMAL;

use super::*;
use crate::data::GameData;
use crate::growth::exp_need;
use crate::monster::Mood;
use crate::player::WEAPON_KINDS;
use crate::world::testing::{KATANA, STAFF, Sim, hits, refusals};

const RABBIT: u8 = 1;
const FOX: u8 = 7;

/// 가만히 맞기만 하는 몬스터 옆에서 카타나를 든 사람.
fn duel(kind: u8, level: u8) -> (Sim, u16, u16) {
    let mut sim = Sim::with_monsters(&[(kind, 91, 90)]);
    sim.hold_monsters();
    let id = sim.join_as("가", KATANA, level, 90, 90);
    sim.advance();
    let target = sim.monster(0).id;
    (sim, id, target)
}

/// 카타나의 공격 간격.
fn attack_ticks() -> u32 {
    GameData::load().weapons.kind(KATANA).attack_ticks
}

/// 요청 뒤 `ticks` 동안 온 `Hit`과 거절을 틱과 함께 모은다.
fn answers(sim: &mut Sim, id: u16, ticks: u32) -> Vec<(u32, Option<u8>)> {
    let mut answers = Vec::new();
    for tick in 1..=ticks {
        let msgs = sim.tick(id);
        answers.extend(hits(&msgs).iter().map(|_| (tick, None)));
        answers.extend(refusals(&msgs).iter().map(|&code| (tick, Some(code))));
    }
    answers
}

#[test]
fn a_blow_takes_attack_minus_defence() {
    let (mut sim, id, target) = duel(RABBIT, 5);
    let (atk, kind) = (sim.player(id).stats.atk, &sim.world.data.monsters[0]);
    sim.attack(id, target);
    let msgs = sim.tick(id);
    let damage = atk - u32::from(kind.def);
    let left = kind.hp - damage;
    assert_eq!(sim.monster(0).hp, left);
    let pct = (left * 100 / kind.hp) as u8;
    assert_eq!(hits(&msgs), [(id, target, damage, NORMAL, pct)]);
}

#[test]
fn a_hopeless_blow_still_takes_one() {
    let (mut sim, id, target) = duel(FOX, 1);
    assert!(sim.player(id).stats.atk < sim.world.data.monsters[6].def.into());
    sim.attack(id, target);
    assert_eq!(hits(&sim.tick(id)), [(id, target, 1, NORMAL, 99)]);
}

#[test]
fn attacking_turns_towards_the_target() {
    let (mut sim, id, target) = duel(RABBIT, 1);
    let watcher = sim.join_at("나", 95, 90);
    sim.advance_by(5);
    sim.attack(id, target);
    sim.advance();
    assert_eq!(sim.player(id).dir, RIGHT);
    assert_eq!(sim.moves(watcher), [(id, 90, 90, RIGHT)]);
    assert!(sim.moves(id).is_empty(), "본인에게는 보내지 않는다");
}

#[test]
fn requests_wait_two_ticks_but_not_three() {
    let period = attack_ticks();
    for early in 0..=4 {
        let (mut sim, id, target) = duel(FOX, 1);
        sim.attack(id, target);
        assert_eq!(answers(&mut sim, id, period - early), [(1, None)]);
        sim.attack(id, target);
        let expected = match early {
            0..=2 => (1 + early, None),
            _ => (0, Some(reject::COOLDOWN)),
        };
        let answer = match answers(&mut sim, id, 6)[..] {
            [(_, Some(code))] => (0, Some(code)),
            [answer] => answer,
            ref other => panic!("{other:?}"),
        };
        assert_eq!(answer, expected, "{early}틱 일찍");
    }
}

#[test]
fn only_one_request_waits() {
    let (mut sim, id, target) = duel(FOX, 1);
    for _ in 0..3 {
        sim.attack(id, target);
    }
    assert_eq!(
        answers(&mut sim, id, 30),
        [
            (1, None),
            (1, Some(reject::COOLDOWN)),
            (1, Some(reject::COOLDOWN))
        ]
    );
}

#[test]
fn flooding_does_not_hit_faster() {
    let (mut sim, id, target) = duel(FOX, 1);
    let mut landed = 0;
    for _ in 0..200 {
        for _ in 0..3 {
            sim.attack(id, target);
        }
        landed += hits(&sim.tick(id)).len();
    }
    assert_eq!(landed as u32, 200u32.div_ceil(attack_ticks()));
}

#[test]
fn reconnecting_does_not_reset_the_cooldown() {
    let (mut sim, mut id, target) = duel(FOX, 1);
    let mut landed = 0;
    for _ in 0..50 {
        sim.attack(id, target);
        landed += hits(&sim.tick(id)).len();
        let save = sim.leave(id);
        id = sim.join(save);
    }
    assert_eq!(landed as u32, 50u32.div_ceil(attack_ticks()));
}

#[test]
fn reach_is_measured_on_the_server_with_one_tile_for_moving_targets() {
    for weapon in 1..=WEAPON_KINDS {
        let range = GameData::load().weapons.kind(weapon).range;
        for (distance, moved_ago, lands) in [
            (range, None, true),
            (range + 1, None, false),
            (range + 1, Some(3), true),
            (range + 1, Some(4), false),
            (range + 2, Some(1), false),
        ] {
            let mut sim = Sim::with_monsters(&[(RABBIT, 80 + i16::from(distance), 81)]);
            sim.hold_monsters();
            let id = sim.join_as("가", weapon, 1, 80, 80);
            sim.advance_by(9);
            let target = sim.monster(0).id;
            sim.world.monsters.all[0].moved_at = moved_ago.map(|ago| 10 - ago);
            sim.attack(id, target);
            let expected = match lands {
                true => None,
                false => Some(reject::OUT_OF_RANGE),
            };
            assert_eq!(
                answers(&mut sim, id, 1),
                [(1, expected)],
                "무기 {weapon}, {distance}칸, {moved_ago:?}"
            );
        }
    }
}

#[test]
fn what_cannot_be_attacked() {
    let (mut sim, id, target) = duel(RABBIT, 1);
    let friend = sim.join_at("나", 90, 91);
    for wrong in [0, 9999, id, friend] {
        sim.attack(id, wrong);
        assert_eq!(refusals(&sim.tick(id)), [reject::NOT_FOUND], "{wrong}");
    }
    sim.world.monsters.all[0].mood = Mood::Return;
    sim.attack(id, target);
    assert_eq!(refusals(&sim.tick(id)), [reject::NOT_FOUND]);
    // 거절당한 공격은 간격을 쓰지 않는다.
    sim.world.monsters.all[0].mood = Mood::Idle;
    sim.attack(id, target);
    assert_eq!(hits(&sim.tick(id)).len(), 1);
}

#[test]
fn nobody_attacks_from_town() {
    let mut sim = Sim::with_monsters(&[(RABBIT, 103, 120)]);
    sim.hold_monsters();
    for (weapon, name) in [(KATANA, "가"), (STAFF, "나")] {
        let id = sim.join_as(name, weapon, 5, 104, 120);
        sim.advance();
        let target = sim.monster(0).id;
        sim.attack(id, target);
        assert_eq!(refusals(&sim.tick(id)), [reject::NOT_IN_TOWN]);
    }
}

#[test]
fn every_weapon_hits_at_its_own_pace() {
    for weapon in 1..=WEAPON_KINDS {
        let mut sim = Sim::with_monsters(&[(FOX, 91, 90)]);
        sim.hold_monsters();
        let id = sim.join_as("가", weapon, 1, 90, 90);
        sim.advance();
        let target = sim.monster(0).id;
        let mut landed = 0;
        for _ in 0..200 {
            sim.attack(id, target);
            landed += hits(&sim.tick(id)).len() as u32;
        }
        let period = GameData::load().weapons.kind(weapon).attack_ticks;
        assert_eq!(landed, 200u32.div_ceil(period), "무기 {weapon}");
    }
}

#[test]
fn walking_and_fighting_do_not_disturb_each_other() {
    let (mut sim, id, target) = duel(FOX, 1);
    sim.step(id, 1, DOWN);
    sim.step(id, 2, LEFT);
    sim.attack(id, target);
    let msgs = sim.tick(id);
    assert!(msgs.contains(&ServerMsg::StepAck {
        seq: 1,
        x: 90,
        y: 91,
        ok: true
    }));
    assert_eq!(hits(&msgs).len(), 1);
    assert_eq!(sim.player(id).dir, RIGHT, "때리는 쪽을 본다");
    sim.advance_by(3);
    assert_eq!(sim.player(id).pos, Pos::new(89, 91));
}

/// 체력이 `hp` 남은 몬스터를 `id`가 때려 잡는다.
fn finish(sim: &mut Sim, id: u16) -> Vec<ServerMsg> {
    sim.world.monsters.all[0].hp = 1;
    let target = sim.monster(0).id;
    sim.attack(id, target);
    sim.tick(id)
}

#[test]
fn a_kill_is_told_in_the_agreed_order() {
    let (mut sim, id, target) = duel(RABBIT, 1);
    let watcher = sim.join_at("나", 95, 90);
    sim.advance_by(5);
    sim.player(id).exp = exp_need(1) - 1;
    sim.player(id).hp = 10;
    sim.world.monsters.all[0].blame(id, 55);
    let names = |msgs: &[ServerMsg]| -> Vec<String> {
        let name = |msg: &ServerMsg| format!("{msg:?}").split(' ').next().unwrap().to_owned();
        msgs.iter().map(name).collect()
    };
    let msgs = finish(&mut sim, id);
    assert_eq!(
        names(&msgs),
        ["Hit", "Hit", "Death", "Reward", "LevelUp", "Stats"],
        "두 번째 Hit은 레벨이 올라 찬 체력이다"
    );
    assert_eq!(hits(&msgs)[0].4, 0, "죽으면 0%");
    assert!(msgs.contains(&ServerMsg::Death { id: target }));
    assert!(msgs.contains(&ServerMsg::LevelUp { id, level: 2 }));
    assert_eq!(
        names(sim.last(watcher)),
        ["Hit", "Hit", "Death", "LevelUp", "Moves"]
    );
}

#[test]
fn a_monster_killed_in_time_does_not_strike() {
    let (mut sim, id, target) = duel(FOX, 30);
    sim.world.provoke(0, id);
    let monster = &mut sim.world.monsters.all[0];
    monster.statuses.clear();
    (monster.hp, monster.attack_at) = (1, 0);
    sim.attack(id, target);
    let msgs = sim.tick(id);
    assert!(msgs.contains(&ServerMsg::Death { id: target }));
    assert_eq!(hits(&msgs).len(), 1);
}

#[test]
fn a_stale_target_does_not_hit_the_next_monster() {
    let (mut sim, id, target) = duel(RABBIT, 1);
    finish(&mut sim, id);
    let respawn = sim.world.data.monsters[0].respawn_ticks;
    sim.advance_by(respawn - 1);
    assert_eq!(sim.world.monsters.find(target), None);
    assert!(
        sim.world
            .monsters
            .grid
            .around(Pos::new(91, 90))
            .next()
            .is_none()
    );
    sim.advance();
    let next = sim.monster(0);
    assert_ne!(next.id, target);
    assert!(next.pos.distance(Pos::new(91, 90)) <= 2);
    assert_eq!(next.hp, sim.world.data.monsters[0].hp);
    sim.attack(id, target);
    assert_eq!(refusals(&sim.tick(id)), [reject::NOT_FOUND]);
}

#[test]
fn fights_are_told_only_to_those_who_see_either_side() {
    // 때리는 사람은 구역 (5, 5), 몬스터는 (6, 5)에 있고, 가로로 두 구역까지 보인다.
    let mut sim = Sim::with_monsters(&[(FOX, 96, 90)]);
    sim.hold_monsters();
    let id = sim.join_at("가", 95, 90);
    let sees_both = sim.join_at("나", 100, 90);
    let sees_target = sim.join_at("다", 128, 90);
    let sees_attacker = sim.join_at("라", 63, 90);
    let far = sim.join_at("마", 200, 200);
    sim.advance_by(5);
    assert_eq!(sim.sees(sees_target).len(), 2, "공격자는 안 보인다");
    assert_eq!(sim.sees(sees_attacker).len(), 1, "몬스터는 안 보인다");

    let target = sim.monster(0).id;
    sim.attack(id, target);
    sim.advance();
    for viewer in [id, sees_both, sees_target, sees_attacker] {
        assert_eq!(hits(sim.last(viewer)).len(), 1);
    }
    assert!(sim.last(far).is_empty());
}
