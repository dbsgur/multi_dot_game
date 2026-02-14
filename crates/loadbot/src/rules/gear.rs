//! 무기 종류, 장비, 상점, 그리고 그것으로 정해지는 능력치.

use protocol::{ItemStack, slot};
use serde::Deserialize;

use super::{Rules, floor};

#[derive(Deserialize)]
pub struct Weapons {
    base: Base,
    pub swap_cooldown_ms: u32,
    /// 스킬을 쓴 뒤 다른 스킬과 기본 공격이 모두 쉬는 시간.
    pub skill_rest_ms: u32,
    /// 오브와 염주의 효과가 무기 공격력 1마다 세지는 비율.
    pub support_per_atk: f64,
    pub focus: FocusRules,
    #[serde(rename = "weapons")]
    kinds: Vec<Weapon>,
}

/// 능력치마다 `[기본, 레벨당]`.
#[derive(Deserialize)]
struct Base {
    hp: [f64; 2],
    mp: [f64; 2],
    atk: [f64; 2],
    def: [f64; 2],
}

#[derive(Deserialize)]
pub struct FocusRules {
    pub first_level: u8,
    pub grace_ms: u32,
    pub levels_per_band: u8,
    /// 무기 하나에 쌓을 수 있는 최대 수.
    pub bands: u8,
    pub power_per_band: f64,
}

/// 능력치는 [`Base`]에 곱하는 배율이다.
#[derive(Deserialize)]
pub struct Weapon {
    pub id: u8,
    pub range: u8,
    pub attack_ticks: u32,
    hp: f64,
    mp: f64,
    atk: f64,
    def: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Weapon,
    Armor,
    Accessory,
}

#[derive(Deserialize)]
pub struct Item {
    pub id: u8,
    pub tier: u8,
    #[serde(rename = "slot")]
    pub part: Part,
    /// 무기면 그 종류.
    pub weapon: Option<u8>,
    /// 이 레벨부터 낄 수 있다.
    pub level: u8,
    atk: u16,
    def: u16,
    hp: u16,
    mp: u16,
    pub sell_price: u32,
}

#[derive(Deserialize)]
pub struct Shop {
    pub potion: PotionRules,
    pub enhance: EnhanceRules,
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
pub struct PotionRules {
    pub max: u8,
    pub heal_ratio: f64,
    pub cooldown_ms: u32,
}

#[derive(Deserialize)]
pub struct EnhanceRules {
    pub max: u8,
    bonus_per_plus: f64,
    main_min_per_plus: u32,
    /// 장비 단계마다.
    cost_base: [u32; 3],
    /// 지금 강화 수치마다 성공할 확률.
    pub chance: Vec<f64>,
}

#[derive(Deserialize)]
pub struct Entry {
    pub id: u8,
    #[serde(flatten)]
    pub goods: Goods,
    pub price: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Goods {
    HpPotion,
    MpPotion,
    Item { item: u8 },
}

/// 버프와 디버프를 뺀 능력치.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ability {
    pub max_hp: u16,
    pub max_mp: u16,
    pub atk: u16,
    pub def: u16,
}

impl Rules {
    pub fn weapon(&self, kind: u8) -> Option<&Weapon> {
        self.weapons.kinds.iter().find(|w| w.id == kind)
    }

    pub fn item(&self, id: u8) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    /// 이 장비가 무기면 그 종류.
    pub fn weapon_of(&self, item: u8) -> Option<&Weapon> {
        self.weapon(self.item(item)?.weapon?)
    }

    /// `내림((기본 + 레벨당 × 레벨) × 무기 배율) + 낀 장비`. 손에 든 무기가 없으면 `None`.
    pub fn ability(&self, level: u8, items: &[ItemStack]) -> Option<Ability> {
        let hand = items.iter().find(|stack| stack.slot == slot::MAIN)?;
        let weapon = self.weapon_of(hand.item)?;
        let base = &self.weapons.base;
        let at = |[start, per]: [f64; 2], scale: f64| {
            floor((start + per * f64::from(level)) * scale) as u16
        };
        let bare = Ability {
            max_hp: at(base.hp, weapon.hp),
            max_mp: at(base.mp, weapon.mp),
            atk: at(base.atk, weapon.atk),
            def: at(base.def, weapon.def),
        };
        let mut worn = items
            .iter()
            .filter(|stack| !matches!(stack.slot, slot::BAG | slot::SPARE));
        worn.try_fold(bare, |sum, stack| {
            let more = self.gear(stack.item, stack.plus)?;
            Some(Ability {
                max_hp: sum.max_hp + more.max_hp,
                max_mp: sum.max_mp + more.max_mp,
                atk: sum.atk + more.atk,
                def: sum.def + more.def,
            })
        })
    }

