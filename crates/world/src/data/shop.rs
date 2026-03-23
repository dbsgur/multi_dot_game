use serde::Deserialize;

use super::item::{Item, TIERS};
use super::{Check, ensure, read};

pub(crate) struct Shop {
    pub potion: Potion,
    pub enhance: Enhance,
    /// 번호 순서. 번호는 1부터다.
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
pub(crate) struct Potion {
    /// 종류마다 가질 수 있는 수.
    pub max: u8,
    /// 최대치에서 채우는 비율.
    pub heal_ratio: f64,
    pub cooldown_ms: u32,
}

pub(crate) struct Enhance {
    pub max: u8,
    /// 강화 하나마다 기본값에서 오르는 %.
    pub percent: u32,
    /// 무기의 공격력과 갑옷의 방어력이 강화 하나마다 적어도 오르는 값.
    pub main_min: u32,
    /// 단계(1~8)마다. 비용은 여기에 `지금 강화 + 1`을 곱한다.
    pub cost_base: [u32; TIERS as usize],
    /// 지금 강화 수치마다 성공할 확률.
    pub chance: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Entry {
    pub goods: Goods,
    pub price: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Goods {
    HpPotion,
    MpPotion,
    /// 장비 번호.
    Item(u8),
}

#[derive(Deserialize)]
struct File {
    potion: Potion,
    enhance: EnhanceRow,
    entries: Vec<EntryRow>,
}

#[derive(Deserialize)]
struct EnhanceRow {
    max: u8,
    bonus_per_plus: f64,
    main_min_per_plus: u32,
    cost_base: [u32; TIERS as usize],
    chance: Vec<f64>,
}

#[derive(Deserialize)]
struct EntryRow {
    id: u8,
    price: u32,
    #[serde(flatten)]
    goods: GoodsRow,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum GoodsRow {
    HpPotion,
    MpPotion,
    Item { item: u8 },
}

impl Shop {
    pub(super) fn parse(text: &str, items: &[Item]) -> Result<Self, String> {
        let file: File = read("shop", text)?;
        let potion = file.potion;
        ensure(
            potion.max > 0 && potion.heal_ratio > 0.0 && potion.heal_ratio <= 1.0,
            "potion: max and heal_ratio must be positive",
        )?;
        let check = Check {
            what: "potion",
            id: 0,
        };
        check.remembered(potion.cooldown_ms)?;
        let entries = file
            .entries
            .into_iter()
            .zip(1..)
            .map(|(row, id)| row.check(id, items))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            potion,
            enhance: file.enhance.check()?,
            entries,
        })
    }

    pub fn entry(&self, id: u8) -> Option<Entry> {
        self.entries.get(usize::from(id).checked_sub(1)?).copied()
    }
}

impl EnhanceRow {
    fn check(self) -> Result<Enhance, String> {
        let percent = self.bonus_per_plus * 100.0;
        ensure(
            (0.0..=100.0).contains(&percent) && (percent - percent.round()).abs() < 1e-6,
            "enhance: bonus_per_plus must be a whole percent",
        )?;
        ensure(
            self.main_min_per_plus <= 100 && self.max <= 20,
            "enhance: max and main_min_per_plus are too big",
        )?;
        ensure(
            self.chance.len() == usize::from(self.max)
                && self.chance.iter().all(|&c| c > 0.0 && c <= 1.0),
            "enhance: needs one chance between 0 and 1 for each step",
        )?;
        ensure(
            self.cost_base.iter().all(|&cost| cost > 0),
            "enhance: cost_base must be positive",
        )?;
        Ok(Enhance {
            max: self.max,
            percent: percent.round() as u32,
            main_min: self.main_min_per_plus,
            cost_base: self.cost_base,
            chance: self.chance,
        })
    }
}

impl EntryRow {
    fn check(self, id: u8, items: &[Item]) -> Result<Entry, String> {
        let check = Check {
            what: "shop entry",
            id: self.id,
        };
        check.ensure(self.id == id, "ids must count up from 1")?;
        check.ensure(self.price > 0, "price must be positive")?;
        let goods = match self.goods {
            GoodsRow::HpPotion => Goods::HpPotion,
            GoodsRow::MpPotion => Goods::MpPotion,
            GoodsRow::Item { item } => {
                let found = items.iter().find(|row| row.id == item);
                check.ensure(found.is_some(), "no such item")?;
                check.ensure(
                    found.is_some_and(|row| row.sell_price < self.price),
                    "selling it back must not earn gold",
                )?;
                Goods::Item(item)
            }
        };
        Ok(Entry {
            goods,
            price: self.price,
        })
    }
}
