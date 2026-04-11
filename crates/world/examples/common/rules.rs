//! `shared/data`에서 봇이 아는 것. 실제 플레이어도 화면에서 볼 수 있는 숫자들이다.

use protocol::status;
use serde::Deserialize;
use serde::de::DeserializeOwned;

#[derive(Deserialize)]
pub struct Kind {
    pub id: u8,
    pub name: String,
    pub level: u8,
    #[serde(default)]
    pub zone: u8,
    #[serde(default)]
    pub hp: u32,
    pub atk: u16,
    pub def: u16,
    #[serde(default)]
    pub aggro_range: u8,
    pub move_ticks: u32,
    pub attack_ticks: u32,
    #[serde(default)]
    pub group: u32,
}

/// 보스가 나오는 자리.
#[derive(Deserialize)]
pub struct Altar {
    pub x: i16,
    pub y: i16,
}

#[derive(Deserialize)]
pub struct Weapon {
    pub id: u8,
    pub name: String,
    pub role: String,
    pub range: u8,
    pub attack_ticks: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Enemy,
    #[serde(rename = "self")]
    Me,
    Ally,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Single,
    Arc,
    Line,
    Circle,
    Dash,
    Screen,
    Step,
    Backstep,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    AtkUp,
    DefUp,
    AtkDown,
    DefDown,
    Haste,
    Slow,
    Root,
    Stun,
    Freeze,
    Burn,
    Bleed,
    Poison,
    Taunt,
    Reduce,
    Shield,
    Reflect,
    Regen,
    Lifesteal,
    Heal,
    Mana,
}

impl EffectKind {
    /// `Status`로 알리는 번호. 바로 끝나는 효과는 없다.
    pub fn status(self) -> Option<u8> {
        Some(match self {
            Self::AtkUp => status::ATK_UP,
            Self::DefUp => status::DEF_UP,
            Self::AtkDown => status::ATK_DOWN,
            Self::DefDown => status::DEF_DOWN,
            Self::Haste => status::HASTE,
            Self::Slow => status::SLOW,
            Self::Root => status::ROOT,
            Self::Stun => status::STUN,
            Self::Freeze => status::FREEZE,
            Self::Burn => status::BURN,
            Self::Bleed => status::BLEED,
            Self::Poison => status::POISON,
            Self::Taunt => status::TAUNT,
            Self::Reduce => status::REDUCE,
            Self::Shield => status::SHIELD,
            Self::Reflect => status::REFLECT,
            Self::Regen => status::REGEN,
            Self::Lifesteal | Self::Heal | Self::Mana => return None,
        })
    }
}

#[derive(Deserialize)]
pub struct Effect {
    pub kind: EffectKind,
    pub value: f64,
    pub ms: u32,
}

#[derive(Deserialize)]
pub struct Skill {
    pub id: u8,
    pub weapon: u8,
    pub order: u8,
    pub unlock: String,
    pub mp: u16,
    pub cooldown_ms: u32,
    pub target: Target,
    pub range: u8,
    pub shape: Shape,
    pub size: u8,
    pub hits: u8,
    pub power: f64,
    pub effects: Vec<Effect>,
}

impl Skill {
    pub fn is_open(&self, level: u8, focus: u8) -> bool {
        match self.unlock.as_str() {
            "base" => true,
            "level1" => level >= 10,
            "level2" => level >= 20,
            "level3" => level >= 30,
            "focus1" => focus >= 1,
            "focus2" => focus >= 2,
            "focus3" => focus >= 3,
            "focus6" => focus >= 6,
            other => panic!("unknown unlock {other}"),
        }
    }
}

#[derive(Deserialize)]
pub struct Item {
    pub id: u8,
    pub tier: u8,
    pub grade: u8,
    pub slot: String,
    pub weapon: Option<u8>,
    pub level: u8,
    pub atk: u16,
    pub def: u16,
}

