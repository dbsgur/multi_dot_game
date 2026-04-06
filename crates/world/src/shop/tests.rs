use protocol::ClientMsg::{self, Buy, Enhance, Sell};
use protocol::ItemStack;

use super::*;
use crate::Pos;
use crate::data::GameData;
use crate::player::CharacterSave;
use crate::world::testing::{Sim, refusals};

/// 상점의 번호: 물약 둘, 나무 언월도(30골드), 청동 언월도(600골드).
const HP: u8 = 1;
const MP: u8 = 2;
const GLAIVE: u8 = 3;
const BRONZE: u8 = 4;

const ROBE: u8 = 55;

/// 마을에 선, 언월도를 손에 든 사람. `items`는 (장비 번호, 강화, 칸)이고 uid는 2부터다.
fn shopper(gold: u32, items: &[(u8, u16, u8)]) -> (Sim, u16) {
    let mut sim = Sim::new();
    let worn = (1, 0, slot::MAIN);
    let all = std::iter::once(&worn).chain(items).zip(1..);
    let id = sim.join(CharacterSave {
        level: 30,
        pos: Some(Pos::new(120, 120)),
        gold,
        items: all
            .map(|(&(item, plus, slot), uid)| ItemStack {
                uid,
                item,
                plus,
                slot,
            })
            .collect(),
        ..CharacterSave::new_guest("가".into(), 1)
    });
    sim.advance_by(2);
    (sim, id)
}

/// 거절되었고 아무것도 바뀌지 않았는지 보고 이유를 돌려준다.
fn refused(sim: &mut Sim, id: u16, msg: ClientMsg) -> u8 {
    let mut before = sim.world.save(id).unwrap();
    let msgs = sim.ask(id, msg.clone());
    let after = sim.world.save(id).unwrap();
    // 그 사이 저절로 회복한 것은 상관없다.
    (before.hp, before.mp) = (after.hp, after.mp);
    assert_eq!(before, after, "{msg:?}");
    let codes = refusals(&msgs);
    assert_eq!(codes.len(), 1, "{msg:?} {msgs:?}");
    codes[0]
}

#[test]
fn a_weapon_is_paid_for_and_put_in_the_bag() {
    let (mut sim, id) = shopper(70, &[]);
    let msgs = sim.ask(
        id,
        Buy {
            entry: GLAIVE,
            count: 1,
        },
    );
    let bought = ItemStack {
        uid: 2,
        item: 1,
        plus: 0,
        slot: slot::BAG,
    };
    let items = sim.player(id).bag.items();
    assert_eq!(items[1], bought);
    let items = items.to_vec();
    assert_eq!(msgs[0], ServerMsg::Inventory { items });
    assert!(matches!(msgs[1], ServerMsg::Stats { gold: 40, .. }));
    let buy = |entry, count| Buy { entry, count };
    sim.ask(id, buy(GLAIVE, 1));
    assert_eq!(sim.player(id).bag.items()[2].uid, 3);
    assert_eq!(sim.player(id).gold, 10);
    assert_eq!(
        refused(&mut sim, id, buy(GLAIVE, 1)),
        reject::NOT_ENOUGH_GOLD
    );
}

#[test]
fn potions_are_sold_by_the_handful_up_to_ninety_nine() {
    let (mut sim, id) = shopper(1000, &[]);
    let buy = |entry, count| Buy { entry, count };
    assert_eq!(sim.player(id).hp_potion, 5);
    sim.ask(id, buy(HP, 94));
    let player = sim.player(id);
    assert_eq!((player.hp_potion, player.gold), (99, 1000 - 94 * 8));
    assert_eq!(refused(&mut sim, id, buy(HP, 1)), reject::POTION_FULL);
    assert_eq!(refused(&mut sim, id, buy(MP, 100)), reject::POTION_FULL);
    assert_eq!(refused(&mut sim, id, buy(MP, 255)), reject::POTION_FULL);
    assert_eq!(refused(&mut sim, id, buy(MP, 32)), reject::NOT_ENOUGH_GOLD);
    sim.ask(id, buy(MP, 31));
    let player = sim.player(id);
    assert_eq!((player.mp_potion, player.gold), (31, 0));
    assert!(sim.ask(id, buy(MP, 0)).is_empty(), "0개는 아무 일도 아니다");
}

#[test]
fn the_shop_sells_only_what_it_has_one_item_at_a_time() {
    let (mut sim, id) = shopper(u32::MAX, &[]);
    for (entry, count) in [(0, 1), (23, 1), (255, 1), (GLAIVE, 0), (GLAIVE, 2)] {
        let code = refused(&mut sim, id, Buy { entry, count });
        assert_eq!(code, reject::NOT_FOUND, "{entry} {count}");
    }
    for _ in 0..GameData::load().bag_size {
        sim.ask(
            id,
            Buy {
                entry: BRONZE,
                count: 1,
            },
        );
    }
    let full = Buy {
        entry: BRONZE,
        count: 1,
    };
    assert_eq!(refused(&mut sim, id, full), reject::INVENTORY_FULL);
    let potion = Buy {
        entry: MP,
        count: 9,
    };
    sim.ask(id, potion);
    assert_eq!(sim.player(id).mp_potion, 9, "물약은 가방 칸을 쓰지 않는다");
}

