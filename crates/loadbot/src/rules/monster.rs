//! 몬스터와 보스, 잡았을 때의 보상.

use std::ops::RangeInclusive;

use serde::Deserialize;

use super::{Ability, MAX_LEVEL, Rules, Weapon, ceil, exp_need, floor, zones};
use crate::map::{Coord, Pos};

/// 이만큼 체력을 잃을 상대까지만 혼자 덤빈다.
const AFFORDABLE: f64 = 0.6;
/// 잡을 수 있는 가장 센 상대보다 이만큼 넘게 약한 상대는 쫓지 않는다.
const LEVEL_SPAN: u8 = 6;
/// 바깥 땅의 장비가 나오는 가장 낮은 보상 레벨.
const OUTER_LEVEL: u8 = 21;
/// 보스의 최대 체력은 아무리 많은 사람이 싸워도 여기서 멈춘다.
const MOST_BOSS_HP: u32 = u32::MAX / 2;
/// 보스와 일찍부터 싸운 사람이 놓쳐도 되는 구간.
const SPARE_WINDOWS: u32 = 2;
/// 이보다 많은 사람이 함께 잡으면 도운 몫은 언제나 경험치 1에 골드 0이다.
const MOST_HELPERS: u32 = 400;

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
    /// 방어력이 아무리 높아도 공격력의 이만큼은 들어간다.
    #[serde(default)]
    min_damage_ratio: f64,
    /// 경험치와 골드에 곱하는 비율(%). 다 받으려면 그만큼 환생해야 한다.
    #[serde(default = "plain")]
    reward: u32,
}

fn plain() -> u32 {
    100
}

#[derive(Deserialize)]
pub struct Boss {
    #[serde(flatten)]
    pub kind: MonsterKind,
    x: Coord,
    y: Coord,
    hp_base: u32,
    /// 나타나서 떠날 때까지.
    pub lifetime_ticks: u32,
    pub roam_radius: u8,
    /// 제단에서 이만큼 안이면 함께 싸우는 것이다.
    pub arena_radius: u8,
    /// 이만큼 싸우지 않은 사람은 빠진 것이고, 다시 싸우면 새로 시작한 것이다.
    pub active_ticks: u32,
    /// 아무도 싸우지 않고 이만큼 지나면 체력과 점수가 처음으로 돌아간다.
    pub reset_ticks: u32,
    /// 보스 둘레를 내려칠 때와 멀리 있는 사람을 노릴 때의 넓이.
    pub slam_radius: u8,
    pub far_slam_radius: u8,
    pub slam_warning_ticks: u32,
    pub slam_atk: u16,
    #[serde(rename = "reward_min_windows")]
    pub points_needed: u8,
    /// 이 시간마다 한 점까지 얻는다.
    reward_window_ticks: u32,
    reward_exp_ratio: f64,
    reward_exp_min: u32,
    reward_gold_per_level: u32,
}

/// 함께 잡은 몬스터의 몫을 나누는 규칙.
#[derive(Deserialize)]
pub struct Share {
    /// 둘 이상이 함께 잡으면 때린 몫에 곱하는 수.
    together: f64,
    /// 도운 사람이 받는 가장 큰 몫.
    help_min: f64,
    /// 몬스터의 레벨이 내 레벨보다 이만큼 넘게 높으면 그만큼으로만 보상한다.
    level_gap: u8,
}

/// 잡은 사람의 레벨과 환생한 횟수.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grown {
    pub level: u8,
    pub rebirths: u16,
}

