//! 봇들이 게임에서 무엇을 얼마나 했는지. 서버가 한가했던 까닭이 봇이 놀아서는 아니었는지 본다.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use serde::Serialize;

use super::Criterion;
use crate::behavior::Behavior;
use crate::stats::Stats;

/// 봇 가운데 적어도 이만큼은 그 행동에서 할 일을 해내야 한다. 사냥은 보상을 받는 것,
/// 보스는 함께 싸운 점수를 얻는 것이다.
const FIGHTING_SHARE: f64 = 0.1;
/// 마을에서는 거의 모두가 거래할 수 있다.
const TRADING_SHARE: f64 = 0.9;
/// 처음 가는 곳은 걸어가야 하고, 도중에 쓰러지기도 한다.
const TRAVELLING_SHARE: f64 = 0.1;

/// 하지 않은 것은 `None`이다.
#[derive(Serialize)]
pub struct Play {
    hunt: Option<Hunt>,
    boss: Option<Raid>,
    travel: Option<Travel>,
    trade: Trade,
    rebirth: Rebirth,
}

#[derive(Serialize)]
struct Hunt {
    /// 여럿이 함께 잡은 것도 한 마리로 센다.
    monsters_killed: u64,
    kills_per_bot_minute: f64,
    /// 잡는 데 보태 보상을 받은 횟수.
    rewards: u64,
    rewards_per_bot_minute: f64,
    rewarded_bots: usize,
    exp_per_bot_hour: f64,
    deaths: u64,
    deaths_per_bot_hour: f64,
    attacks: u64,
    skills: u64,
    /// 서버가 받아들인 필살기와 이동 스킬, 대상 없이 바라보는 쪽으로 쓴 스킬.
    ultimates: u64,
    strides: u64,
    aired: u64,
    /// 끝날 때 레벨마다 봇 수.
    levels: BTreeMap<u8, usize>,
}

#[derive(Serialize)]
struct Raid {
    /// 함께 싸운 점수를 얻은 봇.
    fighters: usize,
    /// 가장 높은 점수마다 봇 수.
    points: BTreeMap<u8, usize>,
    rewards: u64,
}

#[derive(Serialize)]
struct Travel {
    /// 될 수 없는 것까지 보낸 요청의 수.
    asked: u64,
    done: u64,
    travelling_bots: usize,
}

#[derive(Serialize)]
struct Trade {
    /// 서버가 받아들인 사고팔기, 강화, 갈아입기.
    accepted: u64,
    trading_bots: usize,
    /// 아래는 보낸 요청의 수.
    sales: u64,
    enhances: u64,
    fittings: u64,
    swaps: u64,
    potions: u64,
    blocks: u64,
}

#[derive(Serialize)]
struct Rebirth {
    /// 틀린 것까지 보낸 요청의 수.
    asked: u64,
    /// 아래는 재기 전에 한 것도 센다.
    done: u64,
    reborn_bots: usize,
    /// 환생할 봇 가운데 30레벨이었던 봇.
    veterans: usize,
}

/// 겉모습 바꾸기. 걷기만 하는 봇도 한다.
#[derive(Serialize)]
pub struct Dressing {
    /// 될 수 없는 것까지 보낸 요청의 수.
    asked: u64,
    changed: u64,
    changed_bots: usize,
    /// 낀 갑옷이나 장신구가 바뀐 횟수.
    gear_changed: u64,
}

impl Dressing {
    pub fn new(stats: &Stats) -> Self {
        Self {
            asked: stats.trading.looks.load(Relaxed),
            changed: sum(&stats.looks),
            changed_bots: active(&stats.looks),
            gear_changed: stats.dresses.load(Relaxed),
        }
    }

    pub fn print(&self) {
        println!(
            "  겉모습         {}번 바꿈 (봇 {}개, 요청 {}번), 낀 장비가 {}번 바뀜",
            self.changed, self.changed_bots, self.asked, self.gear_changed
        );
    }
}

