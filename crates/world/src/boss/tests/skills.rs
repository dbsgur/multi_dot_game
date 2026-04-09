//! 스킬의 효과, 도움 표시가 보스에게 어떻게 듣는지.

use protocol::status;

use super::*;
use crate::data::skill::EffectKind::{self, *};
use crate::status::Lasting;
use crate::world::testing::{effects, veteran};

const GLAIVE: u8 = 1;
const TWINS: u8 = 3;
const GREAT_SHIELD: u8 = 4;
const SWORD_SHIELD: u8 = 5;
const BOW: u8 = 7;
const ORB: u8 = 8;
const BEADS: u8 = 9;

const CHARGE: u8 = 4;
const SHOVE: u8 = 25;
const TAUNT: u8 = 26;
const WALL: u8 = 27;
const COUNTER: u8 = 31;
const SHOUT: u8 = 35;
const ICEBOLT: u8 = 42;
const FROST_FIELD: u8 = 44;
const STONE: u8 = 46;
const PIN: u8 = 52;
const POISON: u8 = 54;
const INSPIRE: u8 = 57;
const WEAKEN: u8 = 58;
const BARRIER: u8 = 59;
const RIFT: u8 = 60;
const TOUCH: u8 = 65;

/// 보스의 공격력, 방어력, 내려치기.
const ATK: u16 = 100;
const DEF: u16 = 35;
const SLAM: u16 = 170;

/// 전념이 없는 30레벨. 보스에서 `away`칸 왼쪽에 선다.
fn fighter(sim: &mut Sim, name: &str, weapon: u8, away: i16) -> u16 {
    let id = sim.join(veteran(name, weapon, 0, ALTAR.x - away, ALTAR.y));
    sim.advance();
    id
}

/// 모든 스킬이 열린 30레벨. 스킬이 1.45배 세다.
fn master(sim: &mut Sim, name: &str, weapon: u8, away: i16) -> u16 {
    let id = sim.join(veteran(name, weapon, 3, ALTAR.x - away, ALTAR.y));
    sim.advance();
    id
}

/// 보스가 `id`를 `atk`으로 때린 (양, 종류).
fn struck(sim: &mut Sim, id: u16, atk: u16) -> (u32, u8) {
    let (by, slot) = (sim.world.boss.slot, slot_of(sim, id));
    sim.world.hurt_player(by, slot, atk);
    let msgs = sim.tick(id);
    let blow = hits(&msgs).into_iter().find(|hit| hit.1 == id);
    let (_, _, amount, kind, _) = blow.expect("맞았다");
    (amount, kind)
}

fn has(sim: &Sim, kind: EffectKind) -> bool {
    boss(sim).statuses.has(kind)
}

fn target(sim: &Sim) -> Option<u16> {
    let found = sim.world.pick_target(sim.world.boss.slot);
    found.map(|slot| sim.world.player(slot).id)
}

#[test]
fn shrugs_off_control_and_half_of_the_slow() {
    for (weapon, skill) in [
        (STAFF, FROST_FIELD),
        (BOW, PIN),
        (GLAIVE, CHARGE),
        (GREAT_SHIELD, SHOVE),
    ] {
        let mut sim = arena();
        let id = fighter(&mut sim, "가", weapon, 1);
        let imugi = boss(&sim).id;
        sim.cast(id, skill, imugi);
        assert!(effects(sim.last(id)).is_empty(), "스킬 {skill}");
        assert!(!boss(&sim).statuses.is_helpless() && !has(&sim, Root));
        assert!(boss(&sim).hp < boss(&sim).max_hp, "피해는 들어간다");
    }
    let mut sim = arena();
    let id = fighter(&mut sim, "가", STAFF, 4);
    let imugi = boss(&sim).id;
    sim.cast(id, ICEBOLT, imugi);
    let slowed = (imugi, status::SLOW, 20, 3000, id);
    assert_eq!(effects(sim.last(id)), [slowed]);
    // 상한까지 센 느려짐도 절반이다. 전념 여섯이면 40%가 76%가 되어 75%에서 멈춘다.
    let mut sim = arena();
    let id = sim.join(veteran("가", STAFF, 6, ALTAR.x - 4, ALTAR.y));
    sim.advance();
    let imugi = boss(&sim).id;
    sim.cast(id, ICEBOLT, imugi);
    let slowed = (imugi, status::SLOW, 38, 3000, id);
    assert_eq!(effects(sim.last(id)), [slowed]);
}

