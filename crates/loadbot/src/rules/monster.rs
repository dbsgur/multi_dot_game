//! 몬스터와 보스, 잡았을 때의 보상.

use serde::Deserialize;

use super::{Ability, MAX_LEVEL, Rules, Weapon, exp_need, floor};
use crate::map::Pos;

/// 이만큼 체력을 잃을 상대까지만 혼자 덤빈다.
const AFFORDABLE: f64 = 0.6;
/// 잡을 수 있는 가장 센 상대보다 이만큼 넘게 약한 상대는 쫓지 않는다.
const LEVEL_SPAN: u8 = 6;

#[derive(Debug, Clone, Deserialize)]
pub struct MonsterKind {
    pub id: u8,
    pub level: u8,
    #[serde(default)]
    pub zone: u8,
    /// 보스는 함께 싸우는 사람에 따라 달라지므로 0이다.
    #[serde(default)]
    pub hp: u32,
    pub atk: u16,
    pub def: u16,
    pub attack_ticks: u32,
    pub move_ticks: u32,
}

#[derive(Deserialize)]
pub struct Boss {
    #[serde(flatten)]
    pub kind: MonsterKind,
    x: u8,
    y: u8,
    hp_base: u32,
    hp_per_level_sq: u32,
    pub roam_radius: u8,
    pub slam_radius: u8,
    pub slam_warning_ticks: u32,
    pub slam_atk: u16,
    #[serde(rename = "reward_min_windows")]
    pub points_needed: u8,
    reward_exp_ratio: f64,
    reward_exp_min: u32,
    reward_gold_per_level: u32,
}

/// `Reward`가 무엇에 대한 것인지.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prize {
    Monster,
    Boss,
}

impl Boss {
    pub fn altar(&self) -> Pos {
        (self.x, self.y)
    }

    /// 한 명이 싸울 때와 `people`명이 싸울 때의 최대 체력 사이인지. 아무도 없으면 기본 체력이다.
    pub fn hp_fits(&self, max_hp: u32, people: u32) -> bool {
        let most = self.hp_per_level_sq * u32::from(MAX_LEVEL).pow(2) * people;
        (self.hp_base..=self.hp_base + most).contains(&max_hp)
    }
}

impl Rules {
    /// 보스도 들어 있다.
    pub fn monster(&self, kind: u8) -> Option<&MonsterKind> {
        let all = self.monsters.iter().chain([&self.boss.kind]);
        all.into_iter().find(|m| m.id == kind)
    }

    pub fn is_boss(&self, kind: &MonsterKind) -> bool {
        kind.id == self.boss.kind.id
    }

    /// 이 능력치에 알맞은 상대. 약한 것부터이고 비어 있지 않다.
    pub fn prey(&self, weapon: &Weapon, me: Ability) -> &[MonsterKind] {
        let best = self.best_prey(weapon, me);
        let floor = self.monsters[best].level.saturating_sub(LEVEL_SPAN);
        let first = self.monsters.partition_point(|m| m.level < floor);
        &self.monsters[first..=best]
    }

    /// 혼자서는 버거운 상대. 비어 있지 않다.
    pub fn dangerous_prey(&self, weapon: &Weapon, me: Ability) -> &[MonsterKind] {
        let last = self.monsters.len() - 1;
        let first = (self.best_prey(weapon, me) + 1).min(last);
        &self.monsters[first..=(first + 1).min(last)]
    }

    /// 혼자 덤빌 수 있는 가장 센 상대의 자리.
    fn best_prey(&self, weapon: &Weapon, me: Ability) -> usize {
        let affordable = |m: &MonsterKind| m.cost(weapon, me) <= AFFORDABLE;
        self.monsters.iter().rposition(affordable).unwrap_or(0)
    }

    /// `level`인 사람이 받을 수 있는 보상이면 무엇에 대한 것인지.
    ///
    /// 몫은 알 수 없지만, 경험치와 골드가 같은 몫이어야 하고 몬스터의 레벨은 내 레벨 + 5까지만 친다.
    pub fn prize(&self, level: u8, exp: u32, gold: u32, help: bool) -> Option<Prize> {
        let boss = &self.boss;
        let most = floor(f64::from(exp_need(level)) * boss.reward_exp_ratio);
        let boss_exp = match level {
            MAX_LEVEL => 0,
            _ => most.max(boss.reward_exp_min),
        };
        if (exp, gold, help)
            == (
                boss_exp,
                boss.reward_gold_per_level * u32::from(level),
                false,
            )
        {
            return Some(Prize::Boss);
        }
        let fits = |monster: &MonsterKind| {
            let level_met = monster.level.min(level + self.level_gap);
            let whole = f64::from(5 + 3 * u32::from(level_met));
            let (least, most) = match exp {
                // 가장 높은 레벨에는 경험치를 주지 않으므로 몫을 알 수 없다.
                0 if level == MAX_LEVEL => (0.0, 1.0),
                0 => return false,
                // 아무리 적어도 1은 준다.
                1 => (0.0, 1.5 / whole),
                _ => (
                    (f64::from(exp) - 0.5) / whole,
                    (f64::from(exp) + 0.5) / whole,
                ),
            };
            let portion = |share: f64, times: u32| {
                floor(f64::from(u32::from(level_met) * times) * share.min(1.0) + 0.5)
            };
            least <= 1.0 && (portion(least, 1)..=portion(most, 2)).contains(&gold)
        };
        self.monsters.iter().any(fits).then_some(Prize::Monster)
    }