impl Play {
    /// 걷기만 한 봇이면 `None`.
    pub fn new(behavior: Behavior, stats: &Stats, seconds: f64) -> Option<Self> {
        let fights = matches!(behavior, Behavior::Hunt | Behavior::Boss);
        let plays = fights || matches!(behavior, Behavior::Town | Behavior::Travel);
        plays.then(|| Self {
            hunt: fights.then(|| Hunt::new(stats, seconds)),
            boss: (behavior == Behavior::Boss).then(|| Raid::new(stats)),
            travel: (behavior == Behavior::Travel).then(|| Travel::new(stats)),
            trade: Trade::new(stats),
            rebirth: Rebirth::new(stats),
        })
    }

    pub fn judge(&self, count: usize) -> Criterion {
        let required = |share: f64| (count as f64 * share).ceil() as usize;
        let judge = |name, done: usize, share, detail: String| Criterion {
            name,
            pass: done >= required(share),
            detail: format!("{detail}, 기준 {}개", required(share)),
        };
        match self {
            Self {
                boss: Some(raid), ..
            } => {
                let detail = format!("보상 {}번, 함께 싸운 봇 {}개", raid.rewards, raid.fighters);
                judge("봇이 보스와 싸움", raid.fighters, FIGHTING_SHARE, detail)
            }
            Self {
                hunt: Some(hunt), ..
            } => {
                let (kills, bots) = (hunt.monsters_killed, hunt.rewarded_bots);
                let detail = format!("{kills}마리, 보상을 받은 봇 {bots}개");
                judge("봇이 몬스터를 잡음", bots, FIGHTING_SHARE, detail)
            }
            Self {
                travel: Some(travel),
                ..
            } => {
                let (done, bots) = (travel.done, travel.travelling_bots);
                let detail = format!("{done}번, 건너간 봇 {bots}개");
                judge("봇이 안전지대를 오감", bots, TRAVELLING_SHARE, detail)
            }
            Self { trade, .. } => {
                let detail = format!("{}번, 거래한 봇 {}개", trade.accepted, trade.trading_bots);
                judge("봇이 거래함", trade.trading_bots, TRADING_SHARE, detail)
            }
        }
    }

    /// 마을에 머무는 30레벨은 곧바로 환생할 수 있다. 그런 봇이 없었으면 `None`.
    pub fn judge_rebirths(&self) -> Option<Criterion> {
        let stays = self.hunt.is_none() && self.boss.is_none();
        let Rebirth { done, veterans, .. } = self.rebirth;
        (stays && veterans > 0).then(|| Criterion {
            name: "30레벨 봇이 환생함",
            pass: done > 0,
            detail: format!("{done}번, 환생할 30레벨 봇 {veterans}개"),
        })
    }

    pub fn print(&self) {
        if let Some(hunt) = &self.hunt {
            hunt.print();
        }
        if let Some(raid) = &self.boss {
            println!(
                "  보스           함께 싸운 봇 {}개, 보상 {}번, 점수별 봇 {:?}",
                raid.fighters, raid.rewards, raid.points
            );
        }
        if let Some(travel) = &self.travel {
            println!(
                "  안전지대 이동  {}번 (봇 {}개, 요청 {}번)",
                travel.done, travel.travelling_bots, travel.asked
            );
        }
        let t = &self.trade;
        println!(
            "  거래           {}번 이뤄짐 (사고팔기 {}, 강화 {}, 갈아입기 {} 요청)",
            t.accepted, t.sales, t.enhances, t.fittings
        );
        println!(
            "  그 밖의 요청   무기 교체 {}번, 물약 {}번, 차단 {}번",
            t.swaps, t.potions, t.blocks
        );
        let r = &self.rebirth;
        println!(
            "  환생           {}번 (봇 {}개, 환생할 30레벨 봇 {}개, 요청 {}번)",
            r.done, r.reborn_bots, r.veterans, r.asked
        );
    }
}

