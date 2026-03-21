use std::collections::HashSet;

use rand::SeedableRng;

use super::*;
use crate::map::Pos;
use crate::rules::SWAP;
use crate::rules::tests::RULES;
use crate::testing::{Fake, stack};

const PLAZA: Pos = (128, 128);
const GLAIVE: u8 = 1;
/// 무쇠 언월도. 나무 언월도보다 낫다.
const IRON_GLAIVE: u8 = 2;
/// 11레벨부터 드는 청동 언월도.
const BRONZE_GLAIVE: u8 = 3;
const WOODEN_KATANA: u8 = 7;
const COTTON_ROBE: u8 = 55;

/// 볼일이 끝날 때까지 서버가 모두 들어준다고 하고 한 일을 모은다.
fn run_errands(fake: &mut Fake, wants_spare: bool) -> Vec<ClientMsg> {
    let mut errands = Errands::new(wants_spare);
    let mut rng = SmallRng::seed_from_u64(3);
    let mut done = Vec::new();
    while let Some(msg) = errands.next(fake.scene(), &mut rng) {
        obey(fake, &msg);
        done.push(msg);
        assert!(done.len() < 100, "{done:?}");
    }
    assert!(errands.is_done());
    done
}

fn obey(fake: &mut Fake, msg: &ClientMsg) {
    let rules = &*RULES;
    let find = |items: &[ItemStack], uid| items.iter().position(|s| s.uid == uid).unwrap();
    match *msg {
        ClientMsg::Buy { entry, count } => {
            let entry = rules.shop.entry(entry).unwrap();
            fake.gold -= entry.price * u32::from(count);
            match entry.goods {
                Goods::HpPotion => fake.potions[0] += count,
                Goods::MpPotion => fake.potions[1] += count,
                Goods::Item { item } => {
                    let uid = fake.items.iter().map(|s| s.uid).max().unwrap() + 1;
                    fake.items.push(stack(uid, item, slot::BAG));
                }
            }
        }
        ClientMsg::Sell { uid } => {
            let sold = fake.items.remove(find(&fake.items, uid));
            assert_eq!(sold.slot, slot::BAG);
            fake.gold += rules.item(sold.item).unwrap().sell_price;
        }
        ClientMsg::Equip { uid, slot: to } => {
            let at = find(&fake.items, uid);
            let from = fake.items[at].slot;
            if from != slot::BAG {
                return fake.turn(from.max(to));
            }
            assert!(
                rules
                    .item(fake.items[at].item)
                    .unwrap()
                    .fits(to, &fake.boons)
            );
            for stack in fake.items.iter_mut().filter(|stack| stack.slot == to) {
                stack.slot = slot::BAG;
            }
            fake.items[at].slot = to;
        }
        ClientMsg::Unequip { uid } => {
            let at = find(&fake.items, uid);
            assert_ne!(fake.items[at].slot, slot::MAIN);
            fake.items[at].slot = slot::BAG;
        }
        ClientMsg::Enhance { uid } => {
            let at = find(&fake.items, uid);
            let stack = &mut fake.items[at];
            fake.gold -= rules.enhance_cost(stack.item, stack.plus).unwrap();
            stack.plus += 1;
        }
        _ => panic!("{msg:?}"),
    }
    fake.update();
}

fn in_slot(fake: &Fake, slot: u8) -> Option<u8> {
    let mut worn = fake.items.iter().filter(|stack| stack.slot == slot);
    worn.next().map(|stack| stack.item)
}

#[test]
fn better_finds_are_worn_and_the_rest_is_sold() {
    let mut fake = Fake::new(GLAIVE, 1, PLAZA);
    let finds = [IRON_GLAIVE, BRONZE_GLAIVE, COTTON_ROBE, WOODEN_KATANA];
    let loose = finds.iter().zip(2..);
    fake.items
        .extend(loose.map(|(&item, uid)| stack(uid, item, slot::BAG)));
    fake.update();
    run_errands(&mut fake, true);
    assert_eq!(in_slot(&fake, slot::MAIN), Some(IRON_GLAIVE));
    assert_eq!(in_slot(&fake, slot::ARMOR), Some(COTTON_ROBE));
    assert_eq!(in_slot(&fake, slot::SPARE), Some(WOODEN_KATANA));
    assert_eq!(
        in_slot(&fake, slot::BAG),
        Some(BRONZE_GLAIVE),
        "나중에 낀다"
    );
    assert!(fake.potions[0] > 0, "판 돈으로 물약을 산다");
}

#[test]
fn a_fortune_buys_potions_a_spare_weapon_armor_and_enhancements() {
    for wants_spare in [true, false] {
        let mut fake = Fake::new(GLAIVE, 20, PLAZA);
        fake.gold = 20_000;
        fake.update();
        run_errands(&mut fake, wants_spare);
        assert_eq!(fake.potions, WANTED_POTIONS);
        let spare = in_slot(&fake, slot::SPARE);
        let kind = spare.map(|item| RULES.weapon_of(item).unwrap().id);
        assert_eq!(kind.is_some(), wants_spare);
        assert_ne!(kind, Some(GLAIVE));
        for slot in [slot::MAIN, slot::ARMOR] {
            let worn = fake.items.iter().find(|stack| stack.slot == slot).unwrap();
            assert_eq!((worn.plus, worn.slot), (WANTED_PLUS, slot));
            assert_eq!(RULES.item(worn.item).unwrap().tier, 2);
        }
    }
}

