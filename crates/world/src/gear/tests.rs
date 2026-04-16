use protocol::ClientMsg::{Equip, Sell, Unequip};
use protocol::{ItemStack, ServerMsg, slot};

use super::*;
use crate::data::GameData;
use crate::player::CharacterSave;
use crate::world::testing::{Sim, check_gear, hits, refusals};
use crate::{Pos, TICKS_PER_SEC};

const FOX: u8 = 7;
/// 나무 언월도, 나무 카타나, 11레벨부터 드는 청동 카타나, 버들 지팡이.
const GLAIVE: u8 = 1;
const KATANA: u8 = 7;
const BRONZE_KATANA: u8 = 9;
const WAND: u8 = 31;
/// 무명옷과 누빔옷, 도토리 목걸이.
const ROBE: u8 = 55;
const QUILTED: u8 = 56;
const NECKLACE: u8 = 61;

/// 싸울 상대가 없는 곳에 선 10레벨. 장비는 (장비 번호, 칸)이고 uid는 1부터다.
fn wearing(items: &[(u8, u8)]) -> (Sim, u16) {
    let mut sim = Sim::with_monsters(&[(FOX, 91, 90)]);
    sim.hold_monsters();
    let id = sim.join_with("가", 10, items, 90, 90);
    sim.advance_by(5);
    (sim, id)
}

/// 장비마다 (uid, 칸).
fn places(sim: &mut Sim, id: u16) -> Vec<(u32, u8)> {
    let items = sim.player(id).bag.items();
    items.iter().map(|stack| (stack.uid, stack.slot)).collect()
}

fn equip(uid: u32, slot: u8) -> protocol::ClientMsg {
    Equip { uid, slot }
}

/// 가방을 끝까지 채운다.
fn stuff(sim: &mut Sim, id: u16) {
    while !sim.player(id).bag.is_full() {
        sim.player(id).bag.add(ROBE);
    }
}

#[test]
fn putting_on_gear_trades_places_with_what_was_worn() {
    let (mut sim, id) = wearing(&[
        (GLAIVE, slot::MAIN),
        (ROBE, slot::ARMOR),
        (QUILTED, slot::BAG),
        (NECKLACE, slot::BAG),
        (KATANA, slot::BAG),
        (WAND, slot::BAG),
    ]);
    let bare = sim.player(id).stats;
    let msgs = sim.ask(id, equip(3, slot::ARMOR));
    let (main, armor, bag) = (slot::MAIN, slot::ARMOR, slot::BAG);
    assert_eq!(
        places(&mut sim, id),
        [
            (1, main),
            (2, bag),
            (3, armor),
            (4, bag),
            (5, bag),
            (6, bag)
        ]
    );
    let now = sim.player(id).stats;
    assert_eq!((now.def, now.max_hp), (bare.def + 2, bare.max_hp + 10));
    let dressed = ServerMsg::Gear {
        id,
        armor: QUILTED,
        accessory: 0,
    };
    assert_eq!(msgs[0], dressed, "갈아입은 옷이 보인다");
    assert!(matches!(msgs[1], ServerMsg::Inventory { .. }));
    assert!(matches!(msgs[2], ServerMsg::Stats { def, .. } if def == now.def));
    assert_eq!(msgs.len(), 3, "손에 든 것은 그대로다: {msgs:?}");

    // 빈칸에 끼면 가방에서만 빠진다.
    sim.ask(id, equip(4, slot::ACCESSORY));
    sim.ask(id, equip(5, slot::SPARE));
    assert_eq!(
        places(&mut sim, id)[3..5],
        [(4, slot::ACCESSORY), (5, slot::SPARE)]
    );
    sim.ask(id, equip(6, slot::SPARE));
    assert_eq!(places(&mut sim, id)[4..], [(5, bag), (6, slot::SPARE)]);
    assert!(sim.ask(id, equip(6, slot::SPARE)).is_empty(), "이미 꼈다");
}

