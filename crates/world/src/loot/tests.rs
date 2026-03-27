use std::collections::HashMap;

use protocol::ItemStack;

use super::*;
use crate::world::testing::{KATANA, STAFF, Sim};

const COMMON: u8 = 0;
/// 무명옷 20골드, 누빔옷 60골드, 가죽 갑옷 150골드, 도토리 목걸이 240골드.
const ROBE: u8 = 55;
const QUILTED: u8 = 56;
const LEATHER: u8 = 57;
const NECKLACE: u8 = 61;

fn alone(items: &[(u8, u8)]) -> (Sim, u16) {
    let mut sim = Sim::new();
    let id = sim.join_with("가", 30, items, 90, 90);
    sim.advance();
    let slot = sim.world.slot(id).unwrap();
    (sim, slot)
}

fn id_of(sim: &Sim, slot: u16) -> u16 {
    sim.world.player(slot).id
}

#[test]
fn the_tier_follows_the_reward_level() {
    let tiers = [1, 10, 11, 20, 21, 30].map(tier_of);
    assert_eq!(tiers, [1, 1, 2, 2, 3, 3]);
}

#[test]
fn one_roll_gives_at_most_one_item_rarest_first() {
    let chances = GameData::load().drop_chance;
    let at = |share, roll| pick_grade(chances, share, roll);
    for (roll, whole, half) in [
        (0.0, Some(2), Some(2)),
        (0.0004, Some(2), Some(2)),
        (0.0009, Some(2), Some(1)),
        (0.0011, Some(1), Some(1)),
        (0.0109, Some(1), Some(0)),
        (0.0111, Some(0), Some(0)),
        (0.0304, Some(0), Some(0)),
        (0.0306, Some(0), None),
        (0.0609, Some(0), None),
        (0.0611, None, None),
        (0.9999, None, None),
    ] {
        assert_eq!((at(1.0, roll), at(0.5, roll)), (whole, half), "{roll}");
        assert_eq!(at(0.0, roll), None);
    }
}

#[test]
fn drops_come_as_often_as_my_share() {
    let (mut sim, slot) = alone(&[(1, slot::MAIN)]);
    let mut rate = |share| {
        let dropped =
            (0..100_000).filter(|_| sim.world.roll_drop(slot, Zone::HOME, 5, share).is_some());
        dropped.count() as f64 / 100_000.0
    };
    assert!((rate(1.0) - 0.061).abs() < 0.003);
    assert!((rate(0.5) - 0.0305).abs() < 0.003);
}

/// 일반 등급을 많이 뽑아 무기 종류마다의 비율을 센다. 0은 갑옷이다.
fn rates(items: &[(u8, u8)]) -> HashMap<u8, f64> {
    let (mut sim, slot) = alone(items);
    let mut rates = HashMap::new();
    let tries = 100_000;
    for _ in 0..tries {
        let item = sim.world.pick_item(slot, 3, COMMON);
        let gear = sim.world.data.item(item).unwrap();
        assert_eq!((gear.tier, gear.grade), (3, COMMON));
        let kind = match gear.kind {
            ItemKind::Weapon(kind) => kind,
            _ => 0,
        };
        *rates.entry(kind).or_insert(0.0) += 1.0 / f64::from(tries);
    }
    rates
}

#[test]
fn most_weapons_are_of_the_kinds_i_carry() {
    let near = |rates: &HashMap<u8, f64>, kind, expected: f64| {
        let rate = rates[&kind];
        assert!((rate - expected).abs() < 0.006, "{kind}: {rate} {expected}");
    };
    // 카타나와 지팡이. 가방에 든 활은 세지 않는다.
    let (katana, wand, bow) = (7, 31, 37);
    let two = rates(&[(katana, slot::MAIN), (wand, slot::SPARE), (bow, slot::BAG)]);
    near(&two, 0, 0.4);
    for kind in 1..=9 {
        let own = kind == KATANA || kind == STAFF;
        near(&two, kind, if own { 0.21 } else { 0.18 / 7.0 });
    }
    // 하나만 들었거나 둘 다 같은 종류면 그 종류가 모두 가져간다.
    for one in [
        rates(&[(katana, slot::MAIN)]),
        rates(&[(katana, slot::MAIN), (katana + 1, slot::SPARE)]),
    ] {
        near(&one, 0, 0.4);
        for kind in 1..=9 {
            near(&one, kind, if kind == KATANA { 0.42 } else { 0.18 / 8.0 });
        }
    }
}

#[test]
fn every_tier_and_grade_has_something_to_give() {
    let (mut sim, slot) = alone(&[(1, slot::MAIN)]);
    for tier in 1..=8 {
        for grade in 0..=RARE {
            for _ in 0..50 {
                let item = sim.world.pick_item(slot, tier, grade);
                let item = sim.world.data.item(item).unwrap();
                assert_eq!((item.tier, item.grade), (tier, grade));
                assert_eq!(item.kind == ItemKind::Accessory, grade == RARE);
            }
        }
    }
    let rares: Vec<u8> = (0..50)
        .map(|_| sim.world.pick_item(slot, 1, RARE))
        .collect();
    assert!(rares.contains(&61) && rares.contains(&62), "둘 다 나온다");
}