/// 잡았을 때 나누기 전의 보상을 정하는 것. `level`은 보상 레벨, `percent`는 곱하는 비율이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Worth {
    level: u8,
    percent: u32,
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

    /// 제단에서 이만큼 안에 있으면 보스가 보이지 않아도 내려치기 표시를 받는다.
    pub fn slam_reach(&self) -> u8 {
        self.arena_radius + self.far_slam_radius
    }

    /// 싸우기 시작해 점수를 얻고 `ticks`가 지나 보스가 쓰러졌을 때, 보상을 받을 수 있는 가장 적은 점수.
    /// 일찍부터 싸웠으면 그때부터 지나온 구간의 수까지 줄어든다. 구간이 언제 바뀌는지는 모른다.
    pub fn least_points(&self, ticks: u32) -> u8 {
        self.points_after(ticks / self.reward_window_ticks)
    }

    /// 이만큼 있으면 은혜를 지니고 일찍부터 싸운 사람은 반드시 받는 점수.
    pub fn most_points(&self, ticks: u32) -> u8 {
        self.points_after(ticks.div_ceil(self.reward_window_ticks))
    }

    /// 일찍부터 싸워 `windows`구간을 지나온 사람에게 필요한 점수.
    fn points_after(&self, windows: u32) -> u8 {
        let needed = windows.saturating_sub(SPARE_WINDOWS);
        needed.clamp(1, self.points_needed.into()) as u8
    }

    /// 최대 체력이 있을 수 있는 값인지. 싸우는 사람들의 레벨과 은혜만큼 늘어나고, 은혜에는 끝이 없다.
    pub fn hp_fits(&self, max_hp: u32) -> bool {
        (self.hp_base..=MOST_BOSS_HP).contains(&max_hp)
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

    /// `kind`가 공격력 `atk`로 방어력이 `def`이고 `rebirths`번 환생한 사람을 때려 깎는 체력.
    /// 보스는 맞는 사람의 몸이 단단해진 만큼 세게 때린다.
    pub fn wound(&self, kind: &MonsterKind, atk: u16, def: u16, rebirths: u16) -> u32 {
        let atk = match self.is_boss(kind) {
            true => u32::from(atk) * self.toughened(rebirths) / 100,
            false => atk.into(),
        };
        let least = ceil(f64::from(atk) * kind.min_damage_ratio);
        atk.saturating_sub(def.into()).max(least).max(1)
    }

    /// 이 능력치에 알맞은 상대. 약한 것부터이고 비어 있지 않다. 바깥 땅에서는 한 땅에서만 고른다.
    pub fn prey(&self, weapon: &Weapon, me: Ability) -> &[MonsterKind] {
        let best = self.best_prey(weapon, me);
        let top = &self.monsters[best];
        let first = match self.rebirths_for(top) {
            0 => {
                let floor = top.level.saturating_sub(LEVEL_SPAN);
                self.monsters.partition_point(|m| m.level < floor)
            }
            wanted => self
                .monsters
                .partition_point(|m| self.rebirths_for(m) < wanted),
        };
        &self.monsters[first..=best]
    }

    /// 혼자서는 버거운 상대. 비어 있지 않다.
    pub fn dangerous_prey(&self, weapon: &Weapon, me: Ability) -> &[MonsterKind] {
        let last = self.monsters.len() - 1;
        let first = (self.best_prey(weapon, me) + 1).min(last);
        &self.monsters[first..=(first + 1).min(last)]
    }

    /// `zone`에 사는 것 모두.
    pub fn residents(&self, zone: u8) -> impl Iterator<Item = &MonsterKind> {
        self.monsters.iter().filter(move |m| m.zone == zone)
    }

    /// `kind`가 사는 땅에 권하는 환생 횟수. 가운데 땅은 0이다.
    fn rebirths_for(&self, kind: &MonsterKind) -> u16 {
        let home = zones().iter().find(|zone| zone.id == kind.zone);
        home.and_then(|zone| zone.rebirths).unwrap_or(0)
    }

    /// 혼자 덤빌 수 있는 가장 센 상대의 자리.
    fn best_prey(&self, weapon: &Weapon, me: Ability) -> usize {
        let affordable = |m: &MonsterKind| m.cost(weapon, me) <= AFFORDABLE;
        self.monsters.iter().rposition(affordable).unwrap_or(0)
    }

    /// `me`가 받을 수 있는 보상이면 무엇에 대한 것인지.
    ///
    /// 몬스터의 레벨은 내 레벨 + 5까지만 치고, 바깥 땅의 더 주는 비율은 내가 환생한 만큼까지만 친다.
    /// `help`면 때린 몫보다 큰, 도운 몫을 받은 것이다.
    pub fn prize(&self, me: Grown, exp: u32, gold: u32, help: bool) -> Option<Prize> {
        let level = me.level;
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
        let mut worths = self.monsters.iter().map(|monster| self.worth(monster, me));
        let paid = worths.any(|met| match help {
            true => self.is_helped_share(met, level, exp, gold),
            false => is_fought_share(met, level, exp, gold),
        });
        paid.then_some(Prize::Monster)
    }

    fn worth(&self, kind: &MonsterKind, me: Grown) -> Worth {
        Worth {
            level: kind.level.min(me.level + self.share.level_gap),
            percent: kind.reward.min(self.toughened(me.rebirths)),
        }
    }

    /// `kind`를 때려잡아 받을 수 있는 보상인지.
    pub fn pays(&self, kind: &MonsterKind, me: Grown, exp: u32, gold: u32) -> bool {
        is_fought_share(self.worth(kind, me), me.level, exp, gold)
    }

    /// `kind`에게서 `me`가 얻는 장비의 단계.
    pub fn tier_from(&self, kind: &MonsterKind, me: Grown) -> u8 {
        let level = self.worth(kind, me).level;
        let wanted = u32::from(self.rebirths_for(kind));
        let land = zones().iter().find(|zone| zone.id == kind.zone);
        let is_open = level >= OUTER_LEVEL && wanted <= 2 * u32::from(me.rebirths);
        let outer = land.and_then(|land| land.tier).filter(|_| is_open);
        outer.unwrap_or((level - 1) / 10 + 1)
    }

    /// 도운 몫인지. 때린 몫과 달리 함께한 사람 수로만 정해진다.
    fn is_helped_share(&self, met: Worth, level: u8, exp: u32, gold: u32) -> bool {
        (1..=MOST_HELPERS).any(|people| {
            let share = self.share.together / f64::from(people);
            let share = share.min(self.share.help_min);
            let fair = match level {
                MAX_LEVEL => 0,
                _ => portion(met.exp(), share).max(1),
            };
            exp == fair && met.golds(share, share).contains(&gold)
        })
    }

    /// `me`가 잡아서 얻을 수 있는 장비의 단계인지.
    ///
    /// 바깥 땅의 단계는 낄 레벨에 거의 닿았고, 그 땅에 권하는 횟수의 절반은 환생했을 때만 나온다.
    pub fn drops(&self, me: Grown, tier: u8) -> bool {
        let mut kinds = self.monsters.iter();
        kinds.any(|kind| self.tier_from(kind, me) == tier)
    }
}

