//! 봇이 싸울 상대를 고르고 서버의 숫자를 검산하는 데 쓰는 게임 규칙.
//!
//! 서버의 계산이 맞는지 확인하려는 것이므로 `world`의 코드를 쓰지 않고 데이터 파일을 직접 읽는다.

mod gear;
mod monster;
mod rebirth;
mod shape;
mod skill;

use std::sync::LazyLock;

use anyhow::{Context, Result};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::map::{Pos, index, offset, tiles};

pub use gear::{Ability, Goods, Item, Part, Shop, Weapon, Weapons};
use monster::Share;
pub use monster::{Boss, MonsterKind, Prize, damage};
use rebirth::Rebirth;
pub use rebirth::{Boons, Life, NOT_YET, Wish};
pub use shape::{is_on_screen, is_surely_on_screen};
pub use skill::{Aim, EffectKind, MAX_PERCENT, Put, RAIN_TICKS, Shape, Skill, is_capped, wounds};

pub const MAX_LEVEL: u8 = 30;
pub const TICK_MS: u32 = 100;
/// 싸운 뒤 이만큼(틱)은 체력이 저절로 차지 않고 장비도 바꾸지 못한다.
pub const CALM_TICKS: u32 = 50;
/// 무기의 종류 수. 번호는 1부터다.
pub const WEAPON_KINDS: u8 = 9;

/// `Cooldown.skill`에서 스킬이 아닌 것을 뜻하는 번호.
pub const SWAP: u8 = 0;
pub const HP_POTION: u8 = 254;
pub const MP_POTION: u8 = 255;

pub struct Rules {
    pub weapons: Weapons,
    pub shop: Shop,
    pub boss: Boss,
    rebirth: Rebirth,
    /// 가방 칸 수.
    pub bag_size: usize,
    /// 가방이 가득 차 저절로 팔릴 때 받는 판매가의 비율.
    pub auto_sell_ratio: f64,
    items: Vec<Item>,
    skills: Vec<Skill>,
    /// 보스를 뺀 몬스터. 약한 것부터.
    monsters: Vec<MonsterKind>,
    share: Share,
}

impl Rules {
    pub fn load() -> Result<Self> {
        #[derive(Deserialize)]
        struct Items {
            inventory_size: usize,
            auto_sell_ratio: f64,
            items: Vec<Item>,
        }
        #[derive(Deserialize)]
        struct Skills {
            skills: Vec<Skill>,
        }
        #[derive(Deserialize)]
        struct Monsters {
            boss: Boss,
            share: Share,
            monsters: Vec<MonsterKind>,
        }
        let bag: Items = read(include_str!("../../../shared/data/items.json"), "items")?;
        let Skills { skills } = read(include_str!("../../../shared/data/skills.json"), "skills")?;
        let Monsters {
            boss,
            share,
            mut monsters,
        } = read(
            include_str!("../../../shared/data/monsters.json"),
            "monsters",
        )?;
        monsters.sort_by_key(|m| m.level);
        Ok(Self {
            weapons: read(include_str!("../../../shared/data/weapons.json"), "weapons")?,
            shop: read(include_str!("../../../shared/data/shop.json"), "shop")?,
            boss,
            rebirth: read(include_str!("../../../shared/data/rebirth.json"), "rebirth")?,
            bag_size: bag.inventory_size,
            auto_sell_ratio: bag.auto_sell_ratio,
            items: bag.items,
            skills,
            monsters,
            share,
        })
    }
}

fn read<T: DeserializeOwned>(json: &str, name: &'static str) -> Result<T> {
    serde_json::from_str(json).context(name)
}

/// 내림. 0.1을 열 번 더한 값처럼 딱 떨어져야 할 것이 소수 오차로 1 작아지지 않게 한다.
pub fn floor(value: f64) -> u32 {
    (value + 1e-6) as u32
}