#[test]
fn a_slowed_boss_walks_slower_both_ways() {
    // 6틱에 한 칸. 상한의 절반인 37.5%면 올림(6 ÷ 0.625) = 10틱.
    let walked = |sim: &mut Sim| {
        let mut gaps = Vec::new();
        let (mut last, mut at) = (boss(sim).pos, None);
        for _ in 0..60 {
            sim.advance();
            if boss(sim).pos != last {
                last = boss(sim).pos;
                let before = at.replace(sim.world.tick);
                gaps.extend(before.map(|before| sim.world.tick - before));
            }
        }
        gaps
    };
    let mut sim = arena();
    let id = fighter(&mut sim, "가", STAFF, 14);
    sim.player(id).stats.def = 1000;
    // 싸우는 사람이 없으면 효과를 잊고 처음으로 돌아가므로 한 대 때려 둔다.
    hit(&mut sim, id, 1);
    let (now, imugi) = (sim.world.tick, boss(&sim).id);
    let slow = Lasting::new(Slow, 0.375, 0, id, now, 10_000);
    let news = boss_mut(&mut sim).statuses.put(slow, imugi, now);
    sim.world
        .tell_status(Who::Monster(sim.world.boss.slot), news);
    let gaps = walked(&mut sim);
    assert!(
        gaps.len() >= 3 && gaps.iter().all(|&gap| gap == 10),
        "{gaps:?}"
    );
    put(&mut sim, id, 190, 236);
    let gaps = walked(&mut sim);
    assert!(
        gaps.len() >= 3 && gaps.iter().all(|&gap| gap == 10),
        "{gaps:?}"
    );
}

#[test]
fn hears_only_taunts_near_its_altar_and_follows_the_last() {
    for (away, heard) in [(14, true), (15, false)] {
        let mut sim = arena();
        let id = fighter(&mut sim, "가", GREAT_SHIELD, away);
        // 도발은 네 칸까지 닿으므로 보스를 그 앞에 데려다 놓는다.
        boss_mut(&mut sim).move_at = u32::MAX;
        let slot = sim.world.boss.slot;
        let left = ALTAR.x - away + 4;
        while boss(&sim).pos.x > left {
            let now = sim.world.tick;
            sim.world.monsters.walk(slot, protocol::dir::LEFT, now);
        }
        sim.cast(id, TAUNT, 0);
        assert_eq!(has(&sim, Taunt), heard, "{away}칸");
    }

    let mut sim = arena();
    let dealer = fighter(&mut sim, "가", KATANA, 1);
    let first = fighter(&mut sim, "나", GREAT_SHIELD, 2);
    let second = fighter(&mut sim, "다", SWORD_SHIELD, 3);
    hit(&mut sim, dealer, 5000);
    assert_eq!(target(&sim), Some(dealer));
    for (by, skill) in [(first, TAUNT), (second, SHOUT), (first, TAUNT)] {
        sim.cast(by, skill, 0);
        assert_eq!(target(&sim), Some(by));
    }
    // 제단에서 14칸 밖으로 나간 사람은 도발했어도 노리지 않는다.
    put(&mut sim, first, ALTAR.x - 15, ALTAR.y);
    assert_eq!(target(&sim), Some(dealer));
}

