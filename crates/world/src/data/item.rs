use protocol::slot;
use serde::Deserialize;

use super::rebirth::MOST_SLOTS;
use super::{Check, ensure, read};
use crate::growth::MAX_LEVEL;
use crate::player::WEAPON_KINDS;

pub(super) const TIERS: u8 = 8;
/// 가운데 땅의 단계. 여기까지는 번호가 종류, 단계 순서다.
const HOME_TIERS: u8 = 3;
/// 바깥 땅의 장비는 단계마다 이만큼 이 번호부터 차례로 있다.
const OUTER_FROM: u8 = 67;
const OUTER_PER_TIER: u8 = 22;
/// 단계마다 일반과 고급이 하나씩.
const PER_TIER: u8 = 2;
const WEAPON_ITEMS: u8 = WEAPON_KINDS * TIERS * PER_TIER;
/// 추가 무기 칸의 마지막 번호.
const LAST_EXTRA: u8 = slot::EXTRA + MOST_SLOTS - 1;

pub(crate) struct Item {
    pub id: u8,
    pub kind: ItemKind,
    /// 1~8.
    pub tier: u8,
    /// 0 일반, 1 고급, 2 희귀.
    pub grade: u8,
    /// 이 레벨부터 낄 수 있다.
    pub level: u8,
    pub atk: u16,
    pub def: u16,
    pub hp: u16,
    pub mp: u16,
    pub sell_price: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ItemKind {
    /// 무기의 종류. 1~9.
    Weapon(u8),
    Armor,
    Accessory,
}

impl Item {
    /// `protocol::slot`의 칸에 낄 수 있는지. 추가 칸이 열려 있는지는
    /// [`crate::Boons::opens`]로 따로 본다.
    pub fn fits(&self, slot: u8) -> bool {
        match self.kind {
            ItemKind::Weapon(_) => holds_weapon(slot),
            ItemKind::Armor => slot == slot::ARMOR,
            ItemKind::Accessory => slot == slot::ACCESSORY,
        }
    }
}

/// 무기를 끼우는 칸인지: 손, 예비, 추가.
pub(crate) fn holds_weapon(slot: u8) -> bool {
    matches!(slot, slot::MAIN | slot::SPARE | slot::EXTRA..=LAST_EXTRA)
}

#[derive(Deserialize)]
struct File {
    grades: [String; 3],
    inventory_size: usize,
    inventory_warn_at: usize,
    auto_sell_ratio: f64,
    items: Vec<Row>,
}

pub(super) struct Items {
    pub inventory_size: usize,
    pub auto_sell_ratio: f64,
    pub items: Vec<Item>,
}

#[derive(Deserialize)]
struct Row {
    id: u8,
    tier: u8,
    grade: u8,
    slot: SlotName,
    weapon: Option<u8>,
    level: u8,
    atk: u16,
    def: u16,
    hp: u16,
    mp: u16,
    sell_price: u32,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum SlotName {
    Weapon,
    Armor,
    Accessory,
}

pub(super) fn parse(text: &str) -> Result<Items, String> {
    let file: File = read("items", text)?;
    ensure(
        file.grades.iter().all(|name| !name.is_empty()),
        "items: grades need names",
    )?;
    ensure(
        // `Inventory`의 개수는 u8이다.
        (1..=200).contains(&file.inventory_size) && file.inventory_warn_at <= file.inventory_size,
        "items: inventory_size and inventory_warn_at out of range",
    )?;
    ensure(
        (0.0..=1.0).contains(&file.auto_sell_ratio),
        "items: auto_sell_ratio must be between 0 and 1",
    )?;
    let rows = file.items.into_iter().zip(1..);
    let items: Vec<Item> = rows
        .map(|(row, id)| row.check(id))
        .collect::<Result<_, _>>()?;

    // 드롭은 종류, 단계, 등급을 뽑은 뒤 장비를 찾는다. 빈 곳이 있으면 그때 가서 못 찾는다.
    let weapons = items.iter().map(|item| item.kind);
    ensure(
        weapons
            .filter(|kind| matches!(kind, ItemKind::Weapon(_)))
            .count()
            == usize::from(WEAPON_ITEMS),
        "items: every weapon needs two items for each tier",
    )?;
    for tier in 1..=TIERS {
        for (kind, grade) in [
            (ItemKind::Armor, 0),
            (ItemKind::Armor, 1),
            (ItemKind::Accessory, 2),
        ] {
            let wanted = |item: &Item| (item.kind, item.tier, item.grade) == (kind, tier, grade);
            ensure(
                items.iter().any(wanted),
                &format!("items: no {kind:?} for tier {tier} and grade {grade}"),
            )?;
        }
    }
    Ok(Items {
        inventory_size: file.inventory_size,
        auto_sell_ratio: file.auto_sell_ratio,
        items,
    })
}

/// 무기 장비의 번호. 겉모습이 번호로 정해지므로 브라우저도 같은 식을 쓴다.
fn weapon_id(weapon: u8, tier: u8, grade: u8) -> u8 {
    match tier {
        1..=HOME_TIERS => (weapon - 1) * HOME_TIERS * PER_TIER + (tier - 1) * PER_TIER + grade + 1,
        _ => {
            OUTER_FROM + (tier - HOME_TIERS - 1) * OUTER_PER_TIER + (weapon - 1) * PER_TIER + grade
        }
    }
}

impl Row {
    fn check(self, id: u8) -> Result<Item, String> {
        let check = Check {
            what: "item",
            id: self.id,
        };
        check.ensure(self.id == id, "ids must count up from 1")?;
        let kind = match (self.slot, self.weapon) {
            (SlotName::Weapon, Some(weapon)) => ItemKind::Weapon(weapon),
            (SlotName::Armor, None) => ItemKind::Armor,
            (SlotName::Accessory, None) => ItemKind::Accessory,
            _ => return Err(format!("item {id}: weapon goes with the weapon slot only")),
        };
        check.ensure(
            (1..=TIERS).contains(&self.tier) && (1..=MAX_LEVEL).contains(&self.level),
            "tier or level out of range",
        )?;
        check.ensure(
            match kind {
                ItemKind::Accessory => self.grade == 2,
                _ => self.grade < PER_TIER,
            },
            "accessories are rare, everything else is not",
        )?;
        if let ItemKind::Weapon(weapon) = kind {
            check.ensure(
                (1..=WEAPON_KINDS).contains(&weapon)
                    && id == weapon_id(weapon, self.tier, self.grade),
                "weapon ids must follow kind, tier and grade",
            )?;
        }
        check.ensure(
            match kind {
                ItemKind::Weapon(_) => self.atk > 0,
                ItemKind::Armor => self.def > 0,
                ItemKind::Accessory => true,
            },
            "weapons need atk and armor needs def",
        )?;
        check.ensure(
            [self.atk, self.def, self.hp, self.mp]
                .iter()
                .all(|&stat| stat <= 2000),
            "stats are too big to add up safely",
        )?;
        check.ensure(self.sell_price > 0, "sell_price must be positive")?;
        Ok(Item {
            id,
            kind,
            tier: self.tier,
            grade: self.grade,
            level: self.level,
            atk: self.atk,
            def: self.def,
            hp: self.hp,
            mp: self.mp,
            sell_price: self.sell_price,
        })
    }
}