#[test]
fn a_new_weapon_in_hand_is_seen_by_everyone_near() {
    let (mut sim, id) = wearing(&[(GLAIVE, slot::MAIN), (WAND, slot::BAG)]);
    let watcher = sim.join_at("나", 95, 90);
    sim.advance_by(5);
    let target = sim.monster(0).id;
    // 바꾸기 전에 보낸 요청은 새 무기로 나가지 않는다.
    sim.attack(id, target);
    let msgs = sim.ask(id, equip(2, slot::MAIN));
    let weapon = ServerMsg::Weapon {
        id,
        item: WAND,
        plus: 0,
    };
    assert!(msgs.contains(&weapon) && sim.last(watcher).contains(&weapon));
    assert!(hits(&msgs).is_empty());
    assert_eq!(places(&mut sim, id), [(1, slot::BAG), (2, slot::MAIN)]);
    assert_eq!(sim.player(id).bag.weapon().id, 6);
}

#[test]
fn gear_goes_only_where_it_fits_and_only_when_i_am_strong_enough() {
    let (mut sim, id) = wearing(&[
        (GLAIVE, slot::MAIN),
        (BRONZE_KATANA, slot::BAG),
        (ROBE, slot::BAG),
    ]);
    let before = places(&mut sim, id);
    for (msg, code) in [
        (equip(2, slot::MAIN), reject::LEVEL_TOO_LOW),
        (equip(2, slot::SPARE), reject::LEVEL_TOO_LOW),
        (equip(3, slot::MAIN), reject::NOT_FOUND),
        (equip(3, slot::ACCESSORY), reject::NOT_FOUND),
        (equip(3, slot::BAG), reject::NOT_FOUND),
        (equip(1, slot::BAG), reject::NOT_FOUND),
        (equip(3, 9), reject::NOT_FOUND),
        (equip(4, slot::ARMOR), reject::NOT_FOUND),
        (Unequip { uid: 4 }, reject::NOT_FOUND),
        (Unequip { uid: 3 }, reject::NOT_FOUND),
    ] {
        assert_eq!(
            sim.ask(id, msg.clone()),
            [ServerMsg::Reject { code }],
            "{msg:?}"
        );
        assert_eq!(places(&mut sim, id), before);
    }
    sim.player(id).level = 11;
    sim.ask(id, equip(2, slot::SPARE));
    assert_eq!(places(&mut sim, id)[1], (2, slot::SPARE));
}

#[test]
fn the_weapon_in_hand_cannot_be_taken_off() {
    let (mut sim, id) = wearing(&[(GLAIVE, slot::MAIN), (KATANA, slot::SPARE)]);
    assert_eq!(
        refusals(&sim.ask(id, Unequip { uid: 1 })),
        [reject::NOT_FOUND]
    );
    sim.ask(id, Unequip { uid: 2 });
    assert_eq!(places(&mut sim, id), [(1, slot::MAIN), (2, slot::BAG)]);
    // 예비 무기가 없으면 손에 든 것을 예비 칸으로 옮길 수도 없다.
    assert_eq!(
        refusals(&sim.ask(id, equip(1, slot::SPARE))),
        [reject::NO_SPARE]
    );
    assert_eq!(places(&mut sim, id)[0], (1, slot::MAIN));
}

/// 추가 칸이 둘 열린 10레벨. 장비는 (장비 번호, 칸)이고 uid는 1부터다.
fn with_extra_slots(items: &[(u8, u8)]) -> (Sim, u16) {
    let (mut sim, id) = wearing(items);
    let mut save = sim.leave(id);
    save.boons.slots = 2;
    for (stack, &(_, slot)) in save.items.iter_mut().zip(items) {
        stack.slot = slot;
    }
    let id = sim.join(save);
    sim.advance();
    (sim, id)
}

#[test]
fn open_extra_slots_hold_any_weapon_but_add_no_strength() {
    let (extra, next) = (slot::EXTRA, slot::EXTRA + 1);
    let (mut sim, id) = with_extra_slots(&[
        (GLAIVE, slot::MAIN),
        (KATANA, slot::BAG),
        (KATANA, slot::BAG),
        (BRONZE_KATANA, slot::BAG),
        (ROBE, slot::BAG),
    ]);
    let stats = sim.player(id).stats;
    // 닫힌 칸, 없는 칸, 무기가 아닌 것.
    for (msg, code) in [
        (equip(2, next + 1), reject::NOT_FOUND),
        (equip(2, 12), reject::NOT_FOUND),
        (equip(5, extra), reject::NOT_FOUND),
    ] {
        assert_eq!(refusals(&sim.ask(id, msg.clone())), [code], "{msg:?}");
    }
    // 같은 종류를 둘 끼워도 된다.
    sim.ask(id, equip(2, extra));
    sim.ask(id, equip(3, next));
    assert_eq!(places(&mut sim, id)[1..3], [(2, extra), (3, next)]);
    assert_eq!(sim.player(id).stats, stats);

    let save = sim.leave(id);
    let id = sim.join(save.clone());
    assert_eq!(sim.world.save(id).unwrap().items, save.items);

    sim.ask(id, Unequip { uid: 2 });
    assert_eq!(places(&mut sim, id)[1], (2, slot::BAG));
    stuff(&mut sim, id);
    assert_eq!(
        refusals(&sim.ask(id, Unequip { uid: 3 })),
        [reject::INVENTORY_FULL]
    );
}