#[test]
fn only_what_is_in_the_bag_can_be_sold() {
    let (mut sim, id) = shopper(
        5,
        &[
            (7, 0, slot::SPARE),
            (ROBE, 0, slot::ARMOR),
            (ROBE, 0, slot::BAG),
            (3, 7, slot::BAG),
        ],
    );
    for uid in [0, 1, 2, 3, 6] {
        assert_eq!(refused(&mut sim, id, Sell { uid }), reject::NOT_FOUND);
    }
    let msgs = sim.ask(id, Sell { uid: 4 });
    assert!(matches!(msgs[0], ServerMsg::Inventory { .. }));
    assert_eq!(sim.player(id).gold, 25);
    assert_eq!(
        refused(&mut sim, id, Sell { uid: 4 }),
        reject::NOT_FOUND,
        "두 번 팔 수 없다"
    );
    sim.ask(id, Sell { uid: 5 });
    assert_eq!(sim.player(id).gold, 175, "강화해도 판매가는 같다");
    // 판 장비의 번호는 다시 쓰지 않는다.
    sim.ask(
        id,
        Buy {
            entry: GLAIVE,
            count: 1,
        },
    );
    assert_eq!(sim.player(id).bag.items().last().unwrap().uid, 6);
}

#[test]
fn selling_never_overflows_the_purse() {
    let (mut sim, id) = shopper(u32::MAX - 7, &[(ROBE, 0, slot::BAG)]);
    sim.ask(id, Sell { uid: 2 });
    assert_eq!(sim.player(id).gold, u32::MAX);
}

#[test]
fn trade_happens_only_in_town() {
    let (mut sim, id) = shopper(10_000, &[(ROBE, 0, slot::BAG)]);
    let everything = [
        Buy {
            entry: HP,
            count: 1,
        },
        Buy {
            entry: GLAIVE,
            count: 1,
        },
        Sell { uid: 2 },
        Enhance { uid: 1 },
    ];
    let mut save = sim.leave(id);
    save.pos = Some(Pos::new(103, 120));
    let outside = sim.join(save.clone());
    sim.advance_by(2);
    for msg in everything.clone() {
        assert_eq!(refused(&mut sim, outside, msg), reject::OUT_OF_RANGE);
    }
    sim.leave(outside);
    save.pos = Some(Pos::new(104, 120));
    let inside = sim.join(save);
    sim.advance_by(2);
    for msg in everything {
        assert!(refusals(&sim.ask(inside, msg)).is_empty());
    }
}

#[test]
fn enhancing_costs_more_each_time_and_is_told_after_the_bag() {
    // 1단계 언월도: 30 × (강화 + 1). 처음 셋은 꼭 성공한다.
    let (mut sim, id) = shopper(30 + 60 + 90 + 119, &[]);
    let mut gold = sim.player(id).gold;
    for plus in 1..=3 {
        let atk = sim.player(id).stats.atk;
        let msgs = sim.ask(id, Enhance { uid: 1 });
        gold -= 30 * u32::from(plus);
        assert_eq!(sim.player(id).gold, gold);
        assert_eq!(sim.player(id).stats.atk, atk + 1);
        let items = sim.player(id).bag.items().to_vec();
        assert_eq!(items[0].plus, plus);
        // 손에 든 것이라 겉모습도 달라진다. 둘레의 사람들과 함께 가장 먼저 듣는다.
        let shown = ServerMsg::Weapon { id, item: 1, plus };
        assert_eq!(msgs[0], shown);
        assert_eq!(msgs[1], ServerMsg::Inventory { items });
        let told = ServerMsg::Enhanced {
            uid: 1,
            ok: true,
            plus,
        };
        assert_eq!(msgs[2], told);
        assert!(matches!(msgs[3], ServerMsg::Stats { .. }));
    }
    let code = refused(&mut sim, id, Enhance { uid: 1 });
    assert_eq!(code, reject::NOT_ENOUGH_GOLD);
    let code = refused(&mut sim, id, Enhance { uid: 9 });
    assert_eq!(code, reject::NOT_FOUND);
}

#[test]
fn a_failure_costs_only_gold() {
    // 3단계 방패 +9: 500 × 10골드에 15%.
    let (mut sim, id) = shopper(u32::MAX, &[(23, 9, slot::BAG), (23, 999, slot::BAG)]);
    let mut failures = 0;
    loop {
        let before = sim.world.save(id).unwrap();
        let msgs = sim.ask(id, Enhance { uid: 2 });
        let after = sim.world.save(id).unwrap();
        assert_eq!(after.gold, before.gold - 5000);
        let ServerMsg::Enhanced { uid: 2, ok, plus } = msgs[usize::from(msgs.len() == 3)] else {
            panic!("{msgs:?}");
        };
        if ok {
            assert_eq!((plus, after.items[1].plus), (10, 10));
            break;
        }
        assert_eq!(plus, 9);
        assert_eq!(after.items, before.items);
        failures += 1;
    }
    assert!(failures > 0);
    // +10이 끝이 아니다. 끝은 +999다.
    let before = sim.world.save(id).unwrap().gold;
    sim.ask(id, Enhance { uid: 2 });
    assert_eq!(sim.world.save(id).unwrap().gold, before - 5500);
    let code = refused(&mut sim, id, Enhance { uid: 3 });
    assert_eq!(code, reject::MAX_ENHANCE);
}

