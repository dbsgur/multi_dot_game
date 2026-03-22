use protocol::{ItemStack, hit_kind, slot, status};

use super::*;
use crate::map::Pos;
use crate::monster::Mood;
use crate::player::CharacterSave;
use crate::world::testing::{KATANA, STAFF, Sim, effects, hits, veteran};

mod health;
mod taunt;

const RABBIT: u8 = 1;
const FOX: u8 = 7;

const GREAT_SHIELD: u8 = 4;
const BOW: u8 = 7;
const ORB: u8 = 8;

/// 스킬의 번호.
const VOID: u8 = 16;
const WARD: u8 = 29;
const ICEBOLT: u8 = 42;
const FROST_FIELD: u8 = 44;
const SEA_OF_FIRE: u8 = 47;
const PIN: u8 = 52;
const INSPIRE: u8 = 57;
const WEAKEN: u8 = 58;
const RIFT: u8 = 60;

/// (20, 20)의 사람과 (21, 20)의 몬스터. 몬스터는 잘 죽지 않고, 시키기 전에는 가만히 있다.
fn duel(kind: u8, weapon: u8, focus: u8) -> (Sim, u16, u16) {
    let mut sim = Sim::with_monsters(&[(kind, 21, 20)]);
    let id = sim.join(veteran("가", weapon, focus, 20, 20));
    let monster = &mut sim.world.monsters.all[0];
    (monster.hp, monster.max_hp) = (50_000, 50_000);
    monster.move_at = u32::MAX;
    monster.rest_until = u32::MAX;
    monster.attack_at = u32::MAX;
    let target = monster.id;
    sim.advance_by(2);
    (sim, id, target)
}

/// 몬스터 0이 다음 틱에 때리게 하고 맞은 (양, 종류)를 돌려준다.
fn struck(sim: &mut Sim, id: u16) -> (u32, u8) {
    let monster = &mut sim.world.monsters.all[0];
    monster.mood = Mood::Chase;
    monster.attack_at = 0;
    let src = monster.id;
    let msgs = sim.tick(id);
    let blow = hits(&msgs).into_iter().find(|hit| hit.0 == src);
    sim.world.monsters.all[0].attack_at = u32::MAX;
    let (_, _, amount, kind, _) = blow.expect("몬스터가 때리지 않았다");
    (amount, kind)
}

/// `id`가 마지막 틱에 받은 효과들.
fn told(sim: &Sim, id: u16) -> Vec<(u16, u8, u8, u16, u16)> {
    effects(sim.last(id))
}

#[test]
fn a_better_orb_and_focus_make_the_same_buff_stronger() {
    // `weapons.md`의 예: 전념 3, 공격력 40짜리 오브의 고양은 37%.
    let mut sim = Sim::new();
    let id = sim.join(CharacterSave {
        items: vec![ItemStack {
            uid: 1,
            item: 47,
            plus: 9,
            slot: slot::MAIN,
        }],
        ..veteran("가", ORB, 3, 20, 20)
    });
    let friend = sim.join(veteran("나", KATANA, 0, 24, 24));
    sim.advance_by(5);
    let before = sim.player(friend).atk();
    sim.cast(id, INSPIRE, 0);
    let expected = (friend, status::ATK_UP, 37, 15_000, id);
    assert!(told(&sim, friend).contains(&expected));
    assert!(told(&sim, id).contains(&expected), "건 사람도 안다");
    assert_eq!(
        sim.player(friend).atk(),
        (f64::from(before) * 1.37).floor() as u16
    );
    // 늘어난 공격력은 내 능력치 창에도 보인다.
    let shown = sim.last(friend).iter().find_map(|msg| match *msg {
        ServerMsg::Stats { atk, .. } => Some(atk),
        _ => None,
    });
    assert_eq!(shown, Some(sim.player(friend).atk()));

    sim.advance_by(149);
    assert!(sim.player(friend).atk() > before);
    sim.advance();
    assert_eq!(sim.player(friend).atk(), before);
    assert!(told(&sim, friend).is_empty(), "다 된 것은 알리지 않는다");
}

#[test]
fn only_orb_and_beads_grow_with_the_weapon() {
    for (weapon, supports) in (1..=9).map(|weapon| (weapon, weapon >= ORB)) {
        let mut sim = Sim::new();
        let id = sim.join(veteran("가", weapon, 2, 20, 20));
        let slot = sim.world.slot(id).unwrap();
        let hand = sim.player(id).bag.hand().item;
        let atk = sim.world.data.item(hand).unwrap().atk;
        let bonus = if supports { 0.01 * f64::from(atk) } else { 0.0 };
        let scale = sim.world.effect_scale(slot);
        assert!((scale - 1.3 - bonus).abs() < 1e-9, "무기 {weapon}: {scale}");
    }
}

