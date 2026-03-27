//! 필살기: 열리는 때, 닿는 범위, 치르는 체력, 세기, 다시 접속한 뒤의 재사용.

use std::ops::RangeInclusive;

use super::*;
use crate::data::item::ItemKind;
use crate::data::skill::EffectKind;
use crate::status::Lasting;
use crate::world::testing::Client;

/// 화면 전체를 치고 체력이 10%로 떨어지는, 근접 무기 다섯의 필살기.
const MELEE: RangeInclusive<u8> = 73..=77;
const HEAVENS: u8 = 74;
const RAIN: u8 = 80;
const THOUSAND_HANDS: u8 = 81;

/// (60, 60)에 선 사람의 화면 끝에 걸친 자리와, 한 칸 밖의 자리.
const INSIDE: [(i16, i16); 6] = [(92, 60), (28, 60), (60, 76), (60, 44), (92, 76), (28, 44)];
const OUTSIDE: [(i16, i16); 6] = [(93, 60), (27, 60), (60, 77), (60, 43), (93, 76), (28, 43)];

/// `skill`이 열린 사람과, 쓰러지지 않는 몬스터 하나. 저절로 회복하지 않는다.
fn duel(skill: u8) -> (Sim, u16) {
    let (mut sim, id, _) = arena(skill_of(skill).weapon, &[(91, 90)]);
    sim.world.monsters.all[0].hp = 10_000_000;
    sim.player(id).regen.hp_from = u32::MAX;
    (sim, id)
}

#[test]
fn an_ultimate_opens_at_the_sixth_focus_whatever_the_level() {
    for weapon in 1..=WEAPON_KINDS {
        let ultimate = WEAPON_KINDS * 8 + weapon;
        assert_eq!(skill_of(ultimate).weapon, weapon);
        for (focus, level) in [(5, 30), (6, 30), (6, 1)] {
            let mut sim = Sim::with_monsters(&[(FOX, 91, 90)]);
            sim.hold_monsters();
            let id = sim.join(CharacterSave {
                level,
                ..veteran("가", weapon, focus, 90, 90)
            });
            sim.advance_by(5);
            let target = sim.monster(0).id;
            let before = sim.world.save(id);
            sim.skill(id, ultimate, target);
            let msgs = sim.tick(id);
            if focus == 6 {
                assert_eq!(accepted(&msgs), [ultimate], "{msgs:?}");
                continue;
            }
            assert_eq!(refusals(&msgs), [reject::SKILL_LOCKED], "스킬 {ultimate}");
            assert!(accepted(&msgs).is_empty() && hits(&msgs).is_empty());
            assert_eq!(sim.world.save(id), before, "아무것도 치르지 않는다");
        }
    }
}

#[test]
fn focus_past_the_third_keeps_making_every_skill_stronger() {
    for (focus, scale) in [(3, 1.45), (4, 1.6), (5, 1.75), (6, 1.9)] {
        let mut sim = Sim::with_monsters(&[(FOX, 91, 90)]);
        sim.hold_monsters();
        let id = sim.join(veteran("가", KATANA, focus, 90, 90));
        sim.advance_by(5);
        let fox = sim.monster(0).id;
        let msgs = sim.cast(id, DRAW, fox);
        let def = sim.world.data.monsters[usize::from(FOX) - 1].def;
        let blow = boosted(sim.player(id).stats.atk, skill_of(DRAW).power * scale);
        assert_eq!(hits(&msgs)[0].2, blow - u32::from(def), "전념 {focus}");
    }
}

#[test]
fn a_screen_reaches_32_tiles_sideways_and_16_up_and_down() {
    let spots = INSIDE.iter().chain(&OUTSIDE);
    let foxes: Vec<_> = spots.map(|&(x, y)| (FOX, x, y)).collect();
    for skill in MELEE.chain([RAIN]) {
        let mut sim = Sim::with_monsters(&foxes);
        sim.hold_monsters();
        // 돌아가는 중이면 때릴 수 없다.
        sim.world.monsters.all[2].mood = crate::monster::Mood::Return;
        let id = sim.join(master("가", skill_of(skill).weapon, 60, 60));
        sim.advance();
        let mut struck = victims(&sim.cast(id, skill, 0));
        struck.retain(|&who| who != id);
        let reached = [0, 1, 3, 4, 5].map(|slot| sim.monster(slot).id);
        assert_eq!(struck, reached, "스킬 {skill}");
    }
}