/// 올림. 소수 오차로 1 커지지 않게 한다.
pub fn ceil(value: f64) -> u32 {
    (value - 1e-6).ceil() as u32
}

pub fn ticks(ms: u32) -> u32 {
    ms.div_ceil(TICK_MS)
}

/// 다음 레벨까지 필요한 경험치.
pub fn exp_need(level: u8) -> u32 {
    20 * u32::from(level).pow(2)
}

/// 1레벨부터 쌓은 경험치.
pub fn total_exp(level: u8, exp: u32) -> u32 {
    (1..level).map(exp_need).sum::<u32>() + exp
}

/// `zones.json`의 한 줄. 앞에 있는 것이 이긴다.
#[derive(Debug, Deserialize)]
pub struct Zone {
    pub id: u8,
    pub key: String,
    /// 몬스터가 들어오지 못하고 싸울 수 없다.
    pub safe: bool,
    /// `[왼쪽, 위, 오른쪽, 아래]`. 양 끝을 포함한다.
    rects: Vec<[i32; 4]>,
}

struct Zones {
    list: Vec<Zone>,
    /// 칸마다 `list`에서 몇 번째인지. 보이는 것이 움직일 때마다 묻는 값이라 한 번만 칠해 둔다.
    tiles: Vec<u8>,
}

static ZONES: LazyLock<Zones> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct File {
        zones: Vec<Zone>,
    }
    let text = include_str!("../../../shared/data/zones.json");
    let File { zones: list } = read(text, "zones").expect("zones.json is valid");
    let first = |at| list.iter().position(|zone| zone.covers(at));
    let tiles = tiles().map(|at| first(at).expect("every tile is in a zone") as u8);
    Zones {
        tiles: tiles.collect(),
        list,
    }
});

impl Zone {
    fn covers(&self, (x, y): Pos) -> bool {
        let (x, y) = (i32::from(x), i32::from(y));
        let mut rects = self.rects.iter();
        rects.any(|&[left, top, right, bottom]| {
            (left..=right).contains(&x) && (top..=bottom).contains(&y)
        })
    }
}

pub fn zones() -> &'static [Zone] {
    &ZONES.list
}

/// 맵 밖이면 `None`.
pub fn zone_at(at: Pos) -> Option<&'static Zone> {
    index(at).map(|index| &ZONES.list[usize::from(ZONES.tiles[index])])
}

/// 안전지대 안인지.
pub fn in_town(at: Pos) -> bool {
    zone_at(at).is_some_and(|zone| zone.safe)
}

/// 가로와 세로로 떨어진 칸 수. 255를 넘으면 255다.
pub fn apart(a: Pos, b: Pos) -> (u8, u8) {
    let (dx, dy) = offset(a, b);
    let cap = |off: i32| off.unsigned_abs().min(u8::MAX.into()) as u8;
    (cap(dx), cap(dy))
}

/// 가로·세로 차이 중 큰 값.
pub fn distance(a: Pos, b: Pos) -> u8 {
    let (dx, dy) = apart(a, b);
    dx.max(dy)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub static RULES: LazyLock<Rules> = LazyLock::new(|| Rules::load().unwrap());

    #[test]
    fn exp_adds_up_over_levels() {
        assert_eq!(exp_need(3), 180);
        assert_eq!(total_exp(1, 5), 5);
        assert_eq!(total_exp(3, 7), 20 + 80 + 7);
    }

    #[test]
    fn zones_follow_the_table() {
        assert_eq!(
            [(104, 151), (103, 128), (72, 128), (128, 220)].map(|at| zone_at(at).unwrap().id),
            [0, 1, 2, 3]
        );
    }

    #[test]
    fn rounding_ignores_float_noise() {
        assert_eq!((floor(0.7 * 10.0), ceil(0.7 * 10.0)), (7, 7));
        assert_eq!((floor(6.9), ceil(7.1)), (6, 8));
    }
}