    /// `level`인 사람이 잡아서 얻을 수 있는 장비의 가장 높은 단계.
    pub fn best_tier(&self, level: u8) -> u8 {
        ((level + self.level_gap).min(MAX_LEVEL) - 1) / 10 + 1
    }
}

impl MonsterKind {
    /// 기본 공격만으로 혼자 잡는 동안 잃을 체력의 비율.
    fn cost(&self, weapon: &Weapon, me: Ability) -> f64 {
        let hits = self.hp.div_ceil(damage(me.atk, self.def));
        let taken = f64::from(damage(self.atk, me.def)) * f64::from(hits * weapon.attack_ticks)
            / f64::from(self.attack_ticks);
        taken / f64::from(me.max_hp)
    }
}

/// 방어력을 빼도 적어도 1은 깎는다.
pub fn damage(atk: u16, def: u16) -> u32 {
    u32::from(atk.saturating_sub(def).max(1))
}

#[cfg(test)]
mod tests {
    use protocol::{ItemStack, slot};

    use super::super::tests::RULES;
    use super::super::{Goods, WEAPON_KINDS};
    use super::*;

    #[test]
    fn stronger_bots_hunt_stronger_monsters() {
        for weapon in 1..=WEAPON_KINDS {
            let mut arms = RULES
                .shop
                .entries()
                .iter()
                .filter_map(|entry| match entry.goods {
                    Goods::Item { item } if RULES.item(item)?.weapon == Some(weapon) => Some(item),
                    _ => None,
                });
            let item = arms.next().unwrap();
            let levels = |level| -> Vec<u8> {
                let hand = ItemStack {
                    uid: 1,
                    item,
                    plus: 0,
                    slot: slot::MAIN,
                };
                let me = RULES.ability(level, &[hand]).unwrap();
                RULES
                    .prey(RULES.weapon(weapon).unwrap(), me)
                    .iter()
                    .map(|m| m.level)
                    .collect()
            };
            assert_eq!(levels(1)[0], 2, "가장 약한 것부터");
            assert!(!levels(MAX_LEVEL).contains(&2), "{weapon}");
            assert!(levels(MAX_LEVEL).last() > levels(5).last(), "{weapon}");
        }
    }

    #[test]
    fn exp_and_gold_come_from_the_same_share_of_a_monster_at_most_five_levels_above() {
        let prize = |level, exp, gold| RULES.prize(level, exp, gold, false);
        // 1레벨이 5레벨 몬스터를 혼자: 경험치 20, 골드 5~10.
        assert_eq!(prize(1, 20, 5), Some(Prize::Monster));
        assert_eq!(prize(1, 20, 10), Some(Prize::Monster));
        assert_eq!(prize(1, 20, 14), None);
        // 28레벨 몬스터라도 1레벨에게는 6레벨로 쳐준다.
        assert_eq!(prize(1, 23, 12), Some(Prize::Monster));
        assert_eq!(prize(1, 26, 7), None);
        // 절반의 몫.
        assert_eq!(prize(1, 10, 4), Some(Prize::Monster));
        assert_eq!(prize(1, 10, 9), None);
        assert_eq!(prize(MAX_LEVEL, 0, 56), Some(Prize::Monster));
        assert_eq!(prize(MAX_LEVEL, 0, 57), None);
        assert_eq!(prize(1, 0, 2), None);
    }

    #[test]
    fn the_boss_pays_by_my_level() {
        assert_eq!(RULES.prize(20, 2000, 2000, false), Some(Prize::Boss));
        assert_eq!(RULES.prize(1, 95, 100, false), Some(Prize::Boss));
        assert_eq!(RULES.prize(30, 0, 3000, false), Some(Prize::Boss));
        assert_eq!(RULES.prize(20, 2000, 2000, true), None);
        assert_eq!(RULES.prize(20, 2000, 2100, false), None);
        assert!(RULES.boss.hp_fits(10_046, 1));
        assert!(!RULES.boss.hp_fits(9_999, 1));
        assert!(!RULES.boss.hp_fits(60_000, 1));
    }

    #[test]
    fn drops_are_at_most_the_tier_of_the_rewarded_level() {
        let tiers = [1, 5, 6, 15, 16, 30].map(|level| RULES.best_tier(level));
        assert_eq!(tiers, [1, 1, 2, 2, 3, 3]);
    }
}