#[test]
fn a_melee_ultimate_costs_all_but_a_tenth_of_my_health() {
    for skill in MELEE {
        let (mut sim, id) = duel(skill);
        let watcher = sim.join_at("나", 90, 92);
        sim.advance_by(5);
        let fox = sim.monster(0).id;
        let now = sim.world.tick;
        let player = sim.player(id);
        let full = player.stats.max_hp;
        let shield = Lasting::new(EffectKind::Shield, 0.5, 100, id, now, 1000);
        let reduce = Lasting::new(EffectKind::Reduce, 0.75, 0, id, now, 1000);
        for armor in [shield, reduce] {
            player.statuses.put(armor, id, now);
        }

        let msgs = sim.cast(id, skill, 0);
        let left = full / 10;
        let player = sim.player(id);
        assert_eq!(player.hp, left, "스킬 {skill}");
        assert_eq!(
            player.statuses.absorb(100),
            (100, true),
            "보호막은 그대로다"
        );
        let price = (id, id, full - left, hit_kind::OVER_TIME, player.hp_pct());
        assert!(price.4 == 9 || price.4 == 10);
        for who in [id, watcher] {
            let seen = hits(sim.last(who));
            assert_eq!(seen[0], price, "치르는 것이 먼저다");
            let blow = (seen[1].0, seen[1].1, seen[1].3);
            assert_eq!((blow, seen.len()), ((id, fox, hit_kind::SKILL), 2));
        }
        assert!(matches!(msgs[1], ServerMsg::SkillFx { .. }));

        // 이미 그만큼이거나 더 적으면 줄지도 늘지도 않고 알리지도 않는다.
        for hp in [left, left - 1, 1] {
            sim.player(id).hp = hp;
            let msgs = sim.cast(id, skill, 0);
            assert_eq!(sim.player(id).hp, hp);
            assert_eq!(victims(&msgs), [fox]);
        }
        // 하나는 남는다.
        let player = sim.player(id);
        (player.hp, player.stats.max_hp) = (9, 9);
        let msgs = sim.cast(id, skill, 0);
        assert_eq!((sim.player(id).hp, hits(&msgs)[0].2), (1, 8));
        assert!(!sim.player(id).is_dead());
    }
}

#[test]
fn health_is_paid_before_the_kill_that_fills_it_again() {
    let (mut sim, id) = duel(HEAVENS);
    let player = sim.player(id);
    (player.level, player.exp) = (5, crate::growth::exp_need(5) - 1);
    sim.world.monsters.all[0].hp = 1;
    let msgs = sim.cast(id, HEAVENS, 0);
    assert_eq!(hits(&msgs)[0].3, hit_kind::OVER_TIME);
    let player = sim.player(id);
    assert_eq!((player.level, player.hp), (6, player.stats.max_hp));
}

#[test]
fn a_screen_without_a_foe_is_refused_and_costs_nothing() {
    for skill in MELEE.chain([RAIN]) {
        let foxes = [(FOX, OUTSIDE[0].0, OUTSIDE[0].1), (FOX, 61, 60)];
        let mut sim = Sim::with_monsters(&foxes);
        sim.hold_monsters();
        sim.world.monsters.all[1].mood = crate::monster::Mood::Return;
        let id = sim.join(master("가", skill_of(skill).weapon, 60, 60));
        sim.advance();
        let before = sim.world.save(id);
        // 화면 밖의 몬스터를 골랐어도 마찬가지다.
        let far = sim.monster(0).id;
        sim.skill(id, skill, far);
        let refused = [ServerMsg::Reject {
            code: reject::OUT_OF_RANGE,
        }];
        assert_eq!(sim.tick(id), refused, "스킬 {skill}");
        assert_eq!(sim.world.save(id), before);
        assert!(sim.player(id).cooldowns.left(0).is_empty());

        // 쉬지도 않으므로 몬스터가 들어서면 바로 나간다.
        sim.world.monsters.all[1].mood = crate::monster::Mood::Chase;
        sim.skill(id, skill, 0);
        assert_eq!(accepted(&sim.tick(id)), [skill]);
    }
    // 천수관음은 다른 스킬처럼 그냥 나간다.
    let mut sim = Sim::new();
    let id = sim.join(master("가", BEADS, 60, 60));
    sim.advance();
    sim.skill(id, THOUSAND_HANDS, 0);
    assert_eq!(accepted(&sim.tick(id)), [THOUSAND_HANDS]);
}

