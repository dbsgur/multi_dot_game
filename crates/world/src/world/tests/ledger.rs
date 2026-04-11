use std::collections::BTreeMap;

use protocol::ItemStack;

use super::super::testing::{check_gear, is_ultimate, random_skill};
use super::*;
use crate::Boons;
use crate::data::shop::Goods;
use crate::focus::Focus;

/// 캐릭터가 가진 것.
#[derive(Debug, Clone, PartialEq)]
struct Purse {
    gold: u32,
    potions: [u8; 2],
    /// uid마다 장비 번호와 강화 수치.
    gear: BTreeMap<u32, (u8, u16)>,
}

impl Purse {
    fn of(save: &CharacterSave) -> Self {
        let gear = |stack: &ItemStack| (stack.uid, (stack.item, stack.plus));
        Self {
            gold: save.gold,
            potions: [save.hp_potion, save.mp_potion],
            gear: save.items.iter().map(gear).collect(),
        }
    }
}

/// 일어난 일을 센다. 시험이 정말로 그 일들을 겪었는지 확인한다.
type Seen = BTreeMap<&'static str, u32>;

/// `msg` 하나로 `before`가 `now`가 되었다. 규칙대로 바뀌었거나 아무것도 바뀌지 않아야 한다.
fn check_request(msg: &ClientMsg, before: &CharacterSave, now: &CharacterSave, seen: &mut Seen) {
    let data = GameData::load();
    let (old, new) = (Purse::of(before), Purse::of(now));
    if old == new {
        if before.items != now.items {
            // 끼고 벗는 것은 칸만 바꾼다.
            assert!(matches!(
                msg,
                ClientMsg::Equip { .. }
                    | ClientMsg::Unequip { .. }
                    | ClientMsg::Swap { .. }
                    | ClientMsg::Rebirth { .. }
            ));
            *seen.entry("칸 바꿈").or_default() += 1;
        }
        if before.boons != now.boons {
            assert!(matches!(msg, ClientMsg::Rebirth { .. }));
            *seen.entry("환생").or_default() += 1;
        }
        return;
    }
    let mut expected = old;
    let what = match *msg {
        ClientMsg::Buy { entry, count } => {
            let entry = data.shop.entry(entry).unwrap();
            expected.gold -= entry.price * u32::from(count);
            match entry.goods {
                Goods::HpPotion => expected.potions[0] += count,
                Goods::MpPotion => expected.potions[1] += count,
                Goods::Item(item) => {
                    expected.gear.insert(before.next_uid, (item, 0));
                }
            }
            "삼"
        }
        ClientMsg::Sell { uid } => {
            let stack = before.items.iter().find(|s| s.uid == uid).unwrap();
            assert_eq!(stack.slot, slot::BAG);
            expected.gold += data.item(stack.item).unwrap().sell_price;
            expected.gear.remove(&uid);
            "팖"
        }
        ClientMsg::Enhance { uid } => {
            let (item, plus) = expected.gear.get_mut(&uid).unwrap();
            let tier = data.item(*item).unwrap().tier;
            let base = data.shop.enhance.cost_base[usize::from(tier) - 1];
            expected.gold -= base * (u32::from(*plus) + 1);
            let after = new.gear[&uid].1;
            let ok = after != *plus;
            *plus += u16::from(ok);
            if ok { "강화 성공" } else { "강화 실패" }
        }
        ClientMsg::UsePotion { kind } => {
            expected.potions[usize::from(kind)] -= 1;
            "물약"
        }
        ClientMsg::Rebirth { .. } => {
            // 들 무기가 없으면 들고 있던 종류의 나무 무기 하나를 받는다. 다른 것은 늘지 않는다.
            let held = before.items.iter().find(|s| s.slot == slot::MAIN).unwrap();
            let kind = data.weapon_of(held.item).unwrap().id;
            expected
                .gear
                .insert(before.next_uid, (data.starter(kind).id, 0));
            "환생하며 무기를 받음"
        }
        _ => panic!("{msg:?}가 가진 것을 바꿈"),
    };
    assert_eq!(expected, new, "{msg:?}");
    *seen.entry(what).or_default() += 1;
}