#[test]
fn the_last_step_costs_a_thousand_times_the_first_and_then_it_ends() {
    // 8단계 일식 쌍칼 +998: 10,000 × 999골드.
    let (mut sim, id) = shopper(u32::MAX, &[(160, 998, slot::BAG)]);
    let slot = sim.world.slot(id).unwrap();
    for tries in 1.. {
        let before = sim.world.save(id).unwrap().gold;
        sim.world.enhance(slot, 2).unwrap();
        let after = sim.world.save(id).unwrap();
        assert_eq!(after.gold, before - 9_990_000);
        if after.items[1].plus == 999 {
            break;
        }
        assert!(tries < 500, "15%인데 500번을 실패함");
    }
    assert_eq!(sim.world.enhance(slot, 2), Err(reject::MAX_ENHANCE));
    // 끝까지 강화한 무기의 공격력: 83 + 올림(83 × 8% × 999).
    let blades = GameData::load().item(160).unwrap();
    assert_eq!(blades.stats(999).atk, 6717);
}

#[test]
fn success_comes_as_often_as_promised() {
    let (mut sim, id) = shopper(0, &[]);
    let slot = sim.world.slot(id).unwrap();
    let rules = &GameData::load().shop.enhance;
    let promised = [1.0, 1.0, 1.0, 0.8, 0.7, 0.6, 0.45, 0.35, 0.25, 0.15];
    // 적힌 것보다 높은 수치에는 마지막 확률이 이어진다.
    let later = [10, 11, 500, 998].map(|plus| (plus, 0.15));
    for (plus, chance) in (0..).zip(promised).chain(later) {
        assert_eq!(rules.chance(plus), Some(chance));
        let mut wins = 0;
        for _ in 0..4000 {
            let mut save = sim.world.save(id).unwrap();
            save.items[0].plus = plus;
            let player = sim.world.player_mut(slot);
            player.gold = 100_000;
            player.bag = crate::bag::Bag::restore(save.items, save.next_uid, 30, &save.boons);
            sim.world.enhance(slot, 1).unwrap();
            wins += u32::from(sim.world.player(slot).bag.hand().plus > plus);
        }
        let off = f64::from(wins) / 4000.0 - chance;
        assert!(off.abs() < 0.03, "+{plus}: {wins} {chance}");
        assert!(chance < 1.0 || wins == 4000);
    }
    assert_eq!(
        [999, 1000, u16::MAX].map(|plus| rules.chance(plus)),
        [None; 3]
    );
}

#[test]
fn worn_gear_can_be_enhanced_and_keeps_the_hp_ratio() {
    let (mut sim, id) = shopper(1000, &[(61, 0, slot::ACCESSORY)]);
    let player = sim.player(id);
    player.hp = player.stats.max_hp / 2;
    let (hp, old) = (player.hp, player.stats);
    sim.world.handle(id, Enhance { uid: 2 });
    let player = sim.player(id);
    assert_eq!(player.stats.max_hp, old.max_hp + 2);
    let expected = hp * player.stats.max_hp / old.max_hp;
    assert_eq!(player.hp, expected);
}

#[test]
fn a_stronger_weapon_in_hand_is_shown_to_everyone_near() {
    let (mut sim, id) = shopper(100_000, &[(61, 0, slot::ACCESSORY)]);
    let watcher = sim.join_at("나", 121, 120);
    sim.advance_by(2);
    let told = |msgs: &[ServerMsg]| {
        let weapons = msgs.iter().filter_map(|msg| match *msg {
            ServerMsg::Weapon {
                id: who,
                item,
                plus,
            } => Some((who, item, plus)),
            _ => None,
        });
        weapons.collect::<Vec<_>>()
    };
    // 손에 든 것이 아니면 겉으로 달라지는 것이 없다.
    let msgs = sim.ask(id, Enhance { uid: 2 });
    assert_eq!(told(&msgs), []);
    assert_eq!(told(sim.last(watcher)), []);
    let mut plus = 0;
    while plus < 3 {
        let msgs = sim.ask(id, Enhance { uid: 1 });
        let now = sim.player(id).bag.hand().plus;
        let news = if now > plus {
            vec![(id, 1, now)]
        } else {
            vec![]
        };
        assert_eq!(told(&msgs), news);
        assert_eq!(told(sim.last(watcher)), news);
        plus = now;
    }
    // 뒤에 온 사람도 같은 수치를 본다.
    let late = sim.join_at("다", 119, 120);
    sim.advance_by(2);
    let seen = sim.clients[&late].others[&id].weapon;
    assert_eq!(seen, (1, 3));
}
