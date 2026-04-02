use protocol::ServerMsg;

use crate::focus::Focus;
use crate::map::Pos;
use crate::world::testing::{KATANA, STAFF, Sim, veteran};

const BOAR: u8 = 4;
const FOX: u8 = 7;
const GREAT_SHIELD: u8 = 4;
const ORB: u8 = 8;
const BEADS: u8 = 9;

const SHOVE: u8 = 25;
const TAUNT: u8 = 26;
const WARD: u8 = 29;
const ICEBOLT: u8 = 42;
const INSPIRE: u8 = 57;
const WEAKEN: u8 = 58;
const FLOW: u8 = 62;
const GAZE: u8 = 63;
const TOUCH: u8 = 65;

/// 표시가 남는 틱 수. 효과가 이보다 짧을 때의 것이다.
const MARK: u32 = 100;

/// (20, 20)의 여우와, 그 둘레에 무기를 하나씩 들고 선 사람들.
fn party(weapons: &[u8]) -> (Sim, Vec<u16>, u16) {
    let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
    sim.hold_monsters();
    sim.world.monsters.all[0].hp = 50_000;
    let ids = weapons
        .iter()
        .zip(0..)
        .map(|(&weapon, n)| sim.join(veteran(&format!("벗{n}"), weapon, 3, 19 + n % 3, 21)));
    let ids = ids.collect();
    sim.advance_by(2);
    let target = sim.monster(0).id;
    (sim, ids, target)
}

/// 몬스터 0을 지금 잡으면 도운 사람으로 꼽히는 사람들.
fn helpers(sim: &Sim) -> Vec<u16> {
    let monster = sim.monster(0);
    sim.world.helpers_of(0, &monster.damage)
}

#[test]
fn helping_whoever_fights_counts_but_helping_a_bystander_does_not() {
    let (mut sim, ids, target) = party(&[ORB, KATANA, STAFF]);
    let (orb, fighter) = (ids[0], ids[1]);
    sim.cast(orb, INSPIRE, 0);
    assert!(helpers(&sim).is_empty(), "아무도 싸우지 않았다");
    sim.attack(fighter, target);
    sim.advance();
    assert_eq!(helpers(&sim), [orb]);

    // 때리지 않고 맞기만 한 사람을 도운 것도 센다.
    let (mut sim, ids, _) = party(&[BEADS, GREAT_SHIELD]);
    let (healer, tank) = (ids[0], ids[1]);
    let slot = sim.world.slot(tank).unwrap();
    sim.world.hurt_player(0, slot, 100);
    sim.advance();
    sim.cast(healer, TOUCH, tank);
    assert_eq!(helpers(&sim), [healer]);
}

#[test]
fn a_hit_that_dealt_nothing_is_not_a_fight() {
    let (mut sim, ids, _) = party(&[ORB, KATANA]);
    sim.cast(ids[0], INSPIRE, 0);
    // 무리가 함께 쫓기로 한 사람은 준 피해가 0이다.
    sim.world.monsters.all[0].blame(ids[1], 0);
    assert!(helpers(&sim).is_empty());
    sim.world.monsters.all[0].blame(ids[1], 1);
    assert_eq!(helpers(&sim), [ids[0]]);
}

#[test]
fn a_mark_lasts_ten_seconds_or_as_long_as_the_effect() {
    // 쇠약 8초는 10초로 늘고, 고양 15초는 그대로다.
    for (skill, ticks) in [(WEAKEN, MARK), (GAZE, MARK), (INSPIRE, 150)] {
        let (mut sim, ids, target) = party(&[ORB, KATANA]);
        sim.cast(ids[0], skill, target);
        sim.world.monsters.all[0].blame(ids[1], 1);
        for tick in 1..ticks {
            sim.advance();
            assert_eq!(helpers(&sim), [ids[0]], "스킬 {skill}, {tick}틱 뒤");
        }
        sim.advance();
        assert!(helpers(&sim).is_empty(), "스킬 {skill}");
    }
}

#[test]
fn effects_of_attacks_and_of_oneself_are_not_help() {
    let (mut sim, ids, target) = party(&[STAFF, GREAT_SHIELD, KATANA]);
    sim.cast(ids[0], ICEBOLT, target);
    sim.cast(ids[1], SHOVE, target);
    for (id, skill) in [(ids[1], 27), (ids[2], 14), (ids[2], 16)] {
        sim.cast(id, skill, 0);
    }
    assert!(helpers(&sim).is_empty());
    // 범위 버프는 나에게도 걸리지만, 나를 도운 것은 세지 않는다.
    let (mut sim, ids, target) = party(&[GREAT_SHIELD]);
    sim.cast(ids[0], WARD, 0);
    sim.attack(ids[0], target);
    sim.advance();
    assert!(helpers(&sim).is_empty());
    sim.cast(ids[0], TAUNT, 0);
    assert_eq!(helpers(&sim), [ids[0]], "도발은 몬스터에게 남는 도움이다");
}