impl MonsterKind {
    /// 기본 공격만으로 혼자 잡는 동안 잃을 체력의 비율.
    fn cost(&self, weapon: &Weapon, me: Ability) -> f64 {
        let hits = self.hp.div_ceil(damage(me.atk, self.def));
        let least = f64::from(self.atk) * self.min_damage_ratio;
        let each = f64::from(damage(self.atk, me.def)).max(least);
        let taken = each * f64::from(hits * weapon.attack_ticks) / f64::from(self.attack_ticks);
        taken / f64::from(me.max_hp)
    }
}

impl Worth {
    /// 비율만큼 늘린 것(반올림).
    fn grown(self, whole: u32) -> u32 {
        (whole * self.percent + 50) / 100
    }

    /// 경험치 전체.
    fn exp(self) -> u32 {
        self.grown(5 + 3 * u32::from(self.level))
    }

    /// 몫이 `least`에서 `most` 사이일 때 받을 수 있는 골드. 나누기 전에는 몬스터의 레벨 ~ 레벨 × 2를 늘린 것이다.
    fn golds(self, least: f64, most: f64) -> RangeInclusive<u32> {
        let level = u32::from(self.level);
        portion(self.grown(level), least)..=portion(self.grown(2 * level), most)
    }
}

/// `whole`에서 내 몫(반올림).
fn portion(whole: u32, share: f64) -> u32 {
    floor(f64::from(whole) * share.min(1.0) + 0.5)
}

