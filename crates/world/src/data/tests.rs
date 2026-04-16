use protocol::{look, slot};

use super::skill::{EffectKind, Shape, Target, To, Unlock};
use super::*;
use crate::map::Pos;
use crate::zone::{Zone, zone_at};

impl GameData {
    /// 제단을 `altar`로, 모든 몬스터를 그 구역으로 옮긴 표. 아직 몬스터가 없는 곳에서도
    /// 규칙이 맞는지 볼 때 쓴다.
    pub(crate) fn moved_to(altar: Pos) -> &'static Self {
        let to = format!(r#""x": {}, "y": {}"#, altar.x, altar.y);
        let monsters = &broken(FILES.monsters, r#""x": 228, "y": 236"#, &to);
        let mut data = Self::parse(Files { monsters, ..FILES }).unwrap();
        for kind in &mut data.monsters {
            kind.zone = zone_at(altar);
        }
        Box::leak(Box::new(data))
    }
}

#[test]
fn rounding_ignores_float_noise() {
    assert_eq!(floor(2.2 * 15.0), 33);
    assert_eq!(floor(1.1 * 1.1 * 100.0), 121);
    assert_eq!(floor(32.99), 32);
    assert_eq!(
        [10.0 * 0.7, 1.1 * 1.1 * 100.0, 42.5].map(ceil),
        [7, 121, 43]
    );
}

#[test]
fn the_real_tables_say_what_the_rules_say() {
    let data = GameData::load();
    assert_eq!((data.skills.len(), data.items.len()), (90, 176));
    let ranges = (1..=9).map(|kind| data.weapons.kind(kind).range);
    assert_eq!(ranges.collect::<Vec<_>>(), [2, 1, 1, 1, 1, 5, 6, 4, 1]);
    let supporters = (1..=9).filter(|&kind| data.weapons.kind(kind).supports);
    assert_eq!(supporters.collect::<Vec<_>>(), [8, 9], "오브와 염주");

    // 성운은 효과가 셋이고, 화염구는 대상 주변 한 칸이다.
    let nebula = data.skill(64).unwrap();
    assert_eq!(nebula.unlock, Unlock::Focus(3));
    assert_eq!(
        (nebula.power, nebula.hits, nebula.effects.len()),
        (0.0, 0, 3)
    );
    let regen = nebula.effects[2];
    assert_eq!((regen.kind, regen.to), (EffectKind::Regen, To::Allies));
    let fireball = data.skill(41).unwrap();
    assert_eq!(
        (fireball.shape, fireball.target),
        (Shape::Circle(1), Target::Enemy)
    );
    let levels = [3, 4, 5].map(|id| data.skill(id).unwrap().unlock);
    assert_eq!(levels, [10, 20, 30].map(Unlock::Level));

    // 필살기는 73번부터 무기마다 하나씩이다.
    let ultimate = |weapon: u8| data.skill(72 + weapon).unwrap();
    assert_eq!((data.weapons.focus.bands, data.weapons.focus.max), (3, 6));
    for weapon in 1..=9 {
        let skill = ultimate(weapon);
        assert_eq!((skill.weapon, skill.unlock), (weapon, Unlock::Focus(6)));
        assert_eq!((skill.mp, skill.hits), (30, 1));
        assert!(skill.effects.is_empty());
        let (power, cooldown, shape, target) = match weapon {
            1..=5 => (8.0, 180_000, Shape::Screen, Target::Me),
            6 | 7 => (4.0, 120_000, Shape::Circle(8), Target::Enemy),
            8 => (2.0, 180_000, Shape::Screen, Target::Me),
            _ => (4.0, 120_000, Shape::Circle(8), Target::Me),
        };
        assert_eq!((skill.power, skill.cooldown_ms), (power, cooldown));
        assert_eq!((skill.shape, skill.target), (shape, target));
        let hp_left = (weapon <= 5).then_some(0.1);
        let lasts_ms = (weapon == 8).then_some(10_000);
        assert_eq!((skill.hp_left, skill.lasts_ms), (hp_left, lasts_ms));
    }
    assert_eq!((ultimate(6).range, ultimate(7).range), (5, 6));

    // 이동 스킬은 82번부터 무기마다 하나씩이고, 활만 뒤로 물러난다.
    let steps = (1..=9).map(|weapon| {
        let skill = data.skill(81 + weapon).unwrap();
        assert_eq!((skill.weapon, skill.unlock), (weapon, Unlock::Base));
        assert_eq!((skill.target, skill.range), (Target::Me, 0));
        assert_eq!((skill.power, skill.hits), (0.0, 0));
        assert!(skill.effects.is_empty() && skill.hp_left.is_none() && skill.lasts_ms.is_none());
        (skill.shape, skill.cooldown_ms / 1000, skill.mp)
    });
    let expected = [
        (Shape::Step(4), 8, 6),
        (Shape::Step(5), 7, 6),
        (Shape::Step(3), 4, 4),
        (Shape::Step(3), 9, 6),
        (Shape::Step(4), 8, 6),
        (Shape::Step(6), 10, 10),
        (Shape::Backstep(4), 6, 5),
        (Shape::Step(5), 9, 8),
        (Shape::Step(5), 9, 8),
    ];
    assert_eq!(steps.collect::<Vec<_>>(), expected);

    let boss = data.monsters.last().unwrap();
    assert!(boss.is_boss() && boss.id == 10 && boss.count == 0);
    assert!(data.monsters[..9].iter().all(|kind| !kind.is_boss()));
    assert_eq!(data.boss.altar(), Pos::new(228, 236));
    assert_eq!(
        (data.shop.enhance.percent, data.shop.enhance.main_min),
        (8, 1)
    );
    assert_eq!(data.shop.enhance.max, 999);
    assert_eq!(data.starter(8).id, 43);

    let rebirth = &data.rebirth;
    assert_eq!((rebirth.max_slots, rebirth.max_speed()), (7, 4));
    assert_eq!(rebirth.step_ms, [300, 200, 150, 100, 75]);
    assert_eq!(rebirth.cooldown_step_ms, 1000);
    assert_eq!(rebirth.atk_percent, 10);
    assert_eq!((rebirth.mp_percent, rebirth.mp_max_percent), (2, 100));
}

/// 바깥 땅의 장비는 셋째 단계의 같은 장비를 단계마다 정한 만큼 키운 것이다.
#[test]
fn outer_gear_is_the_third_tier_grown_by_the_same_ratio() {
    let data = GameData::load();
    let of_tier = |tier: u8| {
        let mut items: Vec<_> = data.items.iter().filter(|item| item.tier == tier).collect();
        items.sort_by_key(|item| item.id);
        items
    };
    let third = of_tier(3);
    assert_eq!(third.len(), 22);
    for (tier, tenths) in (4..).zip([13, 16, 19, 22, 25]) {
        let items = of_tier(tier);
        assert_eq!(items.len(), third.len());
        for (item, base) in items.into_iter().zip(&third) {
            assert_eq!(
                (item.kind, item.grade, item.level),
                (base.kind, base.grade, 21),
                "{}",
                item.id
            );
            let stats = |of: &item::Item| [of.atk, of.def, of.hp, of.mp].map(u32::from);
            let grown = |base: u32| (base * tenths + 5) / 10;
            assert_eq!(stats(item), stats(base).map(grown), "{}", item.id);
            assert_eq!(item.sell_price, grown(base.sell_price), "{}", item.id);
        }
    }
}

/// 환생하기 전, 30레벨까지 크는 동안 만나는 몬스터. 마리 수와 자리는 `spawn`의 시험이 본다.
#[test]
fn the_monsters_of_the_first_life_keep_their_numbers() {
    let data = GameData::load();
    // 레벨, 체력, 공격력, 방어력, 먼저 덤비는 거리, 때리는 거리, 걷는 틱, 때리는 틱, 무리, 다시 나오는 틱.
    let table = [
        (1, "beginner", [2, 67, 6, 2, 0, 1, 6, 20, 1, 120]),
        (2, "beginner", [5, 114, 10, 5, 0, 1, 5, 18, 1, 120]),
        (3, "beginner", [8, 161, 15, 8, 0, 1, 5, 18, 1, 120]),
        (4, "middle", [12, 279, 36, 12, 4, 1, 5, 16, 1, 200]),
        (5, "middle", [15, 338, 42, 15, 6, 1, 4, 15, 2, 200]),
        (6, "middle", [18, 396, 49, 18, 4, 1, 6, 18, 1, 200]),
        (7, "advanced", [22, 474, 79, 22, 6, 1, 3, 15, 2, 250]),
        (8, "advanced", [25, 532, 86, 25, 6, 1, 4, 16, 2, 250]),
        (9, "advanced", [28, 591, 93, 28, 7, 1, 3, 15, 2, 250]),
    ];
    for (id, zone, numbers) in table {
        let kind = data.monsters.iter().find(|kind| kind.id == id).unwrap();
        assert_eq!(Some(kind.zone), Zone::named(zone), "{id}");
        let real = [
            u32::from(kind.level),
            kind.hp,
            u32::from(kind.atk),
            u32::from(kind.def),
            u32::from(kind.aggro_range),
            u32::from(kind.attack_range),
            kind.move_ticks,
            kind.attack_ticks,
            kind.group as u32,
            kind.respawn_ticks,
        ];
        assert_eq!(real, numbers, "{id}");
    }
    assert_eq!(data.drop_chance, [0.05, 0.01, 0.001]);
    let share = &data.share;
    assert_eq!((share.together, share.help_min), (2.0, 0.5));
    assert_eq!((share.help_ticks, share.level_gap), (100, 5));
    assert_eq!(Some(share.touch_zone), Zone::named("beginner"));
}

/// 구역마다 칠흑 범에 곱한 (체력, 공격력, 방어력, 보상 %).
const OUTER_LANDS: [(&str, [f64; 3], u32); 13] = [
    ("east_1", [1.2, 1.1, 1.0], 120),
    ("east_2", [1.5, 1.5, 1.1], 130),
    ("east_3", [1.8, 1.8, 1.2], 145),
    ("west_1", [2.5, 2.5, 1.5], 175),
    ("west_2", [3.2, 3.2, 1.75], 200),
    ("west_3", [4.1, 3.9, 2.0], 225),
    ("heaven", [6.0, 5.2, 2.5], 230),
    ("paradise", [8.0, 6.2, 2.8], 290),
    ("hell_west", [9.0, 8.0, 3.6], 280),
    ("hell_east", [18.0, 14.0, 4.5], 400),
    ("space_1", [180.0, 40.0, 9.0], 1500),
    ("space_2", [260.0, 55.0, 10.5], 2100),
    ("space_3", [360.0, 70.0, 12.0], 3000),
];

/// 바깥 몬스터의 수치는 모두 칠흑 범 × 구역 × 싸우는 방식이다. 하나를 고칠 때 나머지를 잊지 않게 한다.
#[test]
fn outer_monsters_are_the_tiger_grown_by_land_and_by_style() {
    // 떼, 사냥꾼, 쏘는 것, 버티는 것, 큰 것.
    let styles = [
        [0.7, 0.7, 0.8],
        [0.85, 1.0, 0.9],
        [0.75, 0.85, 0.7],
        [1.4, 0.9, 1.3],
        [1.5, 1.3, 1.0],
    ];
    let round = |value: f64| (value + 0.5 + 1e-9).floor();
    let data = GameData::load();
    let mut seen = 0;
    for (key, land, reward) in OUTER_LANDS {
        let zone = Zone::named(key).unwrap();
        assert!(zone.outer().is_some(), "{key}");
        for kind in data.monsters.iter().filter(|kind| kind.zone == zone) {
            let real = [f64::from(kind.hp), kind.atk.into(), kind.def.into()];
            let fits = styles.iter().find(|style| {
                let tiger = [591.0, 93.0, 28.0];
                (0..3).all(|i| real[i] == round(tiger[i] * land[i] * style[i]))
            });
            let style = fits.unwrap_or_else(|| panic!("{} {real:?}", kind.id));
            assert_eq!(f64::from(kind.reward), round(f64::from(reward) * style[0]));
            assert_eq!((kind.level, kind.min_damage_ratio), (30, 0.25));
            seen += 1;
        }
    }
    assert_eq!(seen, 43);
    // 가운데 땅은 보상도 최소 피해도 붙지 않는다.
    let home = data
        .monsters
        .iter()
        .filter(|kind| kind.zone.outer().is_none());
    let home: Vec<_> = home.filter(|kind| !kind.is_boss()).collect();
    assert_eq!(home.len(), 9);
    let plain = |kind: &&Kind| (kind.reward, kind.min_damage_ratio) == (100, 0.0);
    assert!(home.iter().all(plain));
}

/// 갈수록 어렵고, 우주는 지옥의 백 배다. 어려움은 체력 × 공격력으로 잰다.
#[test]
fn each_land_is_harder_and_space_is_a_hundred_times_hell() {
    let toil = |key: &str| {
        let (_, [hp, atk, _], _) = OUTER_LANDS.iter().find(|land| land.0 == key).unwrap();
        hp * atk
    };
    let ranks = OUTER_LANDS.map(|(key, ..)| Zone::named(key).unwrap().rank());
    assert!(ranks.is_sorted());
    let toils = OUTER_LANDS.map(|(key, ..)| toil(key));
    assert!(toils.windows(2).all(|two| two[0] < two[1]), "{toils:?}");
    assert_eq!(toil("space_1").round(), 100.0 * toil("hell_west").round());
    assert_eq!(toil("space_3").round(), 100.0 * toil("hell_east").round());
    let between = toil("space_2") / 100.0;
    assert!((toil("hell_west")..toil("hell_east")).contains(&between));
}

/// 땅의 배수가 차례대로여도, 센 몬스터가 드문 땅은 실제로는 앞의 땅보다 쉬울 수 있다.
#[test]
fn the_monsters_placed_in_each_land_are_harder_than_those_before() {
    let data = GameData::load();
    // 놓인 마릿수로 평균한 체력 × 공격력과, 가장 센 것의 그 값.
    let toils = |key: &str| {
        let zone = Zone::named(key).unwrap();
        let toil = |kind: &Kind| u64::from(kind.hp) * u64::from(kind.atk);
        let own = data.monsters.iter().filter(|kind| kind.zone == zone);
        // 보스는 마릿수가 0이다.
        let own: Vec<_> = own.filter(|kind| kind.count > 0).collect();
        let count: u64 = own.iter().map(|kind| kind.count as u64).sum();
        let whole: u64 = own.iter().map(|kind| kind.count as u64 * toil(kind)).sum();
        let most = own.iter().map(|kind| toil(kind)).max();
        (whole / count, most.unwrap())
    };
    let keys = ["advanced"]
        .into_iter()
        .chain(OUTER_LANDS.map(|land| land.0));
    let lands: Vec<_> = keys.map(toils).collect();
    for two in lands.windows(2) {
        assert!(two[0].0 < two[1].0 && two[0].1 < two[1].1, "{lands:?}");
    }
}

#[test]
fn numbers_outside_the_tables_find_nothing() {
    let data = GameData::load();
    for id in [0, 91, 255] {
        assert!(data.skill(id).is_none());
    }
    for id in [0, 177, 255] {
        assert!(data.item(id).is_none() && data.weapon_of(id).is_none());
    }
    assert!(data.weapon_of(54).is_some() && data.weapon_of(55).is_none());
    assert!(data.shop.entry(0).is_none() && data.shop.entry(23).is_none());
}

#[test]
fn gear_fits_only_its_own_slots() {
    let data = GameData::load();
    let slots = |id: u8| {
        let item = data.item(id).unwrap();
        (0..=255).filter(|&s| item.fits(s)).collect::<Vec<u8>>()
    };
    assert_eq!(slots(1), [1, 2, 5, 6, 7, 8, 9, 10, 11]);
    assert_eq!(slots(55), [slot::ARMOR]);
    assert_eq!(slots(61), [slot::ACCESSORY]);
}

/// `file`에서 처음 나오는 `from`을 바꾼다.
fn broken(file: &str, from: &str, to: &str) -> String {
    assert!(file.contains(from), "{from}");
    file.replacen(from, to, 1)
}

/// 바꾼 데이터를 거절하는 이유에 `why`가 들어 있어야 한다.
fn refuses(files: Files<'_>, why: &str) {
    let error = GameData::parse(files).err();
    let error = error.unwrap_or_else(|| panic!("받아들임: {why}"));
    assert!(error.contains(why), "{error}");
}

#[test]
fn bad_weapons_are_refused_at_start() {
    for (from, to, why) in [
        (r#"{"id": 1,"#, r#"{"id": 7,"#, "count up from 1"),
        (r#""range": 2"#, r#""range": 0"#, "range"),
        (
            r#""attack_ticks": 11"#,
            r#""attack_ticks": 0"#,
            "attack_ticks",
        ),
        (r#""hp": [50, 9]"#, r#""hp": [0, 0]"#, "hp must be positive"),
        (r#""atk": [8, 2.1]"#, r#""atk": [8, 9999]"#, "fit in u16"),
        (r#""bands": 3"#, r#""bands": 2"#, "focus bands"),
        (r#""max": 6"#, r#""max": 2"#, "every band of one life"),
        (
            r#""swap_cooldown_ms": 1500"#,
            r#""swap_cooldown_ms": 0"#,
            "swap",
        ),
        (r#""key": "beads""#, r#""name2": "beads""#, "missing field"),
    ] {
        let weapons = &broken(FILES.weapons, from, to);
        refuses(Files { weapons, ..FILES }, why);
    }
}

#[test]
fn bad_skills_are_refused_at_start() {
    for (from, to, why) in [
        (r#""order": 1"#, r#""order": 0"#, "count up together"),
        (r#""unlock": "level1""#, r#""unlock": "focus1""#, "unlock"),
        (
            r#""cooldown_ms": 4000"#,
            r#""cooldown_ms": 900000"#,
            "remembers",
        ),
        (r#""range": 2"#, r#""range": 0"#, "range must be positive"),
        (r#""range": 2"#, r#""range": 40"#, "within sight"),
        (r#""shape": "arc""#, r#""shape": "star""#, "unknown variant"),
        (r#""shape": "arc""#, r#""shape": "single""#, "size"),
        (
            r#""shape": "circle""#,
            r#""shape": "line""#,
            "need an enemy",
        ),
        (r#""power": 1.4"#, r#""power": 0"#, "go together"),
        (r#""ms": 1000}"#, r#""ms": 0}"#, "ms must fit"),
        (r#""value": 0.4"#, r#""value": 4"#, "between 0 and 1"),
        (r#""kind": "stun""#, r#""kind": "nap""#, "unknown variant"),
        (r#""kind": "atk_up""#, r#""kind": "atk_down""#, "wrong side"),
        (
            r#""kind": "stun", "to": "target""#,
            r#""kind": "stun", "to": "self""#,
            "wrong side",
        ),
        (
            "[0, 1, 2, 5, 3, 6, 4, 7, 8, 9]",
            "[0, 1, 2, 5, 3, 6, 4, 7, 8]",
            "key_order",
        ),
        ("4, 7, 8, 9]", "4, 7, 7, 9]", "key_order"),
    ] {
        let skills = &broken(FILES.skills, from, to);
        refuses(Files { skills, ..FILES }, why);
    }
}

#[test]
fn bad_ultimates_are_refused_at_start() {
    let last = r#""weapon": 9, "order": 8"#;
    let screen = r#""range": 0, "shape": "screen", "size": 0"#;
    let price = r#""hp_left": 0.1"#;
    let length = r#""lasts_ms": 10000"#;
    for (from, to, why) in [
        (
            last,
            r#""weapon": 8, "order": 8"#,
            "skill 81: id, weapon and order",
        ),
        (
            last,
            r#""weapon": 9, "order": 7"#,
            "skill 81: id, weapon and order",
        ),
        (r#""focus6""#, r#""focus4""#, "skill 73: unlock"),
        (
            r#""cooldown_ms": 180000"#,
            r#""cooldown_ms": 180100"#,
            "remembers",
        ),
        (
            screen,
            r#""range": 0, "shape": "screen", "size": 8"#,
            "size",
        ),
        (
            r#""range": 5, "shape": "circle", "size": 8"#,
            r#""range": 5, "shape": "screen", "size": 0"#,
            "only the caster",
        ),
        (price, r#""hp_left": 0"#, "between 0 and 1"),
        (price, r#""hp_left": 1"#, "between 0 and 1"),
        // 천벌은 적을 고르고, 기세는 피해가 없다.
        (
            r#""power": 4, "effects": []"#,
            r#""power": 4, "effects": [], "hp_left": 0.1"#,
            "needs power and self",
        ),
        (
            r#""name": "기세","#,
            r#""name": "기세", "hp_left": 0.1,"#,
            "needs power and self",
        ),
        (length, r#""lasts_ms": 0"#, "whole seconds"),
        (length, r#""lasts_ms": 1500"#, "whole seconds"),
        (length, r#""lasts_ms": 66000"#, "whole seconds"),
        (
            r#""name": "회전참","#,
            r#""name": "회전참", "lasts_ms": 1000,"#,
            "only a screen",
        ),
    ] {
        let skills = &broken(FILES.skills, from, to);
        refuses(Files { skills, ..FILES }, why);
    }
    // 여섯째 전념에 필살기가 열리므로, 한쪽만 바꾸면 안 된다.
    let weapons = &broken(FILES.weapons, r#""max": 6"#, r#""max": 5"#);
    refuses(Files { weapons, ..FILES }, "skill 73: unlock");
}

#[test]
fn bad_moves_are_refused_at_start() {
    let last = r#""weapon": 9, "order": 9"#;
    let step = r#""shape": "step", "size": 4"#;
    for (from, to, why) in [
        (
            last,
            r#""weapon": 8, "order": 9"#,
            "skill 90: id, weapon and order",
        ),
        (
            last,
            r#""weapon": 9, "order": 8"#,
            "skill 90: id, weapon and order",
        ),
        (
            r#""order": 9, "unlock": "base""#,
            r#""order": 9, "unlock": "level1""#,
            "skill 82: unlock",
        ),
        (step, r#""shape": "step", "size": 0"#, "size"),
        (step, r#""shape": "step", "size": 40"#, "within sight"),
        (step, r#""shape": "hop", "size": 4"#, "unknown variant"),
        // 이동 스킬만 옮겨 가고, 이동 스킬은 옮겨 가기만 한다.
        (
            step,
            r#""shape": "circle", "size": 4"#,
            "only the move skill steps",
        ),
        (
            r#""shape": "arc", "size": 2"#,
            r#""shape": "backstep", "size": 2"#,
            "only the move skill steps",
        ),
        (
            r#""key": "glaive_stride", "name": "질풍보", "weapon": 1, "order": 9, "unlock": "base", "mp": 6, "cooldown_ms": 8000, "target": "self", "range": 0"#,
            r#""key": "glaive_stride", "name": "질풍보", "weapon": 1, "order": 9, "unlock": "base", "mp": 6, "cooldown_ms": 8000, "target": "enemy", "range": 4"#,
            "hurts nobody",
        ),
    ] {
        let skills = &broken(FILES.skills, from, to);
        refuses(Files { skills, ..FILES }, why);
    }
    // 무기 하나의 이동 스킬이 빠지면 수가 맞지 않는다.
    let cut = FILES.skills.rfind(",\n    {\"id\": 90").unwrap();
    let skills = &format!("{}\n  ]\n}}", &FILES.skills[..cut]);
    refuses(Files { skills, ..FILES }, "an ultimate and a move");
}

#[test]
fn bad_items_and_shops_are_refused_at_start() {
    for (from, to, why) in [
        (r#"{"id": 1,"#, r#"{"id": 3,"#, "count up from 1"),
        (r#""weapon": 1"#, r#""weapon": 2"#, "kind, tier and grade"),
        (r#""weapon": 1"#, r#""weapon": null"#, "weapon slot"),
        (r#""atk": 4"#, r#""atk": 0"#, "need atk"),
        (r#""slot": "armor""#, r#""slot": "hat""#, "unknown variant"),
        (r#""grade": 2"#, r#""grade": 1"#, "accessories"),
        (
            r#""inventory_size": 30"#,
            r#""inventory_size": 300"#,
            "inventory_size",
        ),
        (r#""sell_price": 20"#, r#""sell_price": 0"#, "sell_price"),
        (r#""sell_price": 20"#, r#""sell_price": 30"#, "earn gold"),
    ] {
        let items = &broken(FILES.items, from, to);
        refuses(Files { items, ..FILES }, why);
    }
    for (from, to, why) in [
        (r#""item": 3"#, r#""item": 190"#, "no such item"),
        (r#""price": 8"#, r#""price": 0"#, "price"),
        ("0.25, 0.15]", "0.25, 1.5]", "chances between 0 and 1"),
        (
            "[1, 1, 1, 0.8, 0.7, 0.6, 0.45, 0.35, 0.25, 0.15]",
            "[]",
            "chances between 0 and 1",
        ),
        // 확률을 열 개 적었는데 아홉 번만 강화할 수 있다.
        (r#""max": 999"#, r#""max": 9"#, "no more than one for each"),
        (r#""max": 999"#, r#""max": 1000"#, "too big"),
        // 일식 갑옷의 체력 325는 +2,500이면 65,535를 넘는다. 그 전에 세 자리에서 막는다.
        (
            r#""bonus_per_plus": 0.08"#,
            r#""bonus_per_plus": 0.81"#,
            "stronger than its numbers can hold",
        ),
        (
            "[30, 150, 500, 600, 1000, 1500, 5000, 10000]",
            "[30, 150, 500, 600, 1000, 1500, 5000, 5000000]",
            "more gold than anyone can hold",
        ),
        (
            r#""bonus_per_plus": 0.08"#,
            r#""bonus_per_plus": 0.085"#,
            "whole percent",
        ),
        (r#""cooldown_ms": 8000"#, r#""cooldown_ms": 0"#, "cooldown"),
        (
            r#""type": "mp_potion""#,
            r#""type": "beer""#,
            "unknown variant",
        ),
    ] {
        let shop = &broken(FILES.shop, from, to);
        refuses(Files { shop, ..FILES }, why);
    }
}

#[test]
fn bad_monsters_are_refused_at_start() {
    for (from, to, why) in [
        (r#""zone": 1"#, r#""zone": 0"#, "zone"),
        (r#""aggro_range": 0"#, r#""aggro_range": 40"#, "leash"),
        (r#""group": 1"#, r#""group": 0"#, "group"),
        (r#""reward": 84"#, r#""reward": 0"#, "reward"),
        (
            r#""min_damage_ratio": 0.25}"#,
            r#""min_damage_ratio": 2}"#,
            "min_damage_ratio",
        ),
        (r#""count": 105"#, r#""count": 99999"#, "more than"),
        (r#""monsters": ["#, r#""monsters": [{},"#, "missing field"),
        (r#"{"id": 2,"#, r#"{"id": 1,"#, "twice"),
        (r#"{"id": 9,"#, r#"{"id": 10,"#, "twice"),
        (
            r#""min_damage_ratio": 0.25"#,
            r#""min_damage_ratio": 1.5"#,
            "min_damage_ratio",
        ),
        (r#""x": 228, "y": 236"#, r#""x": 128, "y": 128"#, "altar"),
        (
            r#""reset_ticks": 900"#,
            r#""reset_ticks": 299"#,
            "start over",
        ),
        (
            r#""slam_warning_ticks": 15"#,
            r#""slam_warning_ticks": 80"#,
            "slam",
        ),
        (
            r#""reward_min_windows": 6"#,
            r#""reward_min_windows": 200"#,
            "time to earn",
        ),
        ("[0.55, 0.35, 0.1]", "[0.55, 0.35, 0.2]", "add up to 1"),
        ("[0.05, 0.01, 0.001]", "[0.9, 0.2, 0.001]", "at most 1"),
        (r#""together": 2.0"#, r#""together": 0.6"#, "together"),
    ] {
        let monsters = &broken(FILES.monsters, from, to);
        refuses(Files { monsters, ..FILES }, why);
    }
}

#[test]
fn a_bad_rebirth_table_is_refused_at_start() {
    for (from, to, why) in [
        (r#""max_slots": 7"#, r#""max_slots": 8"#, "max_slots"),
        (
            r#""cooldown_step_ms": 1000"#,
            r#""cooldown_step_ms": 0"#,
            "must be positive",
        ),
        (
            r#""atk_percent": 10"#,
            r#""atk_percent": 0"#,
            "must be positive",
        ),
        (r#""mp_percent": 2"#, r#""mp_percent": 0"#, "whole steps"),
        // 3%씩으로는 100%에 딱 닿지 않는다.
        (r#""mp_percent": 2"#, r#""mp_percent": 3"#, "whole steps"),
        (
            r#""cooldown_step_ms": 1000"#,
            r#""cooldown_step_ms": 950"#,
            "whole ticks",
        ),
        ("[300, 200, 150, 100, 75]", "[]", "usual step"),
        ("[300, 200, 150, 100, 75]", "[200, 150]", "usual step"),
        ("[300, 200, 150, 100, 75]", "[300, 200, 200]", "shorter"),
        (
            "[300, 200, 150, 100, 75]",
            "[300, 200, 49]",
            "than half a tick",
        ),
        (r#""step_ms""#, r#""steps""#, "missing field"),
    ] {
        let rebirth = &broken(FILES.rebirth, from, to);
        refuses(Files { rebirth, ..FILES }, why);
    }
}

#[test]
fn every_part_is_checked_against_its_own_list() {
    let lists = |hairs: usize, colors: usize| {
        let list = |count: usize| vec!["{}"; count].join(",");
        let text = format!(
            r#"{{"races":[{}],"sexes":[{}],"hairs":[{}],"hair_colors":[{}],"outfits":[{}],"outfit_colors":[{}]}}"#,
            list(3),
            list(2),
            list(hairs),
            list(1),
            list(2),
            list(colors)
        );
        Looks::parse(&text)
    };
    let looks = lists(5, 16).ok().unwrap();
    assert!(looks.allows(look::HAIR.put(4) | look::OUTFIT_COLOR.put(15)));
    assert!(!looks.allows(look::HAIR.put(5)));
    assert!(!looks.allows(look::HAIR_COLOR.put(1)));
    // 비트에 다 담기지 않거나 고를 것이 없는 목록으로는 켜지지 않는다.
    assert!(lists(33, 16).is_err());
    assert!(lists(5, 17).is_err());
    assert!(lists(0, 16).is_err());
}
