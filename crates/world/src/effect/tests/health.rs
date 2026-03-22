use super::*;

const TWINS: u8 = 3;
const BEADS: u8 = 9;
const READ: u8 = 14;
const DRAIN: u8 = 20;
const FINALE: u8 = 24;
const COUNTER: u8 = 31;
const POISON: u8 = 54;
const BARRIER: u8 = 59;
const FLOW: u8 = 62;
const TOUCH: u8 = 65;
const CHANT: u8 = 67;

#[test]
fn harm_over_time_ignores_defence_and_uses_the_attack_at_casting() {
    let (mut sim, id, target) = duel(FOX, BOW, 1);
    let each = (f64::from(sim.player(id).atk()) * 0.35 * 1.15).floor() as u16;
    sim.cast(id, POISON, target);
    assert_eq!(told(&sim, id), [(target, status::POISON, 40, 6000, id)]);
    // 그 뒤에 약해져도 이미 건 독은 그대로다.
    sim.player(id).stats.atk = 1;
    let mut poisoned = Vec::new();
    for tick in 1..=70 {
        for (src, dst, amount, kind, _) in hits(&sim.tick(id)) {
            assert_eq!((src, dst, kind), (id, target, hit_kind::OVER_TIME));
            poisoned.push((tick, amount));
        }
    }
    let expected: Vec<_> = (1..=6).map(|second| (second * 10, each)).collect();
    assert_eq!(poisoned, expected);
    let dealt: u32 = sim.monster(0).damage.iter().map(|(_, dealt)| dealt).sum();
    assert_eq!(dealt, 50_000 - sim.monster(0).hp, "건 사람이 준 피해다");

    // 아무리 약해도 1씩은 깎는다.
    sim.cast(id, POISON, target);
    let least = (0..10).flat_map(|_| hits(&sim.tick(id))).next();
    assert_eq!(least.unwrap().2, 1);
}

#[test]
fn poison_can_finish_a_monster_and_pays_whoever_cast_it() {
    let mut sim = Sim::with_monsters(&[(RABBIT, 91, 90)]);
    sim.hold_monsters();
    let id = sim.join_as("가", STAFF, 5, 90, 90);
    sim.advance_by(2);
    let target = sim.monster(0).id;
    sim.cast(id, 41, target);
    assert!(sim.monster(0).statuses.has(Burn));
    sim.world.monsters.all[0].hp = 1;
    sim.advance_by(9);
    let msgs = sim.tick(id);
    assert_eq!(hits(&msgs)[0].3, hit_kind::OVER_TIME);
    assert!(msgs.contains(&ServerMsg::Death { id: target }));
    let paid = |msg: &ServerMsg| matches!(msg, ServerMsg::Reward { .. });
    assert!(msgs.iter().any(paid));
    // 다시 나온 몬스터에게는 아무것도 남아 있지 않다.
    sim.advance_by(sim.world.data.monsters[0].respawn_ticks);
    let next = sim.monster(0);
    assert!(next.can_be_hurt() && next.statuses.msgs(0, 0).count() == 0);
}

/// `amount`를 막는 보호막을 걸고 알린다.
fn shield(sim: &mut Sim, id: u16, amount: u32) {
    let now = sim.world.tick;
    let new = Lasting::new(Shield, 0.2, amount, id, now, 80);
    let slot = sim.world.slot(id).unwrap();
    let news = sim.player(id).statuses.put(new, id, now);
    sim.world.tell_status(Who::Player(slot), news);
    sim.advance();
}

#[test]
fn damage_is_reduced_then_shielded_then_taken() {
    let (mut sim, id, _) = duel(FOX, KATANA, 1);
    let bare = 79 - sim.player(id).def();
    sim.cast(id, READ, 0);
    // 간파 50% × 1.15.
    let softened = (f64::from(bare) * (1.0 - 0.575)).ceil() as u16;
    assert_eq!(struck(&mut sim, id), (softened, hit_kind::NORMAL));

    shield(&mut sim, id, softened.into());
    let hp = sim.player(id).hp;
    assert_eq!(struck(&mut sim, id), (softened, hit_kind::BLOCKED));
    assert_eq!(sim.player(id).hp, hp, "모두 막으면 다치지 않는다");
    assert_eq!(told(&sim, id), [(id, status::SHIELD, 0, 0, 0)], "깨졌다");

    shield(&mut sim, id, 5);
    assert_eq!(struck(&mut sim, id), (softened - 5, hit_kind::NORMAL));
    assert_eq!(sim.player(id).hp, hp - (softened - 5));
}

#[test]
fn a_shield_is_a_share_of_the_receivers_own_hp() {
    let mut sim = Sim::new();
    let id = sim.join(veteran("가", ORB, 0, 20, 20));
    let tank = sim.join(veteran("나", GREAT_SHIELD, 0, 21, 20));
    sim.advance_by(2);
    let slot = sim.world.slot(id).unwrap();
    let ratio = 0.2 * sim.world.effect_scale(slot);
    sim.cast(id, BARRIER, 0);
    for who in [id, tank] {
        let player = sim.player(who);
        let expected = (f64::from(player.stats.max_hp) * ratio).floor() as u16;
        assert_eq!(player.statuses.absorb(u16::MAX), (expected, true));
    }
}

