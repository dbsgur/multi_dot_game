//! 무기 종류, 장비, 상점, 그리고 그것으로 정해지는 능력치.

use protocol::{ItemStack, slot};
use serde::Deserialize;

use super::{Boons, Grown, MAX_LEVEL, Rules, floor};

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
    /// 한 삶에 쌓을 수 있는 수.
    pub bands: u8,
    /// 여러 삶을 합쳐 무기 하나에 쌓을 수 있는 수.
    pub max: u8,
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
    /// 0은 일반, 1은 고급, 2는 희귀.
    pub grade: u8,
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
    pub max: u16,
    bonus_per_plus: f64,
    main_min_per_plus: u32,
    /// 장비 단계마다.
    cost_base: Vec<u32>,
    /// 지금 강화 수치마다 성공할 확률. 적힌 것보다 높은 수치에는 마지막 값을 쓴다.
    chance: Vec<f64>,
}

impl EnhanceRules {
    /// 강화 수치가 `plus`인 장비를 한 번 더 강화할 때 성공할 확률. 더 강화할 수 없으면 `None`.
    pub fn chance(&self, plus: u16) -> Option<f64> {
        let known = self.chance.get(usize::from(plus)).or(self.chance.last());
        known.copied().filter(|_| plus < self.max)
    }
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
    pub max_hp: u32,
    pub max_mp: u16,
    pub atk: u32,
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

    /// `내림((기본 + 레벨당 × 레벨) × 무기 배율) + 낀 장비`. 최대 체력과 방어력, 최대 마력에는
    /// 환생한 횟수만큼을, 공격력에는 손에 든 무기의 은혜를 곱한다(내림).
    /// 손에 든 무기가 없으면 `None`.
    pub fn ability(&self, level: u8, items: &[ItemStack], boons: &Boons) -> Option<Ability> {
        let hand = items.iter().find(|stack| stack.slot == slot::MAIN)?;
        let weapon = self.weapon_of(hand.item)?;
        let base = &self.weapons.base;
        let at = |[start, per]: [f64; 2], scale: f64| {
            floor((start + per * f64::from(level)) * scale) as u16
        };
        let bare = Ability {
            max_hp: at(base.hp, weapon.hp).into(),
            max_mp: at(base.mp, weapon.mp),
            atk: at(base.atk, weapon.atk).into(),
            def: at(base.def, weapon.def),
        };
        let mut worn = items
            .iter()
            .filter(|stack| matches!(stack.slot, slot::MAIN | slot::ARMOR | slot::ACCESSORY));
        let sum = worn.try_fold(bare, |sum, stack| {
            let more = self.gear(stack.item, stack.plus)?;
            Some(Ability {
                max_hp: sum.max_hp + more.max_hp,
                max_mp: sum.max_mp + more.max_mp,
                atk: sum.atk + more.atk,
                def: sum.def + more.def,
            })
        })?;
        let times = |sum: u32, percent: u32| u64::from(sum) * u64::from(percent) / 100;
        let body = self.toughened(boons.total());
        let mp = times(sum.max_mp.into(), self.deepened(boons.total()));
        Some(Ability {
            max_hp: times(sum.max_hp, body) as u32,
            max_mp: mp.min(u16::MAX.into()) as u16,
            atk: times(sum.atk, self.empowered(boons.power(weapon.id))) as u32,
            def: times(sum.def.into(), body).min(u16::MAX.into()) as u16,
        })
    }

    /// 공격력 은혜를 `times`번 골랐을 때 공격력에 곱하는 비율(%).
    pub fn empowered(&self, times: u16) -> u32 {
        100 + self.rebirth.atk_percent * u32::from(times)
    }

    /// `rebirths`번 환생한 사람의 최대 체력과 방어력에 곱하는 비율(%).
    pub fn toughened(&self, rebirths: u16) -> u32 {
        100 + self.rebirth.body_percent * u32::from(rebirths)
    }

    /// `rebirths`번 환생한 사람의 최대 마력에 곱하는 비율(%). 끝이 있다.
    pub fn deepened(&self, rebirths: u16) -> u32 {
        let more = self.rebirth.mp_percent * u32::from(rebirths);
        100 + more.min(self.rebirth.mp_max_percent)
    }

    /// 장비 하나가 더해 주는 능력치.
    pub fn gear(&self, item: u8, plus: u16) -> Option<Ability> {
        let item = self.item(item)?;
        let rules = &self.shop.enhance;
        let percent = (rules.bonus_per_plus * 100.0).round() as u32;
        // 끝까지 강화해도 2바이트에 든다.
        let raise = |base: u16, least: u32| {
            let each = (u32::from(base) * percent).max(least * 100);
            let whole = u32::from(base) + (each * u32::from(plus)).div_ceil(100);
            whole.min(u16::MAX.into()) as u16
        };
        // 무기의 공격력과 갑옷의 방어력은 강화할 때마다 적어도 이만큼 오른다.
        let least = |part| match item.part == part {
            true => rules.main_min_per_plus,
            false => 0,
        };
        Some(Ability {
            max_hp: raise(item.hp, 0).into(),
            max_mp: raise(item.mp, 0),
            atk: raise(item.atk, least(Part::Weapon)).into(),
            def: raise(item.def, least(Part::Armor)),
        })
    }

    /// `rebirths`번 환생한 사람이 `kind`인 무기를 끝까지 강화했을 때 가장 높은 공격력.
    pub fn best_atk(&self, kind: u8, rebirths: u16) -> u32 {
        let me = Grown {
            level: MAX_LEVEL,
            rebirths,
        };
        let same = self
            .items
            .iter()
            .filter(|item| item.weapon == Some(kind) && self.drops(me, item.tier));
        let atks = same.filter_map(|item| Some(self.gear(item.id, self.shop.enhance.max)?.atk));
        atks.max().unwrap_or(0)
    }