#[test]
fn a_shield_bearer_can_hold_it_without_a_break() {
    // 도발은 5초마다 6초. 때린 사람 말고 방패만 맞는다.
    let mut sim = Sim::new();
    let tank = sim.join(veteran("가", GREAT_SHIELD, 0, ALTAR.x - 2, ALTAR.y));
    let dealer = sim.join(veteran("나", STAFF, 0, ALTAR.x - 5, ALTAR.y));
    summon(&mut sim);
    let mut blows = [0, 0];
    for tick in 0..300 {
        for id in [tank, dealer] {
            let player = sim.player(id);
            (player.hp, player.mp) = (player.stats.max_hp, player.stats.max_mp);
        }
        let imugi = boss(&sim).id;
        sim.skill(tank, TAUNT, 0);
        sim.attack(dealer, imugi);
        sim.advance();
        // 첫 도발 전과 내려치기는 뺀다.
        let since = sim.world.tick - sim.world.boss.since.unwrap();
        if tick < 25 || since.is_multiple_of(80) {
            continue;
        }
        for (count, id) in blows.iter_mut().zip([tank, dealer]) {
            let hurt = |hit: &&(u16, u16, u32, u8, u8)| hit.0 == imugi && hit.1 == id;
            *count += hits(sim.last(id)).iter().filter(hurt).count();
        }
    }
    assert!(blows[0] > 10 && blows[1] == 0, "{blows:?}");
}

#[test]
fn its_blows_and_slams_are_weakened_reduced_and_shielded() {
    let mut sim = arena();
    let id = fighter(&mut sim, "가", ORB, 3);
    let def = sim.player(id).def();
    for (atk, blow) in [(ATK, "기본 공격"), (SLAM, "내려치기")] {
        assert_eq!(
            struck(&mut sim, id, atk),
            (u32::from(atk - def), hit_kind::NORMAL),
            "{blow}"
        );
    }

    let (slot, imugi) = (slot_of(&sim, id), boss(&sim).id);
    let ratio = 0.2 * sim.world.effect_scale(slot);
    sim.cast(id, WEAKEN, imugi);
    let weak = |atk: u16| (f64::from(atk) * (1.0 - ratio)).floor() as u32;
    let def = u32::from(def);
    sim.player(id).fill();
    assert_eq!(
        struck(&mut sim, id, SLAM),
        (weak(SLAM) - def, hit_kind::NORMAL)
    );

    sim.player(id).fill();
    sim.cast(id, BARRIER, 0);
    let shield = (f64::from(sim.player(id).stats.max_hp) * ratio).floor() as u32;
    assert_eq!(
        struck(&mut sim, id, SLAM),
        (weak(SLAM) - def - shield, hit_kind::NORMAL),
        "보호막이 먼저 막는다"
    );
    sim.cast(id, BARRIER, 0);
    let blow = weak(ATK) - def;
    let expected = match blow <= shield {
        true => (blow, hit_kind::BLOCKED),
        false => (blow - shield, hit_kind::NORMAL),
    };
    assert_eq!(struck(&mut sim, id, ATK), expected);
}

#[test]
fn a_quarter_of_its_strength_gets_through_any_armor() {
    let mut sim = arena();
    let id = fighter(&mut sim, "가", GREAT_SHIELD, 3);
    let atk = sim.world.boss_kind().atk;
    let mut blow = |def: u16, atk: u16| {
        sim.player(id).stats.def = def;
        sim.player(id).fill();
        struck(&mut sim, id, atk).0
    };
    assert_eq!([blow(84, atk), blow(84, SLAM)], [20, 86]);
    assert_eq!([blow(1000, atk), blow(1000, SLAM)], [20, 43]);

    // 공격력을 깎으면 최소 피해도 줄고, 받는 피해를 줄이는 것은 그다음이다.
    let (now, imugi) = (sim.world.tick, boss(&sim).id);
    let weak = Lasting::new(AtkDown, 0.5, 0, id, now, 10_000);
    boss_mut(&mut sim).statuses.put(weak, imugi, now);
    assert_eq!(struck(&mut sim, id, atk).0, 10);
    assert_eq!(struck(&mut sim, id, SLAM).0, 22);
    let tough = Lasting::new(Reduce, 0.5, 0, id, now, 10_000);
    sim.player(id).statuses.put(tough, id, now);
    assert_eq!(struck(&mut sim, id, atk).0, 5);
}