/// 한 틱 동안 알려 준 것(`msgs`)만큼만 `book`이 `now`로 바뀌었는지 본다.
fn check_tick(msgs: &[ServerMsg], book: &Purse, now: &Purse, seen: &mut Seen) {
    let data = GameData::load();
    let mut expected = book.clone();
    let mut sold = Vec::new();
    for msg in msgs {
        match *msg {
            ServerMsg::Reward { gold, .. } => {
                expected.gold += gold;
                *seen.entry("보상").or_default() += 1;
            }
            ServerMsg::AutoSold { item, plus, gold } => {
                assert_eq!((plus, gold), (0, data.item(item).unwrap().sell_price / 2));
                expected.gold += gold;
                sold.push(item);
            }
            ServerMsg::Loot { uid, item } => {
                let again = expected.gear.insert(uid, (item, 0));
                assert_eq!(again, None, "번호를 다시 씀");
                *seen.entry("얻음").or_default() += 1;
            }
            _ => {}
        }
    }
    // 사라진 것은 모두 저절로 팔렸다고 알린 것이다. 가방에 넣지도 않고 판 것은 남는다.
    let missing = expected
        .gear
        .iter()
        .filter(|(uid, _)| !now.gear.contains_key(uid));
    let missing: Vec<_> = missing.map(|(&uid, &stack)| (uid, stack)).collect();
    for (uid, (item, plus)) in missing {
        assert_eq!(plus, 0, "강화한 것이 팔림");
        let at = sold.iter().position(|&id| id == item);
        sold.swap_remove(at.expect("말없이 사라짐"));
        expected.gear.remove(&uid);
        *seen.entry("옛 것을 저절로 팖").or_default() += 1;
    }
    *seen.entry("새 것을 저절로 팖").or_default() += sold.len() as u32;
    assert_eq!(expected, *now);
}

fn random_request(rng: &mut Rng, save: &CharacterSave, weapon: u8, target: u16) -> ClientMsg {
    let uid = match rng.below(10) {
        0 => rng.below(200) as u32,
        _ => save.items[rng.below(save.items.len())].uid,
    };
    let count = match rng.below(3) {
        0 => rng.next() as u8,
        _ => 1,
    };
    let kind = match save.level {
        // 환생할 수 있으면 다른 것을 많이 하기 전에 한다.
        30 if rng.below(4) == 0 => 22,
        _ => rng.below(25),
    };
    match kind {
        0..5 => ClientMsg::Buy {
            entry: rng.below(24) as u8,
            count,
        },
        5..7 => ClientMsg::Sell { uid },
        7..12 => ClientMsg::Equip {
            uid,
            slot: rng.below(13) as u8,
        },
        12..14 => ClientMsg::Unequip { uid },
        14..18 => ClientMsg::Enhance { uid },
        18 => ClientMsg::UsePotion {
            kind: rng.below(3) as u8,
        },
        19 => ClientMsg::Swap {
            slot: rng.below(13) as u8,
        },
        20 => ClientMsg::Step {
            seq: 0,
            dir: rng.below(4) as u8,
        },
        21 => ClientMsg::Skill {
            skill: random_skill(rng, weapon),
            target,
        },
        22 => ClientMsg::Rebirth {
            boon: 1 + rng.below(4) as u8,
            weapon: rng.below(10) as u8,
        },
        _ => ClientMsg::Attack { target },
    }
}

/// 마을 안이나, 먼저 덤비는 몬스터 옆.
fn random_place(rng: &mut Rng) -> Pos {
    match rng.below(3) {
        0 => Pos::new(110 + rng.below(30) as i16, 110 + rng.below(30) as i16),
        _ => Pos::new(59 + rng.below(6) as i16, 117 + rng.below(6) as i16),
    }
}