#[test]
fn blows_are_returned_past_the_monsters_defence() {
    let (mut sim, id, target) = duel(FOX, GREAT_SHIELD, 2);
    sim.cast(id, COUNTER, 0);
    let damage = 79 - sim.player(id).def();
    let returned = (f64::from(damage) * 0.4 * 1.3).floor() as u16;
    let hp = sim.monster(0).hp;
    assert_eq!(struck(&mut sim, id).0, damage);
    let back = hits(sim.last(id))[1];
    assert_eq!(
        (back.0, back.1, back.2, back.3),
        (id, target, returned, hit_kind::SKILL)
    );
    assert_eq!(sim.monster(0).hp, hp - u32::from(returned));
    assert_eq!(
        sim.monster(0).damage,
        [(id, u32::from(returned))],
        "돌려준 피해도 내가 준 것이다"
    );
    // 보호막이 모두 막아도 그대로 돌려준다.
    shield(&mut sim, id, 1000);
    assert_eq!(struck(&mut sim, id), (damage, hit_kind::BLOCKED));
    assert_eq!(hits(sim.last(id))[1].2, returned);
    // 돌려준 피해로 쓰러질 수도 있다.
    sim.world.monsters.all[0].hp = 1;
    struck(&mut sim, id);
    assert!(sim.last(id).contains(&ServerMsg::Death { id: target }));
}

#[test]
fn recovery_is_a_share_of_the_receivers_maximum() {
    let mut sim = Sim::new();
    let id = sim.join(veteran("가", BEADS, 0, 20, 20));
    let friend = sim.join(veteran("나", GREAT_SHIELD, 0, 21, 20));
    let slot = sim.world.slot(id).unwrap();
    let scale = sim.world.effect_scale(slot);
    sim.advance_by(2);
    let max = sim.player(friend).stats.max_hp;
    let part = |ratio: f64| (f64::from(max) * ratio * scale).floor() as u16;
    sim.player(friend).hp = 10;
    sim.cast(id, TOUCH, friend);
    assert_eq!(sim.player(friend).hp, 10 + part(0.25));
    let heal = hits(sim.last(friend))[0];
    assert_eq!(
        (heal.0, heal.1, heal.2, heal.3),
        (id, friend, part(0.25), hit_kind::HEAL)
    );
    // 넘치게 채우지 않고, 채운 만큼만 알린다.
    sim.player(friend).hp = max - 3;
    sim.cast(id, TOUCH, friend);
    assert_eq!(hits(sim.last(friend))[0].2, 3);
    sim.cast(id, TOUCH, friend);
    assert!(hits(sim.last(friend)).is_empty(), "가득 차 있으면 조용하다");

    // 염불은 매초 3%씩 여섯 번. 저절로 회복하는 것과 섞이지 않게 한다.
    sim.player(friend).hp = 10;
    for who in [id, friend] {
        sim.player(who).regen.hp_from = u32::MAX;
    }
    sim.cast(id, CHANT, 0);
    let mut healed_at = Vec::new();
    for tick in 1..=70 {
        let msgs = sim.tick(friend);
        for heal in hits(&msgs).iter().filter(|hit| hit.1 == friend) {
            assert_eq!((heal.0, heal.2), (friend, part(0.03)));
            healed_at.push(tick);
        }
    }
    assert_eq!(healed_at, [10, 20, 30, 40, 50, 60]);
    assert_eq!(sim.player(friend).hp, 10 + 6 * part(0.03));
}

#[test]
fn mana_is_shared_with_everyone_near() {
    let mut sim = Sim::new();
    let id = sim.join(veteran("가", ORB, 1, 20, 20));
    let friend = sim.join(veteran("나", STAFF, 0, 23, 20));
    sim.advance_by(2);
    let slot = sim.world.slot(id).unwrap();
    let ratio = 0.15 * sim.world.effect_scale(slot);
    sim.player(friend).mp = 0;
    sim.cast(id, FLOW, 0);
    let player = sim.player(friend);
    let expected = (f64::from(player.stats.max_mp) * ratio).floor() as u16;
    assert_eq!(player.mp, expected);
    let mp = sim.player(id).mp;
    assert!(mp <= sim.player(id).stats.max_mp);
}

#[test]
fn lifesteal_counts_only_hp_that_was_really_there() {
    let (mut sim, id, target) = duel(FOX, TWINS, 0);
    sim.player(id).hp = 100;
    let hp = sim.monster(0).hp;
    sim.cast(id, DRAIN, target);
    let dealt = hp - sim.monster(0).hp;
    assert_eq!(u32::from(sim.player(id).hp), 100 + dealt / 2);
    let heal = *hits(sim.last(id)).last().unwrap();
    assert_eq!((heal.0, heal.1, heal.3), (id, id, hit_kind::HEAL));

    sim.player(id).hp = 100;
    sim.world.monsters.all[0].hp = 20;
    sim.cast(id, DRAIN, target);
    assert_eq!(sim.player(id).hp, 110);

    // 여럿을 베면 모두 합친 만큼이다.
    let mut sim = Sim::with_monsters(&[(FOX, 21, 20), (FOX, 21, 21), (FOX, 19, 19)]);
    sim.hold_monsters();
    let id = sim.join(veteran("가", TWINS, 3, 20, 20));
    sim.advance_by(2);
    sim.player(id).hp = 1;
    sim.cast(id, FINALE, 0);
    let dealt: u32 = sim.world.monsters.all.iter().map(|m| m.max_hp - m.hp).sum();
    let expected = (f64::from(dealt) * 0.2 * 1.45 + 1e-6) as u16;
    assert_eq!(sim.player(id).hp, 1 + expected);
    assert!(sim.player(id).hp < sim.player(id).stats.max_hp);
}
