//! `shared/data`의 표. 한 번만 읽고, 잘못된 값이 있으면 켤 때 이유와 함께 멈춘다.

pub(crate) mod item;
pub(crate) mod look;
pub(crate) mod monster;
pub(crate) mod rebirth;
pub(crate) mod shop;
pub(crate) mod skill;
pub(crate) mod weapon;

use std::sync::LazyLock;

use serde::de::DeserializeOwned;

use crate::TICK_MS;
use crate::entry::REMEMBER_TICKS;
use item::{Item, ItemKind};
use look::Looks;
use monster::{Boss, Kind, Share};
use rebirth::Rebirth;
use shop::Shop;
use skill::Skill;
use weapon::{Weapon, Weapons};

/// 검사를 통과한 값만 들어 있다.
pub(crate) struct GameData {
    pub weapons: Weapons,
    /// 번호 순서. 번호는 1부터다.
    skills: Vec<Skill>,
    items: Vec<Item>,
    /// 가방 칸 수. 낀 장비는 세지 않는다.
    pub bag_size: usize,
    /// 가방이 가득 차 저절로 팔 때 받는 값의 비율.
    pub auto_sell_ratio: f64,
    pub shop: Shop,
    /// 보통 몬스터가 표의 순서대로 있고, 맨 끝이 보스다.
    pub monsters: Vec<Kind>,
    pub boss: Boss,
    pub share: Share,
    /// 등급(일반, 고급, 희귀)마다 장비가 나올 확률.
    pub drop_chance: [f64; 3],
    pub rebirth: Rebirth,
    pub looks: Looks,
}

#[derive(Clone, Copy)]
struct Files<'a> {
    weapons: &'a str,
    skills: &'a str,
    items: &'a str,
    shop: &'a str,
    monsters: &'a str,
    rebirth: &'a str,
    looks: &'a str,
}

const FILES: Files<'static> = Files {
    weapons: include_str!("../../../shared/data/weapons.json"),
    skills: include_str!("../../../shared/data/skills.json"),
    items: include_str!("../../../shared/data/items.json"),
    shop: include_str!("../../../shared/data/shop.json"),
    monsters: include_str!("../../../shared/data/monsters.json"),
    rebirth: include_str!("../../../shared/data/rebirth.json"),
    looks: include_str!("../../../shared/data/looks.json"),
};

static DATA: LazyLock<GameData> =
    LazyLock::new(|| GameData::parse(FILES).unwrap_or_else(|why| panic!("shared/data: {why}")));

impl GameData {
    pub fn load() -> &'static Self {
        &DATA
    }

    fn parse(files: Files<'_>) -> Result<Self, String> {
        let weapons = Weapons::parse(files.weapons)?;
        let skills = skill::parse(files.skills, &weapons.focus)?;
        let bag = item::parse(files.items)?;
        let shop = Shop::parse(files.shop, &bag.items)?;
        let monsters = monster::parse(files.monsters)?;
        let rebirth = Rebirth::parse(files.rebirth)?;
        let looks = Looks::parse(files.looks)?;
        Ok(Self {
            weapons,
            skills,
            items: bag.items,
            bag_size: bag.inventory_size,
            auto_sell_ratio: bag.auto_sell_ratio,
            shop,
            monsters: monsters.monsters,
            boss: monsters.boss,
            share: monsters.share,
            drop_chance: monsters.grade_drop_chance,
            rebirth,
            looks,
        })
    }

    pub fn skill(&self, id: u8) -> Option<&Skill> {
        self.skills.get(usize::from(id).checked_sub(1)?)
    }

    /// `weapon`(1~9)의 스킬들.
    pub fn skills_of(&self, weapon: u8) -> impl Iterator<Item = &Skill> {
        self.skills.iter().filter(move |s| s.weapon == weapon)
    }

    pub fn item(&self, id: u8) -> Option<&Item> {
        self.items.get(usize::from(id).checked_sub(1)?)
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// 무기 장비의 종류. 무기가 아니면 `None`.
    pub fn weapon_of(&self, item: u8) -> Option<&Weapon> {
        match self.item(item)?.kind {
            ItemKind::Weapon(kind) => Some(self.weapons.kind(kind)),
            _ => None,
        }
    }

    /// 처음 시작할 때 드는, 그 종류의 가장 약한 무기.
    pub fn starter(&self, weapon: u8) -> &Item {
        let own = |item: &&Item| item.kind == ItemKind::Weapon(weapon);
        let all = self.items.iter().filter(own);
        all.min_by_key(|item| (item.tier, item.grade))
            .expect("every weapon kind has items")
    }
}

/// 내림. `2.2 × 15`처럼 딱 떨어져야 할 값이 소수 오차 때문에 1 작아지지 않게 한다.
pub(crate) fn floor(value: f64) -> u32 {
    (value + 1e-6) as u32
}

/// 올림. `10 × 0.7`처럼 딱 떨어져야 할 값이 소수 오차 때문에 1 커지지 않게 한다.
pub(crate) fn ceil(value: f64) -> u32 {
    (value - 1e-6).ceil() as u32
}

pub(crate) fn ticks(ms: u32) -> u32 {
    ms.div_ceil(TICK_MS as u32)
}

fn read<T: DeserializeOwned>(name: &str, text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|e| format!("{name}: {e}"))
}

/// 표의 한 줄을 검사하면서 모은 첫 번째 이유.
struct Check<'a> {
    what: &'a str,
    id: u8,
}

impl Check<'_> {
    fn ensure(&self, ok: bool, why: &str) -> Result<(), String> {
        match ok {
            true => Ok(()),
            false => Err(format!("{} {}: {why}", self.what, self.id)),
        }
    }

    /// 다시 접속해도 이어지려면 나간 사람을 기억하는 동안 끝나야 한다.
    fn remembered(&self, cooldown_ms: u32) -> Result<(), String> {
        self.ensure(
            cooldown_ms > 0 && ticks(cooldown_ms) <= REMEMBER_TICKS,
            "cooldown is zero or longer than the world remembers people who left",
        )
    }
}

fn ensure(ok: bool, why: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(why.to_owned()) }
}

#[cfg(test)]
mod tests;