#[derive(Deserialize)]
pub struct Entry {
    pub id: u8,
    #[serde(rename = "type")]
    pub kind: String,
    pub item: Option<u8>,
    pub price: u32,
}

#[derive(Deserialize)]
pub struct Enhance {
    pub max: u16,
    pub cost_base: Vec<u32>,
}

#[derive(Deserialize)]
struct Focus {
    power_per_band: f64,
}

pub struct Rules {
    pub weapons: Vec<Weapon>,
    /// 전념 하나마다 세지는 비율.
    pub power_per_focus: f64,
    /// 오브와 염주가 공격력 1마다 세지는 비율.
    pub support_per_atk: f64,
    pub skills: Vec<Skill>,
    /// 약한 것부터. 보스는 없다.
    pub monsters: Vec<Kind>,
    pub boss: Kind,
    pub altar: Altar,
    pub items: Vec<Item>,
    pub shop: Vec<Entry>,
    pub enhance: Enhance,
}

impl Rules {
    pub fn load() -> Self {
        #[derive(Deserialize)]
        struct Weapons {
            support_per_atk: f64,
            focus: Focus,
            weapons: Vec<Weapon>,
        }
        #[derive(Deserialize)]
        struct Skills {
            skills: Vec<Skill>,
        }
        #[derive(Deserialize)]
        struct Monsters {
            boss: serde_json::Value,
            monsters: Vec<Kind>,
        }
        #[derive(Deserialize)]
        struct Items {
            items: Vec<Item>,
        }
        #[derive(Deserialize)]
        struct Shop {
            enhance: Enhance,
            entries: Vec<Entry>,
        }
        let weapons: Weapons = read(include_str!("../../../../shared/data/weapons.json"));
        let skills: Skills = read(include_str!("../../../../shared/data/skills.json"));
        let mut monsters: Monsters = read(include_str!("../../../../shared/data/monsters.json"));
        let items: Items = read(include_str!("../../../../shared/data/items.json"));
        let shop: Shop = read(include_str!("../../../../shared/data/shop.json"));
        monsters.monsters.sort_by_key(|kind| kind.level);
        Self {
            weapons: weapons.weapons,
            power_per_focus: weapons.focus.power_per_band,
            support_per_atk: weapons.support_per_atk,
            skills: skills.skills,
            monsters: monsters.monsters,
            boss: serde_json::from_value(monsters.boss.clone()).unwrap(),
            altar: serde_json::from_value(monsters.boss).unwrap(),
            items: items.items,
            shop: shop.entries,
            enhance: shop.enhance,
        }
    }

    pub fn weapon(&self, id: u8) -> &Weapon {
        &self.weapons[usize::from(id) - 1]
    }

    pub fn kind(&self, id: u8) -> &Kind {
        let mut all = self.monsters.iter().chain([&self.boss]);
        all.find(|kind| kind.id == id)
            .expect("server sends known kinds")
    }

    /// 처음 온 사람이 크는 가운데 땅의 몬스터들. 약한 것이 앞에 온다.
    pub fn starters(&self) -> impl DoubleEndedIterator<Item = &Kind> {
        self.monsters.iter().filter(|kind| kind.zone <= 3)
    }

    pub fn item(&self, id: u8) -> &Item {
        let found = self.items.iter().find(|item| item.id == id);
        found.expect("server sends known items")
    }

    /// `weapon`으로 싸울 때 쓸 수 있는 스킬들. 자리만 옮기는 이동 스킬은 뺀다.
    pub fn open_skills(&self, weapon: u8, level: u8, focus: u8) -> impl Iterator<Item = &Skill> {
        let own = self.skills.iter().filter(move |s| s.weapon == weapon);
        let fighting = own.filter(|skill| !matches!(skill.shape, Shape::Step | Shape::Backstep));
        fighting.filter(move |skill| skill.is_open(level, focus))
    }
}

fn read<T: DeserializeOwned>(text: &str) -> T {
    serde_json::from_str(text).expect("valid data")
}