#[test]
fn healing_and_mana_count_only_when_they_filled_something() {
    for (weapon, skill) in [(BEADS, TOUCH), (ORB, FLOW)] {
        let (mut sim, ids, _) = party(&[weapon, KATANA]);
        let (helper, fighter) = (ids[0], ids[1]);
        sim.world.monsters.all[0].blame(fighter, 1);
        sim.cast(helper, skill, fighter);
        assert!(helpers(&sim).is_empty(), "이미 가득 차 있었다");
        sim.player(fighter).hp -= 1;
        sim.player(fighter).mp -= 1;
        sim.cast(helper, skill, fighter);
        assert_eq!(helpers(&sim), [helper]);
    }
}

#[test]
fn a_weaker_effect_that_did_not_stick_is_still_help() {
    let (mut sim, ids, target) = party(&[ORB, ORB, KATANA]);
    sim.player(ids[1]).focus =
        crate::focus::FocusTrack::restore(Focus::default(), 30, &Default::default());
    for skill in [INSPIRE, WEAKEN] {
        sim.cast(ids[0], skill, target);
        sim.cast(ids[1], skill, target);
    }
    let is_status = |msg: &ServerMsg| matches!(msg, ServerMsg::Status { .. });
    assert!(
        !sim.last(ids[2]).iter().any(is_status),
        "더 센 것이 이미 걸려 있다"
    );
    let mut both = ids[..2].to_vec();
    both.sort_unstable();
    assert_eq!(helpers(&sim), both);
    // 몬스터와 싸운 사람 모두에게 표시가 있어도 한 번만 센다.
    sim.world.monsters.all[0].blame(ids[2], 1);
    sim.world.monsters.all[0].blame(ids[0], 1);
    assert_eq!(helpers(&sim), both);
}

#[test]
fn whoever_leaves_is_no_longer_a_helper() {
    let (mut sim, ids, target) = party(&[ORB, KATANA]);
    sim.cast(ids[0], INSPIRE, 0);
    sim.cast(ids[0], WEAKEN, target);
    sim.world.monsters.all[0].blame(ids[1], 1);
    assert_eq!(helpers(&sim), [ids[0]]);
    sim.leave(ids[0]);
    sim.advance();
    assert!(helpers(&sim).is_empty());
}

#[test]
fn a_new_monster_starts_without_helpers() {
    let (mut sim, ids, target) = party(&[ORB, KATANA]);
    sim.cast(ids[0], WEAKEN, target);
    let slot = sim.world.slot(ids[1]).unwrap();
    sim.world.hurt_player(0, slot, 100);
    sim.cast(ids[0], INSPIRE, 0);
    sim.world.monsters.all[0].hp = 1;
    sim.attack(ids[1], target);
    sim.advance();
    let respawn = sim.world.data.monsters[usize::from(FOX) - 1].respawn_ticks;
    assert!(!sim.monster(0).can_be_hurt());
    sim.advance_by(respawn);
    assert!(sim.monster(0).can_be_hurt());
    assert!(sim.monster(0).struck.is_empty());
    assert!(helpers(&sim).is_empty());
}

/// 25레벨 도깨비 사냥꾼들. 첫째가 쓰러뜨리고, 모두가 받은 (경험치, 도움)을 돌려준다.
fn hunt(weapons: &[u8], help: impl Fn(&mut Sim, &[u16], u16)) -> Vec<Option<(u32, bool)>> {
    let mut sim = Sim::with_monsters(&[(BOAR, 20, 20)]);
    sim.hold_monsters();
    let ids = weapons.iter().zip(0..);
    let ids: Vec<u16> = ids
        .map(|(&weapon, n)| sim.join_as(&format!("벗{n}"), weapon, 25, 19 + n % 3, 21))
        .collect();
    sim.advance_by(2);
    let target = sim.monster(0).id;
    help(&mut sim, &ids, target);
    // 남은 체력을 한 번에 깎는다.
    sim.player(ids[0]).stats.atk = 5000;
    sim.player(ids[0]).cooldowns = Default::default();
    sim.attack(ids[0], target);
    sim.advance();
    assert!(!sim.monster(0).can_be_hurt());
    let paid = |id: &u16| {
        sim.last(*id).iter().find_map(|msg| match *msg {
            ServerMsg::Reward { exp, help, .. } => Some((exp, help)),
            _ => None,
        })
    };
    ids.iter().map(paid).collect()
}