#[test]
fn a_weakened_monster_hits_softer_and_is_hit_harder() {
    // 서리 여우: 공격력 79, 방어력 22. 나무 오브의 공격력까지 더한 세기로 깎는다.
    let (mut sim, id, target) = duel(FOX, ORB, 0);
    let slot = sim.world.slot(id).unwrap();
    let scale = sim.world.effect_scale(slot);
    let def = u32::from(sim.player(id).def());
    let full = struck(&mut sim, id);
    assert_eq!(full, (79 - def, hit_kind::NORMAL));
    sim.cast(id, WEAKEN, target);
    let atk = (79.0 * (1.0 - 0.2 * scale)).floor() as u32;
    assert_eq!(struck(&mut sim, id), (atk - def, hit_kind::NORMAL));

    sim.cast(id, RIFT, target);
    let foe_def = (22.0 * (1.0 - 0.25 * scale)).floor() as u16;
    sim.advance_by(7);
    sim.attack(id, target);
    let blow = hits(&sim.tick(id))[0];
    assert_eq!(blow.2, u32::from(sim.player(id).atk() - foe_def));
}

#[test]
fn haste_shortens_the_time_between_blows() {
    // 카타나 9틱, 무념무상 30% × 1.45 = 43.5%: 올림(5.085) = 6틱.
    let (mut sim, id, target) = duel(FOX, KATANA, 3);
    sim.cast(id, VOID, 0);
    sim.advance_by(7);
    let mut at = Vec::new();
    for tick in 0..30 {
        sim.attack(id, target);
        if hits(&sim.tick(id)).iter().any(|hit| hit.0 == id) {
            at.push(tick);
        }
    }
    assert_eq!(at, [0, 6, 12, 18, 24]);
}

#[test]
fn a_slowed_monster_takes_longer_steps() {
    // 여우는 3틱에 한 칸. 얼음 화살 40%면 올림(3 ÷ 0.6) = 5틱.
    let mut sim = Sim::with_monsters(&[(FOX, 25, 20)]);
    let id = sim.join(veteran("가", STAFF, 0, 20, 20));
    sim.advance_by(2);
    let target = sim.monster(0).id;
    sim.world.monsters.all[0].hp = 5000;
    sim.world.monsters.all[0].attack_at = u32::MAX;
    sim.cast(id, ICEBOLT, target);
    assert_eq!(
        told(&sim, id),
        [(target, status::SLOW, 40, 3000, id)],
        "공격 스킬에 딸린 효과"
    );
    let mut walked_at = Vec::new();
    for tick in 1..=25 {
        let before = sim.monster(0).pos;
        sim.advance();
        if sim.monster(0).pos != before {
            walked_at.push(tick);
        }
    }
    let gaps: Vec<u32> = walked_at.windows(2).map(|w| w[1] - w[0]).collect();
    assert_eq!(gaps, [5, 5, 5], "{walked_at:?}");
}

#[test]
fn a_rooted_monster_stays_but_still_bites() {
    let mut sim = Sim::with_monsters(&[(FOX, 24, 20)]);
    let id = sim.join(veteran("가", BOW, 0, 20, 20));
    sim.advance_by(2);
    let target = sim.monster(0).id;
    sim.world.monsters.all[0].hp = 5000;
    sim.cast(id, PIN, target);
    assert_eq!(told(&sim, id), [(target, status::ROOT, 0, 2500, id)]);
    sim.advance_by(24);
    assert_eq!(sim.monster(0).pos, Pos::new(24, 20));
    sim.player(id).pos = Pos::new(23, 20);
    let slot = sim.world.slot(id).unwrap();
    let (from, to) = (Pos::new(20, 20), Pos::new(23, 20));
    sim.world.grid.relocate(slot, from, to);
    assert_eq!(struck(&mut sim, id).1, hit_kind::NORMAL);
}

#[test]
fn the_helpless_do_nothing_until_it_ends() {
    // 방패 밀치기 1초, 낙뢰 0.5초, 빙결진 2초.
    for (weapon, skill, ticks) in [(4, 25, 10), (STAFF, 43, 5), (STAFF, FROST_FIELD, 20)] {
        let (mut sim, id, target) = duel(FOX, weapon, 0);
        sim.cast(id, skill, target);
        sim.world.monsters.all[0].attack_at = 0;
        for tick in 1..ticks {
            let hurt = hits(&sim.tick(id));
            assert!(hurt.is_empty(), "스킬 {skill}, {tick}틱 뒤: {hurt:?}");
        }
        assert_eq!(hits(&sim.tick(id))[0].0, target, "풀리면 바로 덤빈다");
    }
}

