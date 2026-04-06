use protocol::{ItemStack, hit_kind, slot};

use super::*;
use crate::Boons;
use crate::map::Pos;
use crate::player::CharacterSave;
use crate::world::testing::{Sim, hits, refusals};

const FOX: u8 = 7;
/// 나무 언월도와 서리 대방패, 버들 지팡이, 버들 활.
const GLAIVE: u8 = 1;
const SHIELD: u8 = 23;
const STAFF_ITEM: u8 = 31;
const BOW_ITEM: u8 = 37;

/// 30레벨. 언월도를 들고 `spare`를 예비로 꼈다.
fn carrying(spare: u8) -> (Sim, u16) {
    let mut sim = Sim::with_monsters(&[(FOX, 91, 90)]);
    sim.hold_monsters();
    let gear = [(GLAIVE, slot::MAIN), (spare, slot::SPARE)];
    let id = sim.join_with("가", 30, &gear, 90, 90);
    sim.advance_by(5);
    (sim, id)
}

/// 손에 언월도, 예비에 대방패, 5번과 6번 칸에 지팡이와 활을 낀 사람. 추가 칸은 셋이 열려 있다.
fn four_weapons() -> (Sim, u16) {
    let mut sim = Sim::with_monsters(&[(FOX, 91, 90)]);
    sim.hold_monsters();
    let gear = [
        (GLAIVE, slot::MAIN),
        (SHIELD, slot::SPARE),
        (STAFF_ITEM, slot::EXTRA),
        (BOW_ITEM, slot::EXTRA + 1),
    ];
    let items = gear.iter().zip(1..).map(|(&(item, slot), uid)| ItemStack {
        uid,
        item,
        plus: 0,
        slot,
    });
    let id = sim.join(CharacterSave {
        level: 30,
        pos: Some(Pos::new(90, 90)),
        items: items.collect(),
        boons: Boons {
            slots: 3,
            ..Boons::default()
        },
        ..CharacterSave::new_guest("가".into(), 1)
    });
    sim.advance_by(5);
    (sim, id)
}

fn hand(sim: &mut Sim, id: u16) -> u8 {
    sim.player(id).bag.hand().item
}

#[test]
fn swapping_changes_the_hand_the_stats_and_the_look() {
    let (mut sim, id) = carrying(SHIELD);
    let watcher = sim.join_at("나", 95, 90);
    sim.advance_by(5);
    let before = sim.player(id).stats;
    sim.swap(id);
    let msgs = sim.tick(id);
    assert!(msgs.contains(&ServerMsg::Cooldown { skill: 0, ms: 1500 }));
    let weapon = ServerMsg::Weapon {
        id,
        item: SHIELD,
        plus: 0,
    };
    assert!(msgs.contains(&weapon));
    assert!(sim.last(watcher).contains(&weapon));
    let items = |msg: &ServerMsg| match msg {
        ServerMsg::Inventory { items } => Some(items.clone()),
        _ => None,
    };
    let items = msgs.iter().find_map(items).expect("가방도 새로 온다");
    assert_eq!(items, sim.player(id).bag.items());
    let slots: Vec<_> = items.iter().map(|i| (i.item, i.slot)).collect();
    assert_eq!(slots, [(GLAIVE, slot::SPARE), (SHIELD, slot::MAIN)]);

    let now = sim.player(id).stats;
    assert!(now.max_hp > before.max_hp && now.def > before.def);
    assert!(matches!(msgs.last(), Some(ServerMsg::Stats { max_hp, .. }) if *max_hp == now.max_hp));
    assert_eq!(sim.world.save(id).unwrap().items, items);
}

#[test]
fn hands_stay_busy_for_a_second_and_a_half() {
    let (mut sim, id) = carrying(SHIELD);
    let mut swapped_at = Vec::new();
    for tick in 0..=30 {
        let before = hand(&mut sim, id);
        sim.swap(id);
        let refused = refusals(&sim.tick(id));
        if hand(&mut sim, id) != before {
            swapped_at.push(tick);
        } else {
            assert_eq!(refused, [reject::COOLDOWN]);
        }
    }
    assert_eq!(swapped_at, [0, 15, 30]);

    // 다시 접속해도 이어진다.
    let save = sim.leave(id);
    let id = sim.join(save);
    sim.swap(id);
    assert_eq!(refusals(&sim.tick(id)), [reject::COOLDOWN]);
}

#[test]
fn nothing_happens_without_a_spare_or_while_dead() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 90, 90);
    sim.advance();
    sim.swap(id);
    assert_eq!(
        sim.tick(id),
        [ServerMsg::Reject {
            code: reject::NO_SPARE
        }]
    );

    let (mut sim, id) = carrying(SHIELD);
    (sim.player(id).hp, sim.player(id).revive_at) = (0, Some(1000));
    sim.advance();
    sim.swap(id);
    assert!(sim.tick(id).is_empty());
    assert_eq!(hand(&mut sim, id), GLAIVE);
}

#[test]
fn the_next_weapon_comes_in_turn_and_all_come_around() {
    let (mut sim, id) = four_weapons();
    let mut held = Vec::new();
    for _ in 0..5 {
        sim.swap(id);
        let weapon = hand(&mut sim, id);
        held.push(weapon);
        let msgs = sim.tick(id);
        let told = ServerMsg::Weapon {
            id,
            item: weapon,
            plus: 0,
        };
        assert!(msgs.contains(&told));
        assert!(msgs.contains(&ServerMsg::Cooldown { skill: 0, ms: 1500 }));
        sim.advance_by(14);
    }
    assert_eq!(held, [SHIELD, STAFF_ITEM, BOW_ITEM, GLAIVE, SHIELD]);
    // 고른 칸의 것을 바로 들 수도 있다.
    sim.swap_to(id, slot::EXTRA + 1);
    assert_eq!(hand(&mut sim, id), GLAIVE);
}