#[test]
fn the_reborn_wear_gear_above_their_level() {
    let (mut sim, id) = with_extra_slots(&[(GLAIVE, slot::MAIN), (BRONZE_KATANA, slot::BAG)]);
    let needed = GameData::load().item(BRONZE_KATANA).unwrap().level;
    assert!(sim.player(id).level < needed);
    assert!(refusals(&sim.ask(id, equip(2, slot::MAIN))).is_empty());
    let worn = [(1, slot::BAG), (2, slot::MAIN)];
    assert_eq!(places(&mut sim, id), worn);
    check_gear(sim.player(id));
    // 나갔다 들어와도 벗겨지지 않는다.
    let save = sim.leave(id);
    let id = sim.join(save);
    assert_eq!(places(&mut sim, id), worn);
}

#[test]
fn extra_slots_wait_for_the_end_of_a_fight_too() {
    let extra = slot::EXTRA;
    let (mut sim, id) = with_extra_slots(&[
        (GLAIVE, slot::MAIN),
        (KATANA, slot::BAG),
        (WAND, slot::EXTRA + 1),
    ]);
    let target = sim.monster(0).id;
    sim.attack(id, target);
    sim.advance();
    for msg in [equip(2, extra), Unequip { uid: 3 }] {
        assert_eq!(refusals(&sim.ask(id, msg)), [reject::IN_COMBAT]);
    }
    // 손에 드는 것은 싸우는 중에도 된다.
    sim.ask(id, equip(3, slot::MAIN));
    let turned = [(1, slot::EXTRA + 1), (2, slot::BAG), (3, slot::MAIN)];
    assert_eq!(places(&mut sim, id), turned);
}

#[test]
fn worn_weapons_move_only_to_and_from_the_hand() {
    let (extra, next) = (slot::EXTRA, slot::EXTRA + 1);
    let (mut sim, id) =
        with_extra_slots(&[(GLAIVE, slot::MAIN), (KATANA, slot::SPARE), (WAND, extra)]);
    let before = places(&mut sim, id);
    for msg in [
        equip(2, extra),
        equip(3, slot::SPARE),
        equip(3, next),
        equip(3, next + 1),
    ] {
        assert_eq!(refusals(&sim.ask(id, msg)), [reject::NOT_FOUND]);
    }
    assert!(sim.ask(id, equip(3, extra)).is_empty(), "이미 꼈다");
    assert_eq!(
        refusals(&sim.ask(id, equip(1, next))),
        [reject::NO_SPARE],
        "빈 칸으로는 손의 무기를 옮길 수 없다"
    );
    assert_eq!(places(&mut sim, id), before);

    // 손의 무기를 5번 칸으로 옮기는 것은 5번 칸의 무기를 드는 것과 같다.
    sim.ask(id, equip(1, extra));
    let turned = [(1, slot::SPARE), (2, extra), (3, slot::MAIN)];
    assert_eq!(places(&mut sim, id), turned);
}