#[test]
fn no_effect_grows_past_its_cap() {
    let (mut sim, id, _) = duel(FOX, GREAT_SHIELD, 3);
    let slot = sim.world.slot(id).unwrap();
    let all = [
        (DefUp, 2.55),
        (Regen, 2.55),
        (Heal, 2.55),
        (Mana, 2.55),
        (Burn, 2.55),
        (Bleed, 2.55),
        (Poison, 2.55),
        (AtkUp, 0.75),
        (Shield, 0.75),
        (Reduce, 0.75),
        (Reflect, 0.75),
        (Haste, 0.75),
        (Lifesteal, 0.75),
        (AtkDown, 0.75),
        (DefDown, 0.75),
        (Slow, 0.75),
    ];
    for (kind, most) in all {
        assert_eq!(kind.capped(9.0), most, "{kind:?}");
        assert_eq!(kind.capped(0.5), 0.5);
        assert_eq!(kind.capped(most), most);
    }
    // 수호 결계를 아주 세게 걸어도 피해의 1/4은 들어온다.
    sim.cast(id, WARD, 0);
    let now = sim.world.tick;
    let strongest = Lasting::new(Reduce, Reduce.capped(2.0), 0, id, now, 50);
    sim.world.player_mut(slot).statuses.put(strongest, id, now);
    let damage = u32::from(79 - sim.player(id).def());
    assert_eq!(struck(&mut sim, id).0, damage.div_ceil(4));
}

#[test]
fn effects_end_with_death_or_leaving_but_not_with_a_swap() {
    let mut sim = Sim::with_monsters(&[(FOX, 21, 20)]);
    sim.hold_monsters();
    let gear = [(43, slot::MAIN), (7, slot::SPARE)];
    let id = sim.join_with("가", 30, &gear, 20, 20);
    sim.advance_by(2);
    sim.cast(id, INSPIRE, 0);
    sim.swap(id);
    sim.advance();
    assert!(
        sim.player(id).statuses.has(AtkUp),
        "이미 건 버프는 이어진다"
    );

    let save = sim.leave(id);
    let id = sim.join(save);
    sim.advance();
    assert!(!sim.player(id).statuses.has(AtkUp));

    sim.advance_by(20);
    sim.swap(id);
    sim.cast(id, INSPIRE, 0);
    sim.player(id).hp = 1;
    sim.world.monsters.all[0].statuses.clear();
    struck(&mut sim, id);
    assert!(sim.last(id).contains(&ServerMsg::Death { id }));
    assert!(!sim.player(id).statuses.has(AtkUp));
}

#[test]
fn a_fire_goes_out_when_its_caster_leaves() {
    let (mut sim, id, target) = duel(FOX, STAFF, 2);
    let watcher = sim.join(veteran("나", KATANA, 0, 25, 20));
    sim.advance_by(5);
    sim.cast(id, SEA_OF_FIRE, target);
    sim.cast(id, ICEBOLT, target);
    sim.leave(id);
    sim.advance();
    assert_eq!(told(&sim, watcher), [(target, status::BURN, 0, 0, 0)]);
    let hp = sim.monster(0).hp;
    sim.advance_by(20);
    assert_eq!(sim.monster(0).hp, hp);
    assert!(sim.monster(0).statuses.has(Slow), "느려짐은 남는다");
}

#[test]
fn a_newcomer_sees_effects_already_in_place() {
    let (mut sim, id, target) = duel(FOX, ORB, 0);
    sim.cast(id, INSPIRE, 0);
    sim.cast(id, WEAKEN, target);
    sim.advance_by(9);
    let late = sim.join(veteran("나", KATANA, 0, 25, 20));
    sim.advance();
    let mut seen = told(&sim, late);
    seen.sort_unstable();
    let left = |ms: u16, ago: u16| ms - ago * 100;
    let mut expected = [
        (id, status::ATK_UP, left(15_000, 11)),
        (target, status::ATK_DOWN, left(8000, 10)),
    ];
    expected.sort_unstable();
    let seen: Vec<_> = seen
        .iter()
        .map(|&(id, kind, _, ms, _)| (id, kind, ms))
        .collect();
    assert_eq!(seen, expected);
}