/// 바깥 땅의 장비는 그 땅에서, 낄 때가 되었고 넉넉히 환생한 사람에게만 나온다.
#[test]
fn outer_gear_drops_only_in_its_land_and_for_the_reborn() {
    let (mut sim, slot) = alone(&[(1, slot::MAIN)]);
    let mut tiers = |zone: &str, level: u8, rebirths: u16| {
        let zone = Zone::named(zone).unwrap();
        let id = sim.world.player(slot).id;
        sim.player(id).boons.powers = [0; 9];
        sim.player(id).boons.powers[0] = rebirths;
        let mut tiers: Vec<u8> = (0..2000)
            .filter_map(|_| sim.world.roll_drop(slot, zone, level, 1.0))
            .map(|item| GameData::load().item(item).unwrap().tier)
            .collect();
        tiers.sort_unstable();
        tiers.dedup();
        tiers
    };
    // 대숲은 두 번을 권하므로 한 번부터, 별가루 벌판은 이백 번을 권하므로 백 번부터다.
    assert_eq!([0, 1, 2].map(|n| tiers("east_1", 30, n)), [[3], [4], [4]]);
    assert_eq!([99, 100].map(|n| tiers("space_1", 30, n)), [[3], [8]]);
    assert_eq!(
        [11, 20, 21].map(|at| tiers("heaven", at, 50)),
        [[2], [2], [6]]
    );
    assert_eq!(tiers("advanced", 30, 1000), [3], "가운데 땅은 그대로다");
}

#[test]
fn new_gear_goes_into_the_bag_with_a_number_of_its_own() {
    let (mut sim, slot) = alone(&[(1, slot::MAIN)]);
    let id = id_of(&sim, slot);
    sim.world.give_item(slot, ROBE);
    sim.world.give_item(slot, ROBE);
    let msgs = sim.tick(id);
    let items = sim.player(id).bag.items().to_vec();
    assert_eq!(
        msgs,
        [
            ServerMsg::Inventory {
                items: items.clone()
            },
            ServerMsg::Loot { uid: 2, item: ROBE },
            ServerMsg::Loot { uid: 3, item: ROBE },
        ]
    );
    assert!(items[1..].iter().all(|stack| stack.slot == slot::BAG));
}

/// 가방이 `items`(장비 번호, 강화)와 가죽 갑옷으로 가득 찬 사람.
fn full(items: &[(u8, u8)]) -> (Sim, u16) {
    let (mut sim, slot) = alone(&[(1, slot::MAIN), (ROBE, slot::ARMOR)]);
    let bag = &mut sim.world.player_mut(slot).bag;
    for &(item, plus) in items {
        let uid = bag.add(item);
        (0..plus).for_each(|_| bag.enhance(uid));
    }
    while !bag.is_full() {
        bag.add(LEATHER);
    }
    sim.advance();
    (sim, slot)
}

fn loose(sim: &Sim, slot: u16) -> Vec<ItemStack> {
    sim.world.player(slot).bag.loose().cloned().collect()
}

#[test]
fn a_full_bag_sells_its_cheapest_plain_item_for_half() {
    // 가장 싼 것은 강화한 무명옷과 낀 무명옷이지만 팔지 않는다.
    let (mut sim, slot) = full(&[(NECKLACE, 0), (ROBE, 1), (QUILTED, 0)]);
    let id = id_of(&sim, slot);
    let before = loose(&sim, slot);
    sim.world.give_item(slot, NECKLACE);
    let msgs = sim.tick(id);
    let after = loose(&sim, slot);
    let new = after.last().unwrap();
    assert!(matches!(msgs[0], ServerMsg::Inventory { .. }));
    assert_eq!(
        msgs[1..3],
        [
            ServerMsg::AutoSold {
                item: QUILTED,
                plus: 0,
                gold: 30
            },
            ServerMsg::Loot {
                uid: new.uid,
                item: NECKLACE
            },
        ]
    );
    assert!(matches!(msgs[3], ServerMsg::Stats { gold: 30, .. }));
    assert_eq!(after.len(), before.len());
    let kept = before.iter().filter(|stack| stack.item != QUILTED);
    assert!(kept.eq(&after[..after.len() - 1]));
}

#[test]
fn the_new_item_is_sold_when_nothing_plain_is_cheaper() {
    // 값이 같은 가죽 갑옷이 있거나, 싼 것은 모두 강화했거나.
    for (items, new, gold) in [
        (&[][..], LEATHER, 75),
        (&[], ROBE, 10),
        (&[(ROBE, 1), (QUILTED, 3)], QUILTED, 30),
        (&[(ROBE, 1); 30], NECKLACE, 120),
    ] {
        let (mut sim, slot) = full(items);
        let id = id_of(&sim, slot);
        let before = loose(&sim, slot);
        let next_uid = sim.player(id).bag.next_uid();
        sim.world.give_item(slot, new);
        let msgs = sim.tick(id);
        let sold = ServerMsg::AutoSold {
            item: new,
            plus: 0,
            gold,
        };
        assert_eq!(msgs[0], sold);
        assert!(matches!(msgs[1], ServerMsg::Stats { gold: g, .. } if g == gold));
        assert_eq!(msgs.len(), 2, "가방은 그대로라 다시 보내지 않는다");
        assert_eq!(loose(&sim, slot), before);
        assert_eq!(sim.player(id).bag.next_uid(), next_uid);
    }
}