#[test]
fn a_full_bag_stops_taking_off_but_not_trading_places() {
    let (mut sim, id) = wearing(&[
        (GLAIVE, slot::MAIN),
        (ROBE, slot::ARMOR),
        (QUILTED, slot::BAG),
    ]);
    stuff(&mut sim, id);
    let size = GameData::load().bag_size;
    assert_eq!(sim.player(id).bag.loose().count(), size);
    sim.advance();
    assert_eq!(
        sim.ask(id, Unequip { uid: 2 }),
        [ServerMsg::Reject {
            code: reject::INVENTORY_FULL
        }]
    );
    sim.ask(id, equip(3, slot::ARMOR));
    let bag = &sim.player(id).bag;
    assert_eq!(bag.in_slot(slot::ARMOR).unwrap().uid, 3);
    assert_eq!(bag.loose().count(), size);

    // 한 칸 비우면 벗을 수 있고, 능력치도 함께 빠진다.
    sim.player(id).bag.remove(2);
    let worn = sim.player(id).stats;
    sim.ask(id, Unequip { uid: 3 });
    assert_eq!(sim.player(id).stats.def, worn.def - 5);
    assert!(sim.player(id).bag.in_slot(slot::ARMOR).is_none());
    assert!(sim.player(id).bag.is_full());
}

#[test]
fn gear_waits_until_five_quiet_seconds_after_a_fight() {
    let gear = [
        (GLAIVE, slot::MAIN),
        (KATANA, slot::SPARE),
        (ROBE, slot::ARMOR),
        (QUILTED, slot::BAG),
    ];
    let attack = |sim: &mut Sim, id: u16| {
        let target = sim.monster(0).id;
        sim.attack(id, target);
    };
    let skill = |sim: &mut Sim, id: u16| {
        let target = sim.monster(0).id;
        sim.skill(id, 1, target);
    };
    let hurt = |sim: &mut Sim, id: u16| {
        let slot = sim.world.slot(id).unwrap();
        // 다음 틱에 맞은 것과 같게 한다.
        sim.world.tick += 1;
        sim.world.hurt_player(0, slot, 5);
        sim.world.tick -= 1;
    };
    for fight in [attack, skill, hurt] {
        let (mut sim, id) = wearing(&gear);
        fight(&mut sim, id);
        sim.advance();
        let mut waited = 1;
        for msg in [
            equip(4, slot::ARMOR),
            Unequip { uid: 3 },
            Unequip { uid: 2 },
        ] {
            assert_eq!(refusals(&sim.ask(id, msg)), [reject::IN_COMBAT]);
            waited += 1;
        }
        // 다시 접속해도 풀리지 않는다.
        let save = sim.leave(id);
        let id = sim.join(save);
        while !refusals(&sim.ask(id, equip(4, slot::ARMOR))).is_empty() {
            waited += 1;
        }
        assert_eq!(waited, 5 * TICKS_PER_SEC, "맞거나 때린 뒤의 틱 수");
        assert_eq!(places(&mut sim, id)[3], (4, slot::ARMOR));
    }

    // 거절된 공격은 싸운 것이 아니다.
    let (mut sim, id) = wearing(&gear);
    sim.attack(id, 9999);
    sim.advance();
    assert!(refusals(&sim.ask(id, equip(4, slot::ARMOR))).is_empty());
}

#[test]
fn moving_a_weapon_between_hands_is_the_same_as_swapping() {
    let (mut sim, id) = wearing(&[(GLAIVE, slot::MAIN), (KATANA, slot::SPARE)]);
    let target = sim.monster(0).id;
    sim.attack(id, target);
    sim.advance();
    let msgs = sim.ask(id, equip(2, slot::MAIN));
    assert!(
        msgs.contains(&ServerMsg::Cooldown { skill: 0, ms: 1500 }),
        "싸우는 중에도 된다"
    );
    assert_eq!(places(&mut sim, id), [(1, slot::SPARE), (2, slot::MAIN)]);
    assert_eq!(
        refusals(&sim.ask(id, equip(2, slot::SPARE))),
        [reject::COOLDOWN],
        "바꾼 뒤 쉬는 시간도 같다"
    );
}

#[test]
fn taking_armor_on_and_off_never_heals() {
    let (mut sim, id) = wearing(&[
        (GLAIVE, slot::MAIN),
        (QUILTED, slot::BAG),
        (NECKLACE, slot::BAG),
    ]);
    let player = sim.player(id);
    let old = player.stats;
    (player.hp, player.regen.hp_from) = (old.max_hp / 2, 0);
    let hp = player.hp;
    sim.world.handle(id, equip(2, slot::ARMOR));
    let player = sim.player(id);
    let expected = hp * player.stats.max_hp / old.max_hp;
    assert_eq!(player.hp, expected);
    assert!(player.stats.max_hp > old.max_hp);
    for _ in 0..50 {
        sim.world.handle(id, Unequip { uid: 2 });
        sim.world.handle(id, equip(2, slot::ARMOR));
        sim.world.handle(id, equip(3, slot::ACCESSORY));
        sim.world.handle(id, Unequip { uid: 3 });
    }
    assert!(sim.player(id).hp <= expected);
    assert!(sim.player(id).hp > 0);
}