#[test]
fn every_open_slot_gets_a_weapon_of_its_own_kind() {
    let mut fake = Fake::new(GLAIVE, 1, PLAZA);
    fake.boons.slots = 2;
    // 카타나 둘과 활, 오브, 지팡이.
    let finds = [WOODEN_KATANA, 8, 37, 43, 31].into_iter().zip(2..);
    fake.items
        .extend(finds.map(|(item, uid)| stack(uid, item, slot::BAG)));
    fake.greet(&[0; 9]);
    // 예비 무기를 갖추지 않는 봇도 은혜로 얻은 칸은 채운다.
    run_errands(&mut fake, false);
    let sheaths = [slot::SPARE, slot::EXTRA, slot::EXTRA + 1];
    let held = sheaths.map(|slot| in_slot(&fake, slot));
    assert_eq!(held, [Some(WOODEN_KATANA), Some(37), Some(43)]);

    // 더 높은 단계가 생기면 같은 종류를, 없으면 가장 낮은 것을 바꾼다.
    fake.level = 20;
    fake.items.push(stack(20, 45, slot::BAG));
    fake.items.push(stack(21, 33, slot::BAG));
    fake.update();
    run_errands(&mut fake, false);
    let held = sheaths.map(|slot| in_slot(&fake, slot));
    assert_eq!(held, [Some(33), Some(37), Some(45)]);
}

#[test]
fn the_best_gear_of_a_past_life_waits_in_the_bag() {
    let mut fake = Fake::new(GLAIVE, 1, PLAZA);
    // 21레벨 언월도 여덟과 11레벨 언월도 넷.
    let old = [[5; 8].as_slice(), &[BRONZE_GLAIVE; 4]].concat();
    fake.items.extend(
        (2..)
            .zip(old)
            .map(|(uid, item)| stack(uid, item, slot::BAG)),
    );
    fake.update();
    run_errands(&mut fake, false);
    let kept = |fake: &Fake, item| {
        let mut loose = fake.items.iter().filter(|s| s.slot == slot::BAG);
        loose.by_ref().filter(|stack| stack.item == item).count()
    };
    assert_eq!((kept(&fake, 5), kept(&fake, BRONZE_GLAIVE)), (8, 2));

    // 다시 낄 수 있게 되면 끼고 나머지는 판다.
    fake.level = 11;
    fake.update();
    run_errands(&mut fake, false);
    assert_eq!(in_slot(&fake, slot::MAIN), Some(BRONZE_GLAIVE));
    assert_eq!((kept(&fake, 5), kept(&fake, BRONZE_GLAIVE)), (8, 0));
}

#[test]
fn a_newcomer_without_gold_has_nothing_to_do() {
    let mut fake = Fake::new(GLAIVE, 1, PLAZA);
    assert_eq!(run_errands(&mut fake, true), []);
}

#[tokio::test(start_paused = true)]
async fn a_townie_keeps_doing_everything_the_rules_allow() {
    let mut fake = Fake::new(GLAIVE, 20, PLAZA);
    (fake.gold, fake.boons.slots) = (100_000, 1);
    fake.greet(&[0; 9]);
    fake.neighbor(5, (127, 127), 100);
    let rng = SmallRng::seed_from_u64(1);
    let mut townie = Townie::new(Place::Town, Pilgrim::new(true), rng);
    let mut done = HashSet::new();
    let mut moved = false;
    for _ in 0..3_000 {
        tokio::time::advance(Duration::from_millis(100)).await;
        fake.walk(townie.next_dir(fake.scene()));
        assert!(in_town(fake.at));
        let Some(msg) = townie.next_act(fake.scene()) else {
            continue;
        };
        done.insert(std::mem::discriminant(&msg));
        match msg {
            ClientMsg::Swap { slot } => {
                fake.turn(slot);
                townie.arms.accepted(SWAP, Duration::from_millis(1500));
            }
            ClientMsg::Block { ref name, on } => assert_eq!((name.as_str(), on), ("봇5", true)),
            // 30레벨이 아니라 될 리 없는 환생도 청해 본다.
            ClientMsg::Rebirth { .. } => {}
            ref deal => {
                let worn = |uid| {
                    let mut worn = fake.items.iter().filter(|s| s.slot != slot::BAG);
                    worn.any(|stack| stack.uid == uid)
                };
                moved |= matches!(*deal, ClientMsg::Equip { uid, .. } if worn(uid));
                obey(&mut fake, deal);
            }
        }
    }
    // 사기, 팔기, 강화, 갈아입기, 벗기, 교체, 차단, 환생.
    assert_eq!(done.len(), 8);
    assert!(moved, "낀 무기를 손으로 옮기기도 한다");
}
