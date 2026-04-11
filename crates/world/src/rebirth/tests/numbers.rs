//! 은혜의 계산. 브라우저와 부하 봇도 같은 답을 내야 한다.

use protocol::status;

use super::*;
use crate::data::skill::EffectKind;
use crate::data::ticks;
use crate::focus::Focus;
use crate::stats::Stats;
use crate::status::Lasting;
use crate::world::testing::{effects, hits};

const FOX: u8 = 7;
/// 카타나의 여덟 스킬은 9~16번이다.
const DRAW: u8 = 9;
/// 오브의 고양.
const INSPIRE: u8 = 57;

/// `level`인 사람이 `items`를 끼고 `power`번 고른 카타나의 공격력.
fn atk(level: u8, items: &[(u8, u8, u8)], power: u16) -> u32 {
    let boons = chosen(KATANA, 0, power);
    let mut sim = Sim::new();
    let save = CharacterSave {
        level,
        ..elder(items, boons)
    };
    let id = sim.join(save);
    let player = sim.player(id);
    let bare = Stats::of(level, &player.bag, &Boons::default());
    let now = player.stats;
    let grown = |whole: u32| whole * boons.body_percent() / 100;
    assert_eq!(
        (now.max_hp, u32::from(now.max_mp), u32::from(now.def)),
        (
            grown(bare.max_hp),
            u32::from(bare.max_mp) * boons.mp_percent() / 100,
            grown(bare.def.into()).min(65_535)
        ),
        "공격력 은혜는 공격력에만 곱한다"
    );
    now.atk
}

/// 무엇을 골랐든 환생한 횟수만큼 몸이 단단해진다.
#[test]
fn every_rebirth_hardens_the_body_by_a_tenth_of_the_first() {
    let gear = [
        (12, 10, slot::MAIN),
        (59, 10, slot::ARMOR),
        (65, 10, slot::ACCESSORY),
    ];
    let body = |boons: Boons| {
        let mut sim = Sim::new();
        let id = sim.join(CharacterSave {
            level: 30,
            ..elder(&gear, boons)
        });
        let Stats {
            max_hp,
            max_mp,
            def,
            ..
        } = sim.player(id).stats;
        (max_hp, max_mp, def)
    };
    let times = [0, 1, 3, 35, 1000].map(|times| body(chosen(KATANA, 0, times)));
    let (hp, def) = (times[0].0, u32::from(times[0].2));
    for ((max_hp, _, now), percent) in times.into_iter().zip([100, 110, 130, 450, 10_100]) {
        assert_eq!(max_hp, hp * percent / 100);
        assert_eq!(u32::from(now), def * percent / 100);
    }
    let boons = |slots, speed| Boons {
        slots,
        speed,
        ..Boons::default()
    };
    assert_eq!(body(boons(1, 2)), times[2], "어느 은혜인지는 묻지 않는다");
    // 끝없이 환생해도 넘치지 않는다.
    let (most_hp, _, most_def) = body(chosen(KATANA, 0, u16::MAX));
    assert_eq!((most_hp, most_def), (hp * 655_450 / 100, 65_535));
}

/// 재사용 은혜로 스킬을 두 배 자주 쓰게 되는 만큼만 마력이 는다.
#[test]
fn every_rebirth_adds_a_fiftieth_of_the_first_mana_until_it_doubles() {
    // 30레벨 오브 210에 먹구름 오브 +10의 마력 108.
    let gear = [(48, 10, slot::MAIN)];
    let mana = |boons: Boons| {
        let mut sim = Sim::new();
        let id = sim.join(CharacterSave {
            level: 30,
            ..elder(&gear, boons)
        });
        sim.player(id).stats.max_mp
    };
    let first = mana(Boons::default());
    assert_eq!(first, 318);
    let after = [1, 2, 25, 49, 50, 51, 1000, u16::MAX].map(|times| mana(chosen(KATANA, 0, times)));
    assert_eq!(after, [324, 330, 477, 629, 636, 636, 636, 636]);
    let boons = |slots, speed| Boons {
        slots,
        speed,
        ..Boons::default()
    };
    assert_eq!(mana(boons(1, 1)), 330, "어느 은혜인지는 묻지 않는다");
}

#[test]
fn power_multiplies_the_whole_attack_and_rounds_down() {
    let wood = [(7, 0, slot::MAIN)];
    let storm = [(12, 6, slot::MAIN), (65, 0, slot::ACCESSORY)];
    let times = [0, 1, 2, 10, 30];
    assert_eq!(times.map(|n| atk(1, &wood, n)), [15, 16, 18, 30, 60]);
    assert_eq!(times.map(|n| atk(30, &storm, n)), [142, 156, 170, 284, 568]);
    // 2바이트를 넘어도 멈추지 않는다.
    let last = [4604, 4606, u16::MAX];
    assert_eq!(last.map(|n| atk(30, &storm, n)), [65_518, 65_547, 930_739]);
    // 다른 무기를 들면 듣지 않는다.
    assert_eq!(
        atk(1, &[(1, 0, slot::MAIN)], 30),
        atk(1, &[(1, 0, slot::MAIN)], 0)
    );
}