/// 12레벨 도깨비의 경험치 41과, 그 절반의 반올림.
const WHOLE: Option<(u32, bool)> = Some((41, false));
const HALF: Option<(u32, bool)> = Some((21, true));

#[test]
fn helpers_get_half_and_the_killer_loses_nothing() {
    // 고양을 받은 카타나가 혼자 잡는다. 옆에 서 있기만 한 사람은 없는 것과 같다.
    let paid = hunt(&[KATANA, ORB, KATANA], |sim, ids, _| {
        sim.cast(ids[1], INSPIRE, 0);
    });
    assert_eq!(paid, [WHOLE, HALF, None]);

    // 몬스터를 약하게 한 사람, 맞던 사람을 치유한 사람도 돕는 것이다. 맞기만 한 사람은 아니다.
    let paid = hunt(&[KATANA, ORB, BEADS, GREAT_SHIELD], |sim, ids, target| {
        sim.cast(ids[1], WEAKEN, target);
        let tank = sim.world.slot(ids[3]).unwrap();
        sim.world.hurt_player(0, tank, 200);
        sim.cast(ids[2], TOUCH, ids[3]);
    });
    assert_eq!(paid, [WHOLE, HALF, HALF, None]);

    // 도발하면 받는다. 다섯이 함께면 도운 몫은 200% ÷ 5 = 40%다.
    let paid = hunt(
        &[KATANA, ORB, ORB, ORB, GREAT_SHIELD],
        |sim, ids, target| {
            for &orb in &ids[1..4] {
                sim.cast(orb, WEAKEN, target);
            }
            sim.cast(ids[4], TAUNT, 0);
        },
    );
    let least = Some((16, true));
    assert_eq!(paid, [WHOLE, least, least, least, least]);
}

#[test]
fn one_who_fights_and_helps_is_paid_the_larger_part_once() {
    // 오브가 30%를 때리고 고양까지 걸었다. 60%와 50%를 더하지 않는다.
    let paid = hunt(&[KATANA, ORB], |sim, ids, _| {
        sim.cast(ids[1], INSPIRE, 0);
        let part = sim.monster(0).max_hp * 3 / 10;
        let monster = &mut sim.world.monsters.all[0];
        monster.hp -= part;
        monster.blame(ids[1], part);
    });
    assert_eq!(paid, [WHOLE, Some((24, false))], "때린 몫을 받았다");

    // 도발하며 혼자 잡으면 도운 것이 아니다.
    let paid = hunt(&[GREAT_SHIELD], |sim, ids, _| {
        sim.cast(ids[0], TAUNT, 0);
    });
    assert_eq!(paid, [WHOLE]);
}

/// 이 번호인 사람이 돕게 한다.
type Help = fn(&mut Sim, u16);

/// (100, 120)의 `kind`번 몬스터와 (99, 121)의 카타나가 싸울 때, (99, 120)에서 `help`한 오브가 `at`으로
/// 옮겨 간 뒤의 도운 사람들.
fn helpers_after_moving(kind: u8, at: (i16, i16), help: Help) -> usize {
    let mut sim = Sim::with_monsters(&[(kind, 100, 120)]);
    sim.hold_monsters();
    let orb = sim.join(veteran("벗", ORB, 3, 99, 120));
    let fighter = sim.join(veteran("가", KATANA, 3, 99, 121));
    sim.advance_by(2);
    help(&mut sim, orb);
    sim.world.monsters.all[0].blame(fighter, 1);
    assert_eq!(helpers(&sim), [orb]);
    let (slot, to) = (sim.world.slot(orb).unwrap(), Pos::new(at.0, at.1));
    let from = std::mem::replace(&mut sim.player(orb).pos, to);
    sim.world.grid.relocate(slot, from, to);
    helpers(&sim).len()
}

#[test]
fn in_outer_lands_a_helper_must_stand_by_outside_the_safe_zone() {
    let imp = 38;
    // 마을은 x 104부터다. 사람을 도왔으면 그 사람에게서, 몬스터에게 걸었으면 몬스터에게서 잰다.
    let inspire = |sim: &mut Sim, orb| {
        sim.cast(orb, INSPIRE, 0);
    };
    let weaken = |sim: &mut Sim, orb| {
        let target = sim.monster(0).id;
        sim.cast(orb, WEAKEN, target);
    };
    let ways: [(&str, Help, i16); 2] = [("고양", inspire, 89), ("쇠약", weaken, 90)];
    for (name, help, edge) in ways {
        for (x, counts) in [(edge, 1), (edge - 1, 0), (103, 1), (104, 0)] {
            let left = |kind| helpers_after_moving(kind, (x, 121), help);
            assert_eq!(left(imp), counts, "바깥 땅, {name}, {x}");
            assert_eq!(left(FOX), 1, "가운데 땅, {name}, {x}");
        }
    }
}
