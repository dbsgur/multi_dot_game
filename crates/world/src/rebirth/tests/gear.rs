//! 환생할 때의 장비.

use super::*;
use crate::world::testing::check_gear;

/// 무기 번호와 강화로 적은 카타나: 먹구름+6, 무쇠+3(공격력 10), 나무+10(공격력 14).
const STORM: (u8, u8) = (12, 6);
const IRON: (u8, u8) = (8, 3);
const WOOD: (u8, u8) = (7, 10);

/// 환생시키고 장비마다 (uid, 칸), 가방에 든 수를 돌려준다. 거절되면 그 이유.
fn reborn(gear: &[(u8, u8, u8)]) -> Result<(Vec<(u32, u8)>, usize), u8> {
    let mut sim = Sim::new();
    let id = sim.join(elder(gear, slots(3)));
    let placed = sim.player(id).bag.items() == stacks(gear);
    assert!(placed, "들어오면서 바뀌지 않아야 한다");
    sim.advance();
    sim.rebirth(id, boon::SPEED, 0);
    let msgs = sim.tick(id);
    if let Some(&code) = refusals(&msgs).first() {
        return Err(code);
    }
    let loot = |msg: &ServerMsg| matches!(msg, ServerMsg::Loot { .. });
    assert!(!msgs.iter().any(loot), "새로 받은 무기는 줍지 않았다");
    check_gear(sim.player(id));
    let bag = &sim.player(id).bag;
    let places = bag.items().iter().map(|stack| (stack.uid, stack.slot));
    Ok((places.collect(), bag.loose().count()))
}

/// 낀 것만 (uid, 칸).
fn worn(gear: &[(u8, u8, u8)]) -> Vec<(u32, u8)> {
    let (mut all, _) = reborn(gear).unwrap();
    all.retain(|&(_, slot)| slot != slot::BAG);
    all.sort_unstable_by_key(|&(_, slot)| slot);
    all
}

/// 먹구름 카타나+6, 서리 오브, 나무 쌍칼, 3단계 갑옷과 장신구를 낀 사람.
fn dressed() -> Vec<(u8, u8, u8)> {
    vec![
        (STORM.0, STORM.1, slot::MAIN),
        (47, 0, slot::SPARE),
        (13, 0, slot::EXTRA),
        (59, 0, slot::ARMOR),
        (65, 0, slot::ACCESSORY),
    ]
}

#[test]
fn the_strongest_first_level_weapon_of_the_same_kind_comes_to_the_hand() {
    let mut gear = dressed();
    gear.push((IRON.0, IRON.1, slot::BAG));
    gear.push((WOOD.0, WOOD.1, slot::BAG));
    gear.extend(vec![(1, 0, slot::BAG); 10]);
    assert_eq!(worn(&gear), [(7, slot::MAIN), (3, slot::EXTRA)]);
    assert_eq!(reborn(&gear).unwrap().1, 15);
}

#[test]
fn a_new_wooden_one_is_given_when_there_is_none() {
    let mut gear = dressed();
    gear.extend(vec![(1, 0, slot::BAG); 12]);
    let (all, loose) = reborn(&gear).unwrap();
    assert_eq!(loose, 16);
    assert_eq!(all.last(), Some(&(100, slot::MAIN)), "새 번호로 받는다");
    let mut sim = Sim::new();
    let id = sim.join(elder(&gear, slots(3)));
    sim.advance();
    sim.rebirth(id, boon::SPEED, 0);
    let bag = &sim.player(id).bag;
    assert_eq!((bag.hand().item, bag.hand().plus), (7, 0));
    assert_eq!(bag.next_uid(), 101);
}

#[test]
fn a_weaker_one_in_hand_goes_to_the_bag_and_counts() {
    let gear = |loose: usize| {
        let mut gear = vec![(7, 2, slot::MAIN), (WOOD.0, WOOD.1, slot::SPARE)];
        gear.extend(vec![(55, 0, slot::BAG); loose]);
        gear
    };
    assert_eq!(reborn(&gear(30)).err(), Some(reject::INVENTORY_FULL));
    let (all, loose) = reborn(&gear(29)).unwrap();
    assert_eq!((all[0], all[1]), ((1, slot::BAG), (2, slot::MAIN)));
    assert_eq!(loose, 30);
}

#[test]
fn it_may_come_from_any_slot_and_leaves_that_slot_empty() {
    let extra = slot::EXTRA + 1;
    for from in [slot::SPARE, slot::EXTRA, extra] {
        let gear = [
            (STORM.0, STORM.1, slot::MAIN),
            (WOOD.0, WOOD.1, from),
            (IRON.0, IRON.1, slot::BAG),
        ];
        assert_eq!(worn(&gear), [(2, slot::MAIN)], "{from}번 칸");
    }
    // 더 약한 1레벨 무기는 끼고 있던 칸에 남는다.
    let gear = [
        (STORM.0, STORM.1, slot::MAIN),
        (IRON.0, IRON.1, slot::SPARE),
        (WOOD.0, WOOD.1, extra),
        (43, 0, slot::EXTRA),
    ];
    let expected = [(3, slot::MAIN), (2, slot::SPARE), (4, slot::EXTRA)];
    assert_eq!(worn(&gear), expected);
    // 센 것이 이미 손에 있으면 아무것도 움직이지 않는다.
    let gear = [
        (WOOD.0, WOOD.1, slot::MAIN),
        (IRON.0, IRON.1, slot::SPARE),
        (56, 0, slot::ARMOR),
        (62, 0, slot::ACCESSORY),
    ];
    let same: Vec<_> = (1..).zip([1, 2, 3, 4]).collect();
    assert_eq!(worn(&gear), same);
}

#[test]
fn equals_are_told_apart_by_their_number() {
    // 나무 카타나+3과 무쇠 카타나+0은 공격력이 모두 7이다.
    let (wood, iron) = ((7, 3), (8, 0));
    for (first, second) in [(wood, iron), (iron, wood)] {
        let gear = [
            (STORM.0, STORM.1, slot::MAIN),
            (first.0, first.1, slot::BAG),
            (second.0, second.1, slot::SPARE),
        ];
        assert_eq!(worn(&gear), [(2, slot::MAIN), (3, slot::SPARE)]);
    }
    let gear = [(7, 3, slot::BAG), (8, 0, slot::MAIN)];
    assert_eq!(worn(&gear), [(1, slot::MAIN)]);
}