#[test]
fn the_boon_follows_the_weapon_in_hand() {
    let mut sim = Sim::new();
    let gear = [(7, 0, slot::MAIN), (1, 0, slot::SPARE)];
    let id = sim.join(CharacterSave {
        level: 1,
        ..elder(&gear, chosen(KATANA, 0, 10))
    });
    sim.advance();
    assert_eq!(sim.player(id).stats.atk, 30);
    sim.swap(id);
    assert_eq!(sim.player(id).stats.atk, 14, "언월도에는 고르지 않았다");
}

#[test]
fn blows_grow_past_sixteen_bits() {
    let mut sim = Sim::with_monsters(&[(FOX, 91, 90)]);
    sim.hold_monsters();
    let id = sim.join(CharacterSave {
        pos: Some(Pos::new(90, 90)),
        ..elder(&[(12, 10, slot::MAIN)], chosen(KATANA, 0, u16::MAX))
    });
    sim.advance_by(5);
    let fox = &mut sim.world.monsters.all[0];
    (fox.hp, fox.max_hp) = (100_000_000, 100_000_000);
    let now = sim.world.tick;
    let buff = Lasting::new(EffectKind::AtkUp, 0.75, 0, id, now, 1000);
    sim.player(id).statuses.put(buff, id, now);
    let atk = sim.player(id).atk();
    assert_eq!(atk, sim.player(id).stats.atk * 7 / 4);
    let fox = sim.monster(0).id;
    sim.attack(id, fox);
    let blow = hits(&sim.tick(id))[0].2;
    let def = sim.world.data.monsters[usize::from(FOX) - 1].def;
    assert_eq!(blow, atk - u32::from(def));
    sim.advance_by(10);
    let before = sim.monster(0).hp;
    sim.skill(id, DRAW, fox);
    let blow = hits(&sim.tick(id))[0].2;
    assert!(blow > 2 * atk, "피해는 자르지 않는다");
    assert_eq!(sim.monster(0).hp, before - blow);
}

#[test]
fn an_orb_shares_its_boon_through_its_buffs() {
    let mut sim = Sim::new();
    for (power, percent) in [(0, 39), (1, 40), (2, 41), (10, 49), (u16::MAX, 75)] {
        let mut save = elder(&[(48, 8, slot::MAIN)], chosen(ORB, 0, power));
        save.focus.counts[index_of(ORB)] = 3;
        let id = sim.join(save);
        sim.advance();
        let scale = sim.world.effect_scale(sim.world.slot(id).unwrap());
        if power <= 10 {
            assert!((0.2 * scale - f64::from(percent) / 100.0).abs() < 1e-9);
        }
        let msgs = sim.cast(id, INSPIRE, 0);
        let told = effects(&msgs)
            .into_iter()
            .find(|e| e.1 == status::ATK_UP)
            .unwrap();
        assert_eq!(told.2, percent, "{power}번");
        sim.leave(id);
    }
}

#[test]
fn only_the_weapons_that_help_others_scale_effects_with_power() {
    // 공격력이 3인 버들 염주와, 배율이 전념으로만 정해지는 카타나.
    for (weapon, item, scales) in [(BEADS, 49, [1.03, 1.06]), (KATANA, 7, [1.0, 1.0])] {
        let mut sim = Sim::new();
        for (power, expected) in [0, 10].into_iter().zip(scales) {
            let id = sim.join(elder(&[(item, 0, slot::MAIN)], chosen(weapon, 0, power)));
            let scale = sim.world.effect_scale(sim.world.slot(id).unwrap());
            assert!((scale - expected).abs() < 1e-9, "무기 {weapon}: {scale}");
            sim.leave(id);
        }
    }
}

fn skills_of(weapon: u8) -> Vec<&'static Skill> {
    GameData::load().skills_of(weapon).collect()
}

/// `times`번 고른 `weapon`의 스킬마다 재사용(ms). 필살기와 이동 스킬이 맨 뒤다.
fn cooldowns(weapon: u8, times: u8) -> Vec<u32> {
    let boons = chosen(weapon, times, 0);
    let skills = skills_of(weapon);
    skills
        .iter()
        .map(|skill| boons.cooldown_ms(skill))
        .collect()
}