impl Hunt {
    fn new(stats: &Stats, seconds: f64) -> Self {
        let hunting = &stats.hunting;
        let bots = stats.levels.len() as f64;
        let per_bot = |count: u64, unit_seconds: f64| count as f64 / bots * unit_seconds / seconds;
        let rewards = sum(&stats.rewards);
        let (monsters_killed, deaths) = (hunting.kills.load(Relaxed), hunting.deaths.load(Relaxed));
        // 접속하지 못한 봇의 레벨은 0이다.
        let levels = stats.levels.iter().map(|level| level.load(Relaxed));
        Self {
            monsters_killed,
            kills_per_bot_minute: per_bot(monsters_killed, 60.0),
            rewards,
            rewards_per_bot_minute: per_bot(rewards, 60.0),
            rewarded_bots: active(&stats.rewards),
            exp_per_bot_hour: per_bot(hunting.exp.load(Relaxed), 3600.0),
            deaths,
            deaths_per_bot_hour: per_bot(deaths, 3600.0),
            attacks: hunting.attacks.load(Relaxed),
            skills: hunting.skills.load(Relaxed),
            ultimates: hunting.ultimates.load(Relaxed),
            strides: hunting.strides.load(Relaxed),
            aired: hunting.aired.load(Relaxed),
            levels: tally(levels),
        }
    }

    fn print(&self) {
        println!(
            "  사냥           {}마리 (봇당 1분에 {:.2}마리), 보상 {}번 (봇당 1분에 {:.2}번)",
            self.monsters_killed,
            self.kills_per_bot_minute,
            self.rewards,
            self.rewards_per_bot_minute
        );
        println!(
            "  봇당 1시간     경험치 {:.0}, 사망 {:.1}번",
            self.exp_per_bot_hour, self.deaths_per_bot_hour
        );
        println!(
            "  공격 요청      기본 공격 {}번, 스킬 {}번 (쓴 필살기 {}번, 이동 스킬 {}번, 대상 없이 {}번)",
            self.attacks, self.skills, self.ultimates, self.strides, self.aired
        );
        let levels: Vec<_> = self
            .levels
            .iter()
            .map(|(level, bots)| format!("{level}레벨 {bots}"))
            .collect();
        println!("  끝날 때 레벨   {}", levels.join(", "));
    }
}

impl Raid {
    fn new(stats: &Stats) -> Self {
        let points = tally(stats.boss.points.iter().map(|points| points.load(Relaxed)));
        Self {
            fighters: points.values().sum(),
            points,
            rewards: stats.boss.rewards.load(Relaxed),
        }
    }
}

impl Travel {
    fn new(stats: &Stats) -> Self {
        Self {
            asked: stats.trading.travels.load(Relaxed),
            done: sum(&stats.trips),
            travelling_bots: active(&stats.trips),
        }
    }
}

impl Trade {
    fn new(stats: &Stats) -> Self {
        let sent = &stats.trading;
        let count = |counter: &AtomicU64| counter.load(Relaxed);
        Self {
            accepted: sum(&stats.deals),
            trading_bots: active(&stats.deals),
            sales: count(&sent.sales),
            enhances: count(&sent.enhances),
            fittings: count(&sent.fittings),
            swaps: count(&sent.swaps),
            potions: count(&sent.potions),
            blocks: count(&sent.blocks),
        }
    }
}

impl Rebirth {
    fn new(stats: &Stats) -> Self {
        let veterans = stats.veterans.iter();
        Self {
            asked: stats.trading.rebirths.load(Relaxed),
            done: sum(&stats.rebirths),
            reborn_bots: active(&stats.rebirths),
            veterans: veterans.filter(|was| was.load(Relaxed)).count(),
        }
    }
}

fn sum(counters: &[AtomicU64]) -> u64 {
    counters.iter().map(|counter| counter.load(Relaxed)).sum()
}

/// 한 번이라도 센 봇의 수.
fn active(counters: &[AtomicU64]) -> usize {
    let counts = counters.iter().map(|counter| counter.load(Relaxed));
    counts.filter(|&count| count > 0).count()
}