/// `level`이 들 수 있는, 강화하지 않은 일반 무기.
fn plain_weapon(weapon: u8, level: u8) -> u8 {
    let items = GameData::load().items().iter();
    let usable =
        items.filter(|i| i.kind == ItemKind::Weapon(weapon) && i.grade == 0 && i.level <= level);
    usable.max_by_key(|item| item.level).unwrap().id
}

#[test]
fn a_foe_of_my_level_falls_to_one_blow_or_to_the_second_drop() {
    let data = GameData::load();
    for level in [1, 5, 10, 15, 20, 25, 30] {
        // 1레벨 몬스터는 없다. 바깥 땅의 몬스터는 환생한 사람의 상대다.
        let peers = data.monsters.iter();
        let peers = peers.filter(|kind| kind.count > 0 && kind.zone.outer().is_none());
        let near = peers.filter(|kind| kind.level <= level.max(2));
        let peer = near.max_by_key(|kind| kind.level).unwrap();
        for skill in MELEE.chain([RAIN]) {
            let weapon = skill_of(skill).weapon;
            let mut sim = Sim::with_monsters(&[(peer.id, 91, 90)]);
            sim.hold_monsters();
            let id = sim.join(CharacterSave {
                level,
                items: sim_items(&[(plain_weapon(weapon, level), slot::MAIN)]),
                ..master("가", weapon, 90, 90)
            });
            sim.advance_by(5);
            let foe = sim.monster(0).id;
            let falls = |msgs: &[ServerMsg]| msgs.contains(&ServerMsg::Death { id: foe });
            sim.skill(id, skill, 0);
            let first = falls(&sim.tick(id));
            let place = format!("{level}레벨, 스킬 {skill}, {}레벨 몬스터", peer.level);
            if skill != RAIN {
                assert!(first, "{place}");
                continue;
            }
            assert!(!first, "{place}");
            sim.advance_by(9);
            assert!(falls(&sim.tick(id)), "{place}");
        }
    }
}

/// 화면이 아는 `skill`의 남은 틱.
fn left(client: &Client, skill: u8, now: u32) -> u32 {
    let until = client.cooldowns.get(&skill);
    until.map_or(0, |until| until.saturating_sub(now))
}

#[test]
fn an_ultimate_waits_its_three_minutes_even_while_i_am_away() {
    // 나간 사람을 잊는 때와 어긋나지 않도록 여러 때에 쓴다.
    for start in [1, 900, 1799] {
        let (mut sim, id) = duel(HEAVENS);
        sim.advance_by(start);
        sim.skill(id, HEAVENS, 0);
        assert_eq!(accepted(&sim.tick(id)), [HEAVENS]);
        let used = sim.world.tick;
        let save = sim.leave(id);
        sim.advance_by(610);
        let id = sim.join(save);
        sim.skill(id, HEAVENS, 0);
        assert_eq!(refusals(&sim.tick(id)), [reject::COOLDOWN]);
        let now = sim.world.tick;
        assert_eq!(now - used, 611);
        assert_eq!(left(&sim.clients[&id], HEAVENS, now), 1800 - 611);

        // 거의 끝날 때까지 나가 있어도 이어진다.
        let save = sim.leave(id);
        sim.advance_by(used + 1796 - now);
        let id = sim.join(save);
        sim.skill(id, HEAVENS, 0);
        assert_eq!(refusals(&sim.tick(id)), [reject::COOLDOWN]);
        sim.advance_by(2);
        sim.skill(id, HEAVENS, 0);
        assert_eq!(accepted(&sim.tick(id)), [HEAVENS]);
        assert_eq!(sim.world.tick, used + 1800);
    }
}