    /// `plus`에서 하나 더 강화하는 값.
    pub fn enhance_cost(&self, item: u8, plus: u16) -> Option<u32> {
        let tier = usize::from(self.item(item)?.tier);
        Some(self.shop.enhance.cost_base.get(tier - 1)? * (u32::from(plus) + 1))
    }

    /// 가방이 가득 차 저절로 팔릴 때 받는 골드.
    pub fn auto_price(&self, item: &Item) -> u32 {
        floor(f64::from(item.sell_price) * self.auto_sell_ratio)
    }
}

impl Item {
    /// `boons`를 가진 사람이 `to` 칸에 낄 수 있는지. 추가 무기 칸은 은혜만큼만 열린다.
    pub fn fits(&self, to: u8, boons: &Boons) -> bool {
        match self.part {
            Part::Weapon => to == slot::MAIN || boons.sheaths().any(|open| open == to),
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
        let stack = |(&(item, plus, slot), uid): (&(u8, u8, u8), u32)| ItemStack {
            uid,
            item,
            plus: plus.into(),
            slot,
        };
        items.map(stack).collect()
    }

    fn numbers(level: u8, items: &[(u8, u8, u8)]) -> [u32; 4] {
        let a = RULES.ability(level, &worn(items), &Boons::default());
        let a = a.unwrap();
        [a.max_hp, a.max_mp.into(), a.atk, a.def.into()]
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
        // 예비 칸과 추가 칸의 무기, 가방 속의 것은 더하지 않는다.
        let spare = [
            (1, 0, slot::MAIN),
            (12, 10, slot::SPARE),
            (24, 10, slot::EXTRA),
            (65, 0, slot::BAG),
        ];
        assert_eq!(numbers(1, &spare), [61, 34, 14, 1]);
        assert_eq!(RULES.ability(1, &[], &Boons::default()), None);
    }

    fn powered(weapon: u8, times: u16) -> Boons {
        let mut powers = vec![0; 9];
        powers[usize::from(weapon) - 1] = times;
        let boons = protocol::ServerMsg::Boons {
            slots: 0,
            speed: 0,
            cooldowns: vec![0; 9],
            powers,
        };
        Boons::heard(&boons).unwrap()
    }

    #[test]
    fn every_rebirth_hardens_the_body_whatever_was_chosen() {
        let most = [(12, 10, slot::MAIN), (59, 10, slot::ARMOR)];
        let body = |weapon, times| {
            let ability = RULES.ability(30, &worn(&most), &powered(weapon, times));
            let Ability {
                max_hp,
                max_mp,
                def,
                ..
            } = ability.unwrap();
            [max_hp, max_mp.into(), def.into()]
        };
        let [hp, mp, def] = body(2, 0);
        // 최대 마력은 2%씩, 두 배까지만 는다.
        for (times, percent, mana) in [
            (1, 110, 102),
            (3, 130, 106),
            (35, 450, 170),
            (1000, 10_100, 200),
        ] {
            let grown = [hp * percent / 100, mp * mana / 100, def * percent / 100];
            assert_eq!([2, 9].map(|weapon| body(weapon, times)), [grown; 2]);
        }
        assert_eq!(body(2, u16::MAX)[2], 65_535, "방어력의 끝");
    }

    #[test]
    fn the_power_boon_multiplies_the_whole_attack_of_the_weapon_in_hand() {
        let atk = |level, items: &[(u8, u8, u8)], weapon, times| {
            let ability = RULES.ability(level, &worn(items), &powered(weapon, times));
            ability.unwrap().atk
        };
        let wood = [(7, 0, slot::MAIN)];
        let most = [(12, 6, slot::MAIN), (65, 0, slot::ACCESSORY)];
        let times = [0, 1, 2, 10, 30];
        assert_eq!(times.map(|n| atk(1, &wood, 2, n)), [15, 16, 18, 30, 60]);
        assert_eq!(
            times.map(|n| atk(30, &most, 2, n)),
            [142, 156, 170, 284, 568]
        );
        assert_eq!(atk(30, &most, 3, 30), 142, "다른 무기의 은혜");
        assert_eq!(atk(30, &most, 2, 4606), 65_547, "2바이트를 넘어도 는다");
        assert_eq!(atk(30, &most, 2, u16::MAX), 930_739);
    }

    #[test]
    fn extra_slots_open_one_by_one_and_hold_only_weapons() {
        let opened = |slots| {
            let boons = (0..slots).fold(Boons::default(), |boons, _| {
                boons.with(super::super::Wish {
                    boon: protocol::boon::SLOT,
                    weapon: 0,
                })
            });
            let fits = |item: u8| -> Vec<u8> {
                let item = RULES.item(item).unwrap();
                (0..=13).filter(|&to| item.fits(to, &boons)).collect()
            };
            assert_eq!((fits(55), fits(65)), (vec![3], vec![4]));
            fits(1)
        };
        assert_eq!(opened(0), [1, 2]);
        assert_eq!(opened(2), [1, 2, 5, 6]);
        assert_eq!(opened(7), [1, 2, 5, 6, 7, 8, 9, 10, 11]);
    }

    #[test]
    fn enhancing_adds_a_rounded_up_share_and_at_least_one_to_the_main_stat() {
        let gear = |item, plus| {
            let a = RULES.gear(item, plus).unwrap();
            [a.max_hp, a.max_mp.into(), a.atk, a.def.into()]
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