#[test]
fn a_weakened_defence_lets_more_through() {
    let mut sim = arena();
    let orb = fighter(&mut sim, "가", ORB, 4);
    let dealer = fighter(&mut sim, "나", STAFF, 4);
    let imugi = boss(&sim).id;
    sim.cast(orb, RIFT, imugi);
    let ratio = 0.25 * sim.world.effect_scale(slot_of(&sim, orb));
    let def = (f64::from(DEF) * (1.0 - ratio)).floor() as u16;
    let atk = sim.player(dealer).atk();
    sim.attack(dealer, imugi);
    let blow = hits(&sim.tick(dealer))
        .into_iter()
        .find(|hit| hit.0 == dealer);
    assert_eq!(blow.unwrap().2, atk - u32::from(def));
}

#[test]
fn returned_blows_hurt_it_and_may_even_finish_it() {
    let mut sim = arena();
    let id = master(&mut sim, "가", GREAT_SHIELD, 1);
    sim.cast(id, WALL, 0);
    sim.cast(id, COUNTER, 0);
    let damage = u32::from(ATK - sim.player(id).def());
    assert_eq!(struck(&mut sim, id, ATK).0, damage);
    let returned = (f64::from(damage) * 0.4 * 1.45).floor() as u32;
    // 맞은 것이 참여라 체력이 먼저 늘고, 그 뒤에 깎인다.
    assert_eq!(
        (boss(&sim).hp, boss(&sim).max_hp),
        (max_hp(&[30]) - returned, max_hp(&[30]))
    );
    let own = boss(&sim).damage.iter().find(|(who, _)| *who == id);
    assert_eq!(own, Some(&(id, returned)));

    // 내려치기를 돌려주어 쓰러뜨려도 옆 사람까지 차례로 맞고, 아무도 죽은 보스에게 맞지 않는다.
    let friend = fighter(&mut sim, "나", TWINS, 2);
    sim.player(friend).stats.def = 0;
    boss_mut(&mut sim).hp = 1;
    let since = sim.world.boss.since.unwrap();
    while (sim.world.tick - since) % 80 != 79 {
        sim.advance();
        boss_mut(&mut sim).hp = 1;
    }
    sim.cast(id, COUNTER, 0);
    assert!(sim.world.boss.since.is_none(), "쓰러졌다");
    for _ in 0..100 {
        let msgs = sim.tick(friend);
        assert!(
            hits(&msgs).iter().all(|hit| hit.3 == hit_kind::HEAL),
            "{msgs:?}"
        );
    }
}

#[test]
fn poison_hurts_it_but_is_not_a_fresh_fight() {
    let mut sim = arena();
    let id = master(&mut sim, "가", BOW, 6);
    let imugi = boss(&sim).id;
    sim.cast(id, POISON, imugi);
    put(&mut sim, id, 190, 236);
    let (hp, last) = (boss(&sim).hp, sim.world.tick);
    let atk = f64::from(sim.player(id).atk());
    sim.advance_by(70);
    assert_eq!(boss(&sim).hp, hp - 6 * (atk * 0.35 * 1.45).floor() as u32);
    // 독이 도는 동안이 아니라 쏜 때부터 30초를 센다.
    while boss(&sim).max_hp > max_hp(&[]) {
        sim.advance();
    }
    let gone = sim.world.tick - last;
    assert!((298..310).contains(&gone), "{gone}");
}

#[test]
fn it_forgets_every_effect_when_it_starts_over() {
    let mut sim = arena();
    let id = master(&mut sim, "가", STAFF, 4);
    let watcher = sim.join_as("나", KATANA, 30, 246, 236);
    let imugi = boss(&sim).id;
    sim.cast(id, STONE, imugi);
    let now = sim.world.tick;
    let long = Lasting::new(DefDown, 0.9, 0, id, now, 10_000);
    let news = boss_mut(&mut sim).statuses.put(long, imugi, now);
    sim.world
        .tell_status(Who::Monster(sim.world.boss.slot), news);
    put(&mut sim, id, 190, 236);
    sim.advance_by(890);
    assert_eq!(boss(&sim).max_hp, max_hp(&[]));
    assert!(has(&sim, DefDown), "90초는 기다려 준다");
    sim.advance_by(20);
    assert!(!has(&sim, DefDown));
    assert!(sim.clients[&watcher].others[&imugi].statuses.is_empty());
}