/// 때린 만큼 받은 것일 수 있는지. 얼마나 때렸는지는 몰라도 경험치와 골드의 몫은 같다.
fn is_fought_share(met: Worth, level: u8, exp: u32, gold: u32) -> bool {
    let whole = f64::from(met.exp());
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
    least <= 1.0 && met.golds(least, most).contains(&gold)
}

/// 방어력을 빼도 적어도 1은 깎는다.
pub fn damage(atk: u16, def: u16) -> u32 {
    u32::from(atk.saturating_sub(def).max(1))
}

#[cfg(test)]
mod tests {
    use protocol::{ItemStack, boon, slot};

    use super::super::tests::RULES;
    use super::super::{Boons, Goods, WEAPON_KINDS, Wish};
    use super::*;

    fn grown(level: u8, rebirths: u16) -> Grown {
        Grown { level, rebirths }
    }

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
                let me = RULES.ability(level, &[hand], &Boons::default()).unwrap();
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
        let prize = |level, exp, gold| RULES.prize(grown(level, 0), exp, gold, false);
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
        assert_eq!(prize(MAX_LEVEL, 0, 60), Some(Prize::Monster), "바깥 땅");
        assert_eq!(prize(MAX_LEVEL, 0, 61), None);
        assert_eq!(prize(1, 0, 2), None);
    }

    #[test]
    fn helpers_are_paid_by_how_many_took_part_and_never_more_than_half() {
        let helped = |level, exp, gold| RULES.prize(grown(level, 0), exp, gold, true);
        let paid = Some(Prize::Monster);
        // 5레벨 몬스터는 경험치 20, 골드 5~10. 넷까지는 절반, 다섯이면 40%, 여섯이면 33%다.
        assert_eq!(helped(1, 10, 3), paid);
        assert_eq!(helped(1, 10, 5), paid);
        assert_eq!(helped(1, 8, 2), paid);
        assert_eq!(helped(1, 7, 3), paid);
        assert_eq!(helped(1, 10, 6), None, "골드만 절반을 넘는다");
        // 혼자 다 잡았거나 때린 몫이 80%인데 도움이라고 한다.
        assert_eq!(helped(1, 20, 7), None);
        assert_eq!(helped(1, 16, 6), None);
        // 30레벨 몬스터의 골드 30~60의 절반까지.
        assert_eq!(helped(MAX_LEVEL, 0, 30), paid);
        assert_eq!(helped(MAX_LEVEL, 0, 31), None);
        assert_eq!(helped(1, 0, 3), None);
    }

    #[test]
    fn the_boss_always_wounds_by_a_quarter_of_its_attack() {
        let (boss, foe) = (&RULES.boss.kind, RULES.monster(1).unwrap());
        assert_eq!(RULES.wound(boss, 80, 10, 0), 70);
        assert_eq!(RULES.wound(boss, 80, 84, 0), 20);
        assert_eq!(RULES.wound(boss, 170, 84, 0), 86);
        assert_eq!(RULES.wound(boss, 170, 160, 0), 43, "올림");
        assert_eq!(RULES.wound(boss, 60, 84, 0), 15, "약화된 공격력의 25%");
        assert_eq!(RULES.wound(foe, 6, 84, 0), 1);
        // 세 번 환생한 사람은 공격력 104로, 천 번이면 8,080으로 때린다.
        assert_eq!(RULES.wound(boss, 80, 81, 3), 26);
        assert_eq!(RULES.wound(boss, 80, 6363, 1000), 2020);
        assert_eq!(RULES.wound(foe, 90, 81, 3), 9, "보스가 아니면 그대로다");
    }

    #[test]
    fn the_boss_pays_by_my_level() {
        let prize = |level, exp, gold, help| RULES.prize(grown(level, 70), exp, gold, help);
        assert_eq!(prize(20, 2000, 2000, false), Some(Prize::Boss));
        assert_eq!(prize(1, 95, 100, false), Some(Prize::Boss));
        assert_eq!(prize(30, 0, 3000, false), Some(Prize::Boss));
        assert_eq!(prize(20, 2000, 2000, true), None);
        assert_eq!(prize(20, 2000, 2100, false), None);
    }

    #[test]
    fn a_quick_kill_needs_only_the_windows_since_the_first_blow() {
        let after = [0, 149, 199, 200, 399, 400, 9000];
        let least = after.map(|ticks| RULES.boss.least_points(ticks));
        assert_eq!(least, [1, 1, 1, 2, 5, 6, 6]);
        let most = after.map(|ticks| RULES.boss.most_points(ticks));
        assert_eq!(most, [1, 1, 2, 2, 6, 6, 6]);
    }

    #[test]
    fn the_most_health_of_the_boss_starts_at_ten_thousand_and_stops_at_half_the_range() {
        let fits = |max_hp| RULES.boss.hp_fits(max_hp);
        assert!(fits(10_000) && fits(2_147_483_647));
        assert!(!fits(9_999) && !fits(2_147_483_648));
    }

    #[test]
    fn drops_are_at_most_the_tier_of_the_rewarded_level() {
        let tiers = |level, rebirths| -> Vec<u8> {
            let me = grown(level, rebirths);
            (0..=9).filter(|&tier| RULES.drops(me, tier)).collect()
        };
        assert_eq!(tiers(5, 0), [1]);
        assert_eq!(tiers(6, 0), [1, 2]);
        assert_eq!(tiers(15, 5000), [1, 2]);
        assert_eq!(tiers(30, 0), [1, 2, 3]);
        // 바깥 땅은 권하는 횟수(2, 8, 22, 35, 200)의 절반부터, 보상 레벨 21부터다.
        assert_eq!(tiers(16, 1), [1, 2, 3, 4]);
        assert_eq!(tiers(30, 17), [1, 2, 3, 4, 5, 6]);
        assert_eq!(tiers(30, 99), [1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(tiers(30, 100), [1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn the_outer_lands_pay_more_up_to_what_i_have_grown() {
        let most = |rebirths| {
            let monsters = RULES.monsters.iter();
            let percents = monsters.map(|kind| kind.reward.min(RULES.toughened(rebirths)));
            percents.max().unwrap()
        };
        assert_eq!((most(0), most(1), most(10)), (100, 110, 200));
        let paid = Some(Prize::Monster);
        for rebirths in [0, 1, 10] {
            // 30레벨 몬스터의 경험치는 95, 골드는 30~60이고 둘 다 환생한 만큼까지 늘어난다.
            let me = grown(29, rebirths);
            let percent = most(rebirths);
            let exp = (95 * percent + 50) / 100;
            let gold = (60 * percent + 50) / 100;
            assert_eq!(RULES.prize(me, exp, gold, false), paid);
            assert_eq!(RULES.prize(me, exp + 1, gold, false), None);
            assert_eq!(RULES.prize(me, exp, gold + 1, false), None);
        }
    }

    #[test]
    fn a_quarter_of_an_outer_monster_gets_through_any_armor() {
        let outer = RULES.monsters.last().unwrap();
        let least = ceil(f64::from(outer.atk) * 0.25);
        assert_eq!(RULES.wound(outer, outer.atk, u16::MAX, 5000), least);
    }

    #[test]
    fn the_reborn_hunt_in_one_of_the_outer_lands() {
        let lands = |rebirths: u16| -> Vec<u8> {
            let mut boons = Boons::default();
            for _ in 0..rebirths {
                boons = boons.with(Wish {
                    boon: boon::POWER,
                    weapon: 1,
                });
            }
            let hand = |plus| ItemStack {
                uid: 1,
                item: 1,
                plus,
                slot: slot::MAIN,
            };
            let me = RULES.ability(MAX_LEVEL, &[hand(10)], &boons).unwrap();
            let prey = RULES.prey(RULES.weapon(1).unwrap(), me);
            let mut zones: Vec<_> = prey.iter().map(|kind| kind.zone).collect();
            zones.dedup();
            zones
        };
        assert!(lands(0).iter().all(|&zone| zone <= 3));
        assert_eq!((lands(100).len(), lands(5000)), (1, vec![20]));
        assert!(lands(100)[0] > 8);
    }
}
