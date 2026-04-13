//! 환생할 때의 장비. 아무것도 벗지 않는다.

use super::*;
use crate::world::testing::check_gear;

/// 먹구름 카타나+6, 서리 오브, 나무 쌍칼, 3단계 갑옷과 장신구를 끼고 가방에 무기 둘을 둔 사람.
fn dressed() -> Vec<(u8, u8, u8)> {
    vec![
        (12, 6, slot::MAIN),
        (47, 0, slot::SPARE),
        (13, 0, slot::EXTRA),
        (59, 0, slot::ARMOR),
        (65, 0, slot::ACCESSORY),
        (8, 3, slot::BAG),
        (7, 10, slot::BAG),
    ]
}

/// `gear`를 가진 30레벨이 환생한 뒤.
fn reborn(gear: &[(u8, u8, u8)]) -> (Sim, u16) {
    let mut sim = Sim::new();
    let id = sim.join(elder(gear, slots(3)));
    assert_eq!(sim.player(id).bag.items(), stacks(gear));
    sim.advance();
    sim.rebirth(id, boon::SPEED, 0);
    assert!(refusals(&sim.tick(id)).is_empty());
    assert_eq!(sim.player(id).level, 1);
    (sim, id)
}

#[test]
fn everything_stays_where_it_was() {
    let gear = dressed();
    let (mut sim, id) = reborn(&gear);
    check_gear(sim.player(id));
    let bag = &sim.player(id).bag;
    assert_eq!(bag.items(), stacks(&gear), "끼던 것도 가방의 것도 그대로다");
    assert_eq!(bag.next_uid(), 100, "새로 받는 무기는 없다");
    assert_eq!((bag.hand().item, bag.hand().plus), (12, 6));
}

#[test]
fn gear_above_the_new_level_still_counts() {
    let gear = dressed();
    let needed = |item: u8| GameData::load().item(item).unwrap().level;
    assert!(needed(12) > 1 && needed(59) > 1 && needed(65) > 1);
    let (mut sim, id) = reborn(&gear);
    let bare = [(7, 0, slot::MAIN)];
    let (mut other, plain) = reborn(&bare);
    let (worn, unworn) = (sim.player(id).stats, other.player(plain).stats);
    assert!(worn.atk > unworn.atk && worn.def > unworn.def && worn.max_hp > unworn.max_hp);
}

#[test]
fn it_is_still_worn_after_coming_back_and_can_be_changed() {
    let (mut sim, id) = reborn(&dressed());
    let save = sim.leave(id);
    let id = sim.join(save.clone());
    assert_eq!(sim.player(id).bag.items(), save.items);
    sim.advance();
    // 가방의 무쇠 카타나와 손의 먹구름 카타나를 바꿨다가 되돌린다.
    for uid in [6, 1] {
        let msg = protocol::ClientMsg::Equip {
            uid,
            slot: slot::MAIN,
        };
        assert!(refusals(&sim.ask(id, msg)).is_empty());
        assert_eq!(sim.player(id).bag.hand().uid, uid);
    }
    check_gear(sim.player(id));
}