#[test]
fn cooldowns_shrink_a_second_at_a_time_down_to_nothing() {
    for (times, seconds) in [
        (0, [4, 6, 8, 11, 22, 16, 11, 28, 180, 7]),
        (1, [3, 5, 7, 10, 21, 15, 10, 27, 179, 6]),
        (4, [0, 2, 4, 7, 18, 12, 7, 24, 176, 3]),
        (14, [0, 0, 0, 0, 8, 2, 0, 14, 166, 0]),
        (28, [0, 0, 0, 0, 0, 0, 0, 0, 152, 0]),
        (180, [0; 10]),
        (255, [0; 10]),
    ] {
        let ms = seconds.map(|second: u32| second * 1000);
        assert_eq!(cooldowns(KATANA, times), ms, "{times}번");
    }
    let shrunk = |times: u8| {
        let (before, now) = (cooldowns(KATANA, times - 1), cooldowns(KATANA, times));
        let both = before[..8].iter().zip(&now[..8]);
        both.filter(|(before, now)| now < before).count()
    };
    let expected = [8, 8, 8, 8, 7, 7, 6, 6, 5, 5, 5, 3, 3, 3, 3, 3];
    assert_eq!((1..=16).map(shrunk).collect::<Vec<_>>(), expected);
    assert_eq!([22, 23, 28, 29].map(shrunk), [2, 1, 1, 0]);
}

#[test]
fn a_cooldown_can_be_chosen_while_any_skill_still_shrinks() {
    let most = |weapon: u8| {
        let mut boons = Boons::default();
        while let Ok(next) = boons.with_one_more(boon::COOLDOWN, weapon) {
            boons = next;
        }
        boons.cooldowns[index_of(weapon)]
    };
    let all: Vec<u8> = (1..=WEAPON_KINDS).map(most).collect();
    // 가장 긴 필살기가 0초가 될 때까지다.
    assert_eq!(all, [180, 180, 180, 180, 180, 120, 120, 180, 120]);
    let common = |weapon: u8| {
        let shrinks = |times: &u8| {
            let (before, now) = (cooldowns(weapon, times - 1), cooldowns(weapon, *times));
            before[..8] != now[..8]
        };
        (1..=255).filter(shrinks).max().unwrap()
    };
    let all: Vec<u8> = (1..=WEAPON_KINDS).map(common).collect();
    assert_eq!(all, [28, 28, 28, 30, 28, 28, 28, 32, 30]);
}

#[test]
fn the_other_boons_end_where_the_table_says() {
    let count = |boon: u8, weapon: u8| {
        let mut boons = Boons::default();
        let mut times = 0u32;
        while let Ok(next) = boons.with_one_more(boon, weapon) {
            (boons, times) = (next, times + 1);
            assert_eq!(u32::from(boons.rebirths()), times);
            if times == 1000 {
                break;
            }
        }
        times
    };
    assert_eq!((count(boon::SLOT, 0), count(boon::SPEED, 0)), (7, 4));
    assert_eq!(count(boon::POWER, KATANA), 1000, "공격력은 끝이 없다");
    let full = chosen(KATANA, 0, u16::MAX);
    assert_eq!(full.with_one_more(boon::POWER, KATANA), Ok(full));
    let more = full.with_one_more(boon::POWER, GLAIVE).unwrap();
    assert_eq!(more.rebirths(), u16::MAX, "횟수는 넘치지 않는다");
    let steps = [0, 1, 2, 3, 4].map(|speed| {
        let boons = Boons {
            speed,
            ..Boons::default()
        };
        boons.step_ms()
    });
    assert_eq!(steps, [300, 200, 150, 100, 75]);
}

#[test]
fn the_cooldown_that_is_told_is_the_one_that_is_kept() {
    let kinds = [(KATANA, 7), (BOW, 37), (ORB, 43)].into_iter();
    let cases = kinds.flat_map(|kind| [0, 1, 2, 7, 14, 180].map(|times| (kind, times)));
    for ((weapon, item), times) in cases {
        for skill in skills_of(weapon) {
            let mut sim = Sim::with_monsters(&[(FOX, 91, 90)]);
            sim.hold_monsters();
            let id = sim.join(CharacterSave {
                pos: Some(Pos::new(90, 90)),
                focus: Focus {
                    counts: [6; 9],
                    band: 0,
                },
                ..elder(&[(item, 0, slot::MAIN)], chosen(weapon, times, 0))
            });
            sim.advance_by(5);
            let fox = sim.monster(0).id;
            let mut used = Vec::new();
            for tick in 0..=ticks(skill.cooldown_ms) {
                sim.player(id).mp = skill.mp;
                sim.world.monsters.all[0].hp = 10_000;
                sim.skill(id, skill.id, fox);
                let told = sim.tick(id).into_iter().find_map(|msg| match msg {
                    ServerMsg::Cooldown { skill, ms } => Some((skill, ms)),
                    _ => None,
                });
                used.extend(told.map(|told| (tick, told)));
                if used.len() == 2 {
                    break;
                }
            }
            let ms = chosen(weapon, times, 0).cooldown_ms(skill);
            let told = (skill.id, ms);
            // 재사용이 0초가 되어도 스킬을 쓴 뒤에는 모두가 잠깐 쉰다.
            let again = (ms / 100).max(GameData::load().weapons.skill_rest_ticks);
            assert_eq!(used, [(0, told), (again, told)], "{times}번");
        }
    }
}