#[test]
fn the_dead_cannot_touch_their_gear() {
    let mut sim = Sim::new();
    let id = sim.join(CharacterSave {
        pos: Some(Pos::new(120, 120)),
        items: vec![
            ItemStack {
                uid: 1,
                item: GLAIVE,
                plus: 0,
                slot: slot::MAIN,
            },
            ItemStack {
                uid: 2,
                item: ROBE,
                plus: 0,
                slot: slot::BAG,
            },
        ],
        ..CharacterSave::new_guest("가".into(), 1)
    });
    sim.advance_by(2);
    (sim.player(id).hp, sim.player(id).revive_at) = (0, Some(1000));
    sim.advance();
    for msg in [equip(2, slot::ARMOR), Sell { uid: 2 }] {
        assert!(sim.ask(id, msg).is_empty(), "답 없이 버린다");
    }
    assert_eq!(places(&mut sim, id), [(1, slot::MAIN), (2, slot::BAG)]);
}

/// `msgs`에 든, 낀 장비 알림마다 (번호, 갑옷, 장신구).
fn dresses(msgs: &[ServerMsg]) -> Vec<(u16, u8, u8)> {
    let dresses = msgs.iter().filter_map(|msg| match *msg {
        ServerMsg::Gear {
            id,
            armor,
            accessory,
        } => Some((id, armor, accessory)),
        _ => None,
    });
    dresses.collect()
}

#[test]
fn worn_armor_and_accessory_are_seen_by_everyone_near_whenever_they_change() {
    let (mut sim, id) = wearing(&[
        (GLAIVE, slot::MAIN),
        (ROBE, slot::ARMOR),
        (QUILTED, slot::BAG),
        (NECKLACE, slot::BAG),
        (WAND, slot::BAG),
    ]);
    let near = sim.join_at("나", 95, 90);
    let far = sim.join_at("다", 190, 190);
    let msgs = sim.tick(near);
    let entered = msgs.iter().find_map(|msg| match *msg {
        ServerMsg::EnterPlayer {
            id: who,
            armor,
            accessory,
            ..
        } if who == id => Some((armor, accessory)),
        _ => None,
    });
    assert_eq!(entered, Some((ROBE, 0)), "들어오며 안다");
    sim.advance_by(5);

    let told = |sim: &mut Sim, ask| {
        let mine = dresses(&sim.ask(id, ask));
        assert_eq!(dresses(sim.last(near)), mine, "보는 사람도 같이 듣는다");
        assert_eq!(dresses(sim.last(far)), [], "멀리서는 듣지 않는다");
        mine
    };
    assert_eq!(told(&mut sim, equip(3, slot::ARMOR)), [(id, QUILTED, 0)]);
    assert_eq!(
        told(&mut sim, equip(4, slot::ACCESSORY)),
        [(id, QUILTED, NECKLACE)]
    );
    assert_eq!(told(&mut sim, Unequip { uid: 3 }), [(id, 0, NECKLACE)]);
    assert_eq!(told(&mut sim, Unequip { uid: 4 }), [(id, 0, 0)]);
    // 손에 든 것만 바뀌거나 아무것도 바뀌지 않으면 알리지 않는다.
    assert_eq!(told(&mut sim, equip(5, slot::MAIN)), []);
    assert_eq!(told(&mut sim, Unequip { uid: 4 }), []);
    assert_eq!(told(&mut sim, Sell { uid: 2 }), [], "가방에 든 것을 팔았다");
    assert_eq!(sim.clients[&near].others[&id].life.gear, (0, 0));

    // 나갔다 와도 낀 그대로 보인다.
    sim.ask(id, equip(4, slot::ACCESSORY));
    let save = sim.leave(id);
    let id = sim.join(save);
    sim.advance_by(5);
    assert_eq!(sim.clients[&near].others[&id].life.gear, (0, NECKLACE));
}