    /// 장비 하나가 더해 주는 능력치.
    pub fn gear(&self, item: u8, plus: u8) -> Option<Ability> {
        let item = self.item(item)?;
        let rules = &self.shop.enhance;
        let percent = (rules.bonus_per_plus * 100.0).round() as u32;
        let raise = |base: u16, least: u32| {
            let each = (u32::from(base) * percent).max(least * 100);
            base + (each * u32::from(plus)).div_ceil(100) as u16
        };
        // 무기의 공격력과 갑옷의 방어력은 강화할 때마다 적어도 이만큼 오른다.
        let least = |part| match item.part == part {
            true => rules.main_min_per_plus,
            false => 0,
        };
        Some(Ability {
            max_hp: raise(item.hp, 0),
            max_mp: raise(item.mp, 0),
            atk: raise(item.atk, least(Part::Weapon)),
            def: raise(item.def, least(Part::Armor)),
        })
    }

    /// `kind`인 무기를 끝까지 강화했을 때 가장 높은 공격력.
    pub fn best_atk(&self, kind: u8) -> u16 {
        let same = self.items.iter().filter(|item| item.weapon == Some(kind));
        let atks = same.filter_map(|item| Some(self.gear(item.id, self.shop.enhance.max)?.atk));
        atks.max().unwrap_or(0)
    }

    /// `plus`에서 하나 더 강화하는 값.
    pub fn enhance_cost(&self, item: u8, plus: u8) -> Option<u32> {
        let tier = usize::from(self.item(item)?.tier);
        Some(self.shop.enhance.cost_base.get(tier - 1)? * (u32::from(plus) + 1))
    }

    /// 가방이 가득 차 저절로 팔릴 때 받는 골드.
    pub fn auto_price(&self, item: &Item) -> u32 {
        floor(f64::from(item.sell_price) * self.auto_sell_ratio)
    }
}

impl Item {
    pub fn fits(&self, to: u8) -> bool {
        match self.part {
            Part::Weapon => matches!(to, slot::MAIN | slot::SPARE),
            Part::Armor => to == slot::ARMOR,
            Part::Accessory => to == slot::ACCESSORY,
        }
    }
}

impl Shop {
    pub fn entry(&self, id: u8) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::RULES;
    use super::*;

    fn worn(items: &[(u8, u8, u8)]) -> Vec<ItemStack> {
        let items = items.iter().zip(1..);
        let stack = |(&(item, plus, slot), uid)| ItemStack {
            uid,
            item,
            plus,
            slot,
        };
        items.map(stack).collect()
    }

    fn numbers(level: u8, items: &[(u8, u8, u8)]) -> [u16; 4] {
        let a = RULES.ability(level, &worn(items)).unwrap();
        [a.max_hp, a.max_mp, a.atk, a.def]
    }

    #[test]
    fn abilities_are_level_times_weapon_plus_worn_gear() {
        // 나무 언월도, 1레벨: (59, 34, 10.1, 1.7) × (1.05, 1, 1, 1) + 공격력 4.
        assert_eq!(numbers(1, &[(1, 0, slot::MAIN)]), [61, 34, 14, 1]);
        // 서리 대방패에 솜털 갑옷과 비늘 장신구, 30레벨.
        let full = [
            (23, 0, slot::MAIN),
            (59, 0, slot::ARMOR),
            (65, 0, slot::ACCESSORY),
        ];
        assert_eq!(numbers(30, &full), [670, 150, 93, 71]);
        // 예비 무기와 가방 속의 것은 더하지 않는다.
        let spare = [
            (1, 0, slot::MAIN),
            (12, 10, slot::SPARE),
            (65, 0, slot::BAG),
        ];
        assert_eq!(numbers(1, &spare), [61, 34, 14, 1]);
        assert_eq!(RULES.ability(1, &[]), None);
    }

    #[test]
    fn enhancing_adds_a_rounded_up_share_and_at_least_one_to_the_main_stat() {
        let gear = |item, plus| {
            let a = RULES.gear(item, plus).unwrap();
            [a.max_hp, a.max_mp, a.atk, a.def]
        };
        // 나무 대방패(공격력 3, 방어력 2).
        assert_eq!(gear(19, 3), [0, 0, 6, 3]);
        // 서리 오브(공격력 23, 마력 50).
        assert_eq!(gear(47, 10), [0, 90, 42, 0]);
        assert_eq!(RULES.enhance_cost(1, 0), Some(30));
        assert_eq!(RULES.enhance_cost(3, 2), Some(450));
    }

    #[test]
    fn every_kind_of_weapon_can_be_bought() {
        for kind in 1..=super::super::WEAPON_KINDS {
            let sells = |entry: &&Entry| match entry.goods {
                Goods::Item { item } => RULES.item(item).unwrap().weapon == Some(kind),
                _ => false,
            };
            assert_eq!(RULES.shop.entries().iter().filter(sells).count(), 2);
        }
    }
}