/// 보스와 싸우는 것으로 치는 사람들.
fn fighting(sim: &Sim) -> Vec<&str> {
    sim.world.boss.fighters.active().collect()
}

#[test]
fn help_marks_make_helpers_fighters() {
    let mut sim = arena();
    let dealer = fighter(&mut sim, "가", KATANA, 1);
    let healer = fighter(&mut sim, "나", BEADS, 4);
    let orb = fighter(&mut sim, "다", ORB, 4);
    let imugi = boss(&sim).id;

    // 아직 아무도 싸우지 않으므로 서로 거는 버프는 세지 않는다.
    sim.cast(orb, INSPIRE, 0);
    assert!(fighting(&sim).is_empty());
    sim.attack(dealer, imugi);
    sim.advance();
    assert_eq!(fighting(&sim), ["가"]);
    // 채운 것이 없으면 도운 것이 아니다.
    sim.player(dealer).fill();
    sim.cast(healer, TOUCH, dealer);
    assert_eq!(fighting(&sim), ["가"]);
    sim.player(dealer).hp -= 50;
    sim.cast(healer, TOUCH, dealer);
    assert_eq!(fighting(&sim), ["가", "나"]);
    sim.cast(orb, INSPIRE, 0);
    assert_eq!(fighting(&sim), ["가", "나", "다"]);
    assert_eq!(boss(&sim).max_hp, max_hp(&[30; 3]));
}

#[test]
fn weakening_or_taunting_it_is_fighting() {
    for (weapon, skill) in [(ORB, WEAKEN), (ORB, RIFT), (GREAT_SHIELD, TAUNT)] {
        let mut sim = arena();
        let id = master(&mut sim, "가", weapon, 4);
        let imugi = boss(&sim).id;
        sim.cast(id, skill, imugi);
        assert_eq!(fighting(&sim), ["가"], "스킬 {skill}");
        assert_eq!(boss(&sim).max_hp, max_hp(&[30]));
    }
}

#[test]
fn a_supporter_who_never_struck_it_is_paid_in_full() {
    let mut sim = arena();
    let dealer = fighter(&mut sim, "가", KATANA, 1);
    let orb = fighter(&mut sim, "나", ORB, 4);
    let imugi = boss(&sim).id;
    for _ in 0..6 {
        for id in [dealer, orb] {
            sim.player(id).fill();
        }
        sim.attack(dealer, imugi);
        sim.advance();
        sim.cast(orb, WEAKEN, imugi);
        sim.advance_by(48);
    }
    assert!(
        boss(&sim)
            .damage
            .iter()
            .all(|&(who, dealt)| who != orb || dealt == 0)
    );
    slay(&mut sim, dealer);
    let msgs = sim.tick(orb);
    let reward = ServerMsg::Reward {
        exp: 0,
        gold: 3000,
        help: false,
    };
    assert!(msgs.contains(&reward), "{msgs:?}");
    // 장비는 정말로 가방에 들어온다.
    let loot = msgs.iter().find_map(|msg| match *msg {
        ServerMsg::Loot { uid, item } => Some((uid, item)),
        _ => None,
    });
    let (uid, item) = loot.expect("장비를 하나 받는다");
    let owned = sim.player(orb).bag.get(uid).expect("가방에 있다");
    assert_eq!(owned.item, item);
    let inventory = msgs
        .iter()
        .position(|m| matches!(m, ServerMsg::Inventory { .. }));
    let looted = msgs
        .iter()
        .position(|m| matches!(m, ServerMsg::Loot { .. }));
    assert!(inventory < looted, "새 가방이 먼저 온다");
    let items = sim.player(orb).bag.items().to_vec();
    assert_eq!(sim.clients[&orb].items, items);
}