/// 사고팔기, 끼우기, 강화, 물약, 사냥, 죽음, 환생, 재접속을 마구 섞어도 장비가 복제되거나 사라지지 않고
/// 골드는 쓰고 번 만큼만 바뀐다.
#[test]
fn gear_and_gold_change_only_as_announced() {
    let mut rng = Rng::new(5);
    let monsters: Vec<_> = (0..8)
        .map(|i| (4 + i % 3, 60 + i16::from(i % 4), 118 + i16::from(i / 2)))
        .collect();
    let mut sim = Sim::with_monsters(&monsters);
    let mut ids: Vec<u16> = (0..6u8)
        .map(|i| {
            sim.join(CharacterSave {
                level: 4 + 5 * i,
                pos: Some(random_place(&mut rng)),
                gold: 30_000,
                focus: Focus {
                    counts: [6; 9],
                    band: 0,
                },
                boons: Boons {
                    slots: i,
                    // 절반은 필살기를 자주 쓴다. 대신 많이 환생한 몸이라 좀처럼 쓰러지지 않는다.
                    cooldowns: [90 * (i % 2); 9],
                    ..Boons::default()
                },
                ..CharacterSave::new_guest(format!("p{i}"), 1 + i)
            })
        })
        .collect();
    sim.advance();

    let mut seen = Seen::new();
    let mut requests = 0;
    for _ in 0..15_000 {
        for id in &mut ids {
            for _ in 0..rng.below(9) {
                let before = sim.world.save(*id).unwrap();
                let weapon = sim.player(*id).bag.weapon().id;
                let targets = sim.world.monsters.hittable(before.pos.unwrap(), 2);
                let target = targets.first().map_or(0, |&slot| {
                    let monster = &mut sim.world.monsters.all[usize::from(slot)];
                    if rng.below(40) == 0 {
                        // 금방 잡히게 해서 보상을 자주 받는다.
                        monster.hp = 1;
                    }
                    monster.id
                });
                let msg = random_request(&mut rng, &before, weapon, target);
                sim.world.handle(*id, msg.clone());
                check_request(&msg, &before, &sim.world.save(*id).unwrap(), &mut seen);
                requests += 1;
            }
        }
        let mut books: Vec<_> = ids
            .iter()
            .map(|&id| Purse::of(&sim.world.save(id).unwrap()))
            .collect();

        // 장비가 자주 나오게 하는 것 말고는 진짜로 잡았을 때와 같다.
        let kind = &sim.world.data.monsters[rng.below(9)];
        let [hitter, helper, lucky] = std::array::from_fn(|_| ids[rng.below(ids.len())]);
        let damage = vec![(hitter, 1 + rng.below(kind.hp as usize) as u32)];
        sim.world.pay_out(kind, damage, &[helper]);
        if rng.below(4) == 0 {
            let slot = sim.world.slot(lucky).unwrap();
            let (tier, grade) = (1 + rng.below(8) as u8, rng.below(3) as u8);
            let item = sim.world.pick_item(slot, tier, grade);
            sim.world.give_item(slot, item);
        }

        if rng.below(10) == 0 {
            // 얻은 것을 알리기도 전에 나갔다 들어온다.
            let who = rng.below(ids.len());
            let mut save = sim.world.save(ids[who]).unwrap();
            assert_eq!(sim.leave(ids[who]), save);
            // 다쳐서 들어오면 물약도 마시고 죽기도 한다.
            (save.hp, save.mp) = (1 + rng.below(5) as u32, 0);
            save.pos = Some(random_place(&mut rng));
            // 환생이 쌓여 몬스터가 못 이길 만큼 단단해지지 않게, 끝없이 쌓이는 것은 비운다.
            save.boons.powers = [0; 9];
            save.boons.cooldowns = [90 * (who as u8 % 2); 9];
            if rng.below(4) == 0 {
                // 환생할 수 있게 한다.
                (save.level, save.exp, save.focus.band) = (30, 0, 0);
                save.pos = Some(Pos::new(128, 128));
                if rng.below(2) == 0 {
                    // 무기는 1레벨이 못 드는 것 하나만 남긴다.
                    let data = &sim.world.data;
                    save.items.retain(|stack| {
                        stack.slot == slot::MAIN || data.weapon_of(stack.item).is_none()
                    });
                    let hand = save.items.iter_mut().find(|stack| stack.slot == slot::MAIN);
                    let hand = hand.unwrap();
                    let kind = data.item(hand.item).unwrap().kind;
                    let same = data.items().iter().filter(|item| item.kind == kind);
                    hand.item = same.max_by_key(|item| item.level).unwrap().id;
                }
            }
            books[who] = Purse::of(&save);
            ids[who] = sim.join(save.clone());
            let back = sim.world.save(ids[who]).unwrap();
            assert_eq!((back.items, back.next_uid), (save.items, save.next_uid));
            *seen.entry("재접속").or_default() += 1;
        }

        sim.advance();
        for (&id, book) in ids.iter().zip(&books) {
            let save = sim.world.save(id).unwrap();
            check_tick(sim.last(id), book, &Purse::of(&save), &mut seen);
            check_gear(sim.player(id));
            assert_eq!(sim.clients[&id].items, save.items, "화면의 가방");
            assert!(save.hp_potion <= 99 && save.mp_potion <= 99);
            for msg in sim.last(id) {
                let what = match msg {
                    ServerMsg::Death { id: own } if *own == id => "죽음",
                    ServerMsg::Death { id: other } if !ids.contains(other) => "사냥",
                    ServerMsg::SkillFx { src, skill, .. } if *src == id && is_ultimate(*skill) => {
                        "필살기"
                    }
                    _ => continue,
                };
                *seen.entry(what).or_default() += 1;
            }
        }
    }
    assert!(requests > 200_000);
    assert_eq!(seen.len(), 16, "{seen:?}");
    assert!(seen.values().all(|&times| times > 50), "{seen:?}");
}