/// 0을 뺀 값마다 봇 수.
fn tally(values: impl Iterator<Item = u8>) -> BTreeMap<u8, usize> {
    let mut bots = BTreeMap::new();
    for value in values.filter(|&value| value > 0) {
        *bots.entry(value).or_default() += 1;
    }
    bots
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(behavior: Behavior, stats: &Stats) -> Play {
        Play::new(behavior, stats, 30.0).unwrap()
    }

    #[test]
    fn a_hunt_without_kills_fails() {
        let hunt = |rewarded: usize| {
            let stats = Stats::new(100);
            for bot in 0..rewarded {
                stats.hunting.kills.fetch_add(1, Relaxed);
                stats.rewards[bot].fetch_add(2, Relaxed);
            }
            stats.levels[0].store(3, Relaxed);
            play(Behavior::Hunt, &stats)
        };
        assert!(!hunt(0).judge(100).pass);
        assert!(!hunt(9).judge(100).pass);
        assert!(hunt(10).judge(100).pass);
        let good = hunt(10).hunt.unwrap();
        assert_eq!(good.kills_per_bot_minute, 0.2);
        assert_eq!(good.rewards_per_bot_minute, 0.4);
        assert_eq!(good.levels, BTreeMap::from([(3, 1)]));
    }

    #[test]
    fn a_raid_nobody_joins_fails_even_if_other_monsters_die() {
        let raid = |fighters: usize| {
            let stats = Stats::new(100);
            stats.rewards.iter().for_each(|r| r.store(1, Relaxed));
            for points in &stats.boss.points[..fighters] {
                points.store(2, Relaxed);
            }
            play(Behavior::Boss, &stats)
        };
        assert!(!raid(9).judge(100).pass);
        assert!(raid(10).judge(100).pass);
        let points = raid(10).boss.unwrap().points;
        assert_eq!(points, BTreeMap::from([(2, 10)]));
    }

    #[test]
    fn a_journey_nobody_makes_fails_even_if_all_trade() {
        let travel = |travellers: usize| {
            let stats = Stats::new(100);
            stats.deals.iter().for_each(|deals| deals.store(1, Relaxed));
            for trips in &stats.trips[..travellers] {
                trips.store(3, Relaxed);
            }
            play(Behavior::Travel, &stats)
        };
        assert!(!travel(9).judge(100).pass);
        assert!(travel(10).judge(100).pass);
        let Travel {
            done,
            travelling_bots,
            ..
        } = travel(10).travel.unwrap();
        assert_eq!((done, travelling_bots), (30, 10));
    }

    #[test]
    fn a_town_where_few_can_trade_fails() {
        let town = |traders: usize| {
            let stats = Stats::new(100);
            stats.deals[..traders]
                .iter()
                .for_each(|deals| deals.store(1, Relaxed));
            play(Behavior::Town, &stats)
        };
        assert!(!town(89).judge(100).pass);
        assert!(town(90).judge(100).pass);
    }

    #[test]
    fn a_town_where_veterans_are_never_reborn_fails() {
        let town = |behavior, veterans: usize, reborn: usize| {
            let stats = Stats::new(100);
            let was = stats.veterans[..veterans].iter();
            was.for_each(|was| was.store(true, Relaxed));
            let times = stats.rebirths[..reborn].iter();
            times.for_each(|times| times.store(2, Relaxed));
            play(behavior, &stats)
        };
        let passes = |behavior, veterans, reborn| {
            let judged = town(behavior, veterans, reborn).judge_rebirths();
            judged.map(|criterion| criterion.pass)
        };
        assert_eq!(passes(Behavior::Town, 50, 0), Some(false));
        assert_eq!(passes(Behavior::Town, 50, 1), Some(true));
        assert_eq!(passes(Behavior::Town, 0, 0), None, "30레벨이 없다");
        assert_eq!(
            passes(Behavior::Hunt, 50, 0),
            None,
            "아직 가는 길일 수 있다"
        );
        let Rebirth {
            done, reborn_bots, ..
        } = town(Behavior::Town, 50, 3).rebirth;
        assert_eq!((done, reborn_bots), (6, 3));
    }

    #[test]
    fn walkers_have_nothing_to_show_but_their_looks() {
        let stats = Stats::new(3);
        stats.trading.looks.store(9, Relaxed);
        stats.looks[0].store(4, Relaxed);
        stats.looks[2].store(1, Relaxed);
        stats.dresses.store(7, Relaxed);
        for behavior in [Behavior::Walk, Behavior::Crowd] {
            assert!(Play::new(behavior, &stats, 30.0).is_none());
        }
        let Dressing {
            asked,
            changed,
            changed_bots,
            gear_changed,
        } = Dressing::new(&stats);
        assert_eq!((asked, changed, changed_bots, gear_changed), (9, 5, 2, 7));
    }
}