#[test]
fn only_a_filled_weapon_slot_can_be_chosen() {
    let (mut sim, id) = four_weapons();
    let before = sim.world.save(id);
    // 빈 칸과 닫힌 칸, 무기 칸이 아닌 것, 없는 칸.
    for from in [0, 1, 3, 4, 7, 8, 11, 12, 255] {
        sim.swap_to(id, from);
        assert_eq!(refusals(&sim.tick(id)), [reject::NO_SPARE], "{from}번 칸");
    }
    assert_eq!(sim.world.save(id), before);
    sim.swap_to(id, slot::EXTRA);
    sim.swap_to(id, 0);
    sim.swap_to(id, slot::EXTRA);
    let codes = refusals(&sim.tick(id));
    assert_eq!(codes, [reject::NO_SPARE, reject::COOLDOWN]);
}

#[test]
fn hp_and_mp_keep_their_ratio() {
    let (mut sim, id) = carrying(SHIELD);
    sim.advance_by(5);
    sim.swap(id);
    let msgs = sim.tick(id);
    assert!(hits(&msgs).is_empty(), "가득 차 있으면 가득 찬 채다");
    let player = sim.player(id);
    assert_eq!(player.hp, player.stats.max_hp);

    sim.advance_by(15);
    let player = sim.player(id);
    player.regen.hp_from = u32::MAX;
    let old = player.stats;
    (player.hp, player.mp) = (old.max_hp / 3, 1);
    let hp = player.hp;
    sim.swap(id);
    let player = sim.player(id);
    let new = player.stats;
    let expected = hp * new.max_hp / old.max_hp;
    assert_eq!(player.hp, expected);
    assert_eq!(player.mp, 1);

    sim.advance_by(15);
    sim.player(id).hp = 1;
    sim.swap(id);
    assert!(sim.player(id).hp >= 1, "바꾸다 죽지는 않는다");
}

#[test]
fn others_learn_when_rounding_changes_the_visible_hp() {
    let (mut sim, id) = carrying(SHIELD);
    let watcher = sim.join_at("나", 95, 90);
    sim.advance_by(5);
    let mut changed = 0;
    for hp in (10..300).step_by(7) {
        sim.player(id).hp = hp;
        sim.player(id).regen.hp_from = u32::MAX;
        let before = sim.player(id).hp_pct();
        let screen = sim.clients.get_mut(&watcher).unwrap();
        screen.others.get_mut(&id).unwrap().hp_pct = before;
        sim.swap(id);
        let after = sim.player(id).hp_pct();
        sim.advance_by(15);
        assert_eq!(sim.clients[&watcher].others[&id].hp_pct, after);
        changed += usize::from(after != before);
    }
    assert!(changed > 0);
}

#[test]
fn requests_made_with_the_old_weapon_are_dropped() {
    // 지팡이로는 닿는 거리다. 바꾸기 전에 언월도로 보낸 것은 나가지 않는다.
    let (mut sim, id) = carrying(STAFF_ITEM);
    let target = sim.monster(0).id;
    sim.attack(id, target);
    sim.skill(id, 1, target);
    sim.swap(id);
    let msgs = sim.tick(id);
    assert!(hits(&msgs).is_empty() && refusals(&msgs).is_empty());

    // 바꾼 뒤에 보낸 것은 새 무기로 나간다.
    sim.advance_by(15);
    sim.swap(id);
    sim.attack(id, target);
    let msgs = sim.tick(id);
    assert_eq!(hits(&msgs)[0].3, hit_kind::NORMAL);
    assert!(matches!(msgs[1], ServerMsg::Weapon { item: GLAIVE, .. }));
}

#[test]
fn the_time_until_the_next_blow_carries_over() {
    let (mut sim, id) = carrying(STAFF_ITEM);
    sim.world.monsters.all[0].hp = 10_000;
    let target = sim.monster(0).id;
    sim.attack(id, target);
    assert_eq!(hits(&sim.tick(id)).len(), 1);
    sim.swap(id);
    let mut landed_at = Vec::new();
    for tick in 1..=12 {
        sim.attack(id, target);
        if !hits(&sim.tick(id)).is_empty() {
            landed_at.push(tick);
        }
    }
    assert_eq!(landed_at, [11], "언월도의 간격이 지나야 지팡이로 때린다");
}

#[test]
fn leaving_right_after_swapping_is_safe() {
    let (mut sim, id) = carrying(SHIELD);
    let watcher = sim.join_at("나", 95, 90);
    sim.advance_by(5);
    let half = sim.player(id).hp / 3;
    sim.player(id).hp = half;
    sim.swap(id);
    let save = sim.leave(id);
    assert_eq!(save.items[1].slot, slot::MAIN);
    // 같은 자리를 물려받은 사람에게 남의 일이 가지 않는다.
    let next = sim.join_at("다", 95, 91);
    let msgs = sim.tick(next);
    assert!(!msgs.iter().any(|m| matches!(m, ServerMsg::Weapon { .. })));
    assert!(sim.sees(watcher).contains(&next) || !sim.sees(watcher).contains(&id));
}
