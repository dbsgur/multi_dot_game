//! 봇이 싸울 상대를 고르고 서버의 숫자를 검산하는 데 쓰는 게임 규칙.
//!
//! 서버의 계산이 맞는지 확인하려는 것이므로 `world`의 코드를 쓰지 않고 데이터 파일을 직접 읽는다.

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::map::Pos;

pub const MAX_LEVEL: u8 = 30;
pub const TICK_MS: u32 = 100;
/// 이만큼 체력을 잃을 상대까지만 혼자 덤빈다.
const AFFORDABLE: f64 = 0.6;
/// 잡을 수 있는 가장 센 상대보다 이만큼 넘게 약한 상대는 쫓지 않는다.
const LEVEL_SPAN: u8 = 6;

pub struct Rules {
    jobs: Vec<Job>,
    monsters: Vec<MonsterKind>,
    skills: Vec<Skill>,
}

/// 능력치마다 `[기본, 레벨당]`.
#[derive(Debug, Deserialize)]
pub struct Job {
    id: u8,
    hp: [f64; 2],
    mp: [f64; 2],
    atk: [f64; 2],
    def: [f64; 2],
    pub range: u8,
    pub attack_ticks: u32,
}

#[derive(Debug, Deserialize)]
pub struct MonsterKind {
    pub id: u8,
    pub level: u8,
    pub zone: u8,
    pub hp: u32,
    atk: u16,
    def: u16,
    attack_ticks: u32,
    pub move_ticks: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aim {
    Enemy,
    #[serde(rename = "self")]
    Myself,
}

#[derive(Debug, Deserialize)]
pub struct Skill {
    job: u8,
    pub slot: u8,
    pub level: u8,
    pub mp: u16,
    #[serde(rename = "target")]
    pub aim: Aim,
    pub range: u8,
    pub radius: u8,
    pub power: f64,
    /// 회복 스킬이면 되살리는 체력 비율.
    pub heal: Option<f64>,
}

/// 장비가 없을 때의 능력치.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ability {
    pub max_hp: u16,
    pub max_mp: u16,
    pub atk: u16,
    pub def: u16,
}

impl Rules {
    pub fn load() -> Result<Self> {
        #[derive(Deserialize)]
        struct Jobs {
            jobs: Vec<Job>,
        }
        #[derive(Deserialize)]
        struct Monsters {
            monsters: Vec<MonsterKind>,
        }
        #[derive(Deserialize)]
        struct Skills {
            skills: Vec<Skill>,
        }
        let Jobs { jobs } =
            serde_json::from_str(include_str!("../../../shared/data/jobs.json")).context("jobs")?;
        let Monsters { mut monsters } =
            serde_json::from_str(include_str!("../../../shared/data/monsters.json"))
                .context("monsters")?;
        let Skills { skills } =
            serde_json::from_str(include_str!("../../../shared/data/skills.json"))
                .context("skills")?;
        monsters.sort_by_key(|m| m.level);
        Ok(Self {
            jobs,
            monsters,
            skills,
        })
    }

    pub fn job(&self, id: u8) -> Option<&Job> {
        self.jobs.iter().find(|j| j.id == id)
    }

    pub fn monster(&self, kind: u8) -> Option<&MonsterKind> {
        self.monsters.iter().find(|m| m.id == kind)
    }

    pub fn skills(&self, job: u8) -> impl Iterator<Item = &Skill> {
        self.skills.iter().filter(move |s| s.job == job)
    }

    /// 이 레벨에 알맞은 상대. 약한 것부터이고 비어 있지 않다.
    pub fn prey(&self, job: &Job, level: u8) -> &[MonsterKind] {
        let me = job.ability(level);
        let affordable = |m: &MonsterKind| m.cost(job, me) <= AFFORDABLE;
        let best = self.monsters.iter().rposition(affordable).unwrap_or(0);
        let floor = self.monsters[best].level.saturating_sub(LEVEL_SPAN);
        let first = self.monsters.partition_point(|m| m.level < floor);
        &self.monsters[first..=best]
    }
}

impl Job {
    pub fn ability(&self, level: u8) -> Ability {
        let at = |[base, per]: [f64; 2]| (base + per * f64::from(level)).floor() as u16;
        Ability {
            max_hp: at(self.hp),
            max_mp: at(self.mp),
            atk: at(self.atk),
            def: at(self.def),
        }
    }
}

impl MonsterKind {
    /// 기본 공격만으로 혼자 잡는 동안 잃을 체력의 비율.
    fn cost(&self, job: &Job, me: Ability) -> f64 {
        let hits = self.hp.div_ceil(damage(me.atk, self.def));
        let taken = f64::from(damage(self.atk, me.def)) * f64::from(hits * job.attack_ticks)
            / f64::from(self.attack_ticks);
        taken / f64::from(me.max_hp)
    }
}

fn damage(atk: u16, def: u16) -> u32 {
    u32::from(atk.saturating_sub(def).max(1))
}

/// 다음 레벨까지 필요한 경험치.
pub fn exp_need(level: u8) -> u32 {
    20 * u32::from(level).pow(2)
}

/// 1레벨부터 쌓은 경험치.
pub fn total_exp(level: u8, exp: u32) -> u32 {
    (1..level).map(exp_need).sum::<u32>() + exp
}

/// 0은 마을, 3은 고급. `game-rules.md`의 표와 같다.
pub fn zone_at((x, y): Pos) -> u8 {
    let inside = |min: u8, max: u8| (min..=max).contains(&x) && (min..=max).contains(&y);
    match () {
        () if inside(104, 151) => 0,
        () if inside(73, 182) => 1,
        () if inside(36, 219) => 2,
        () => 3,
    }
}

pub fn in_town(at: Pos) -> bool {
    zone_at(at) == 0
}

/// 가로·세로 차이 중 큰 값.
pub fn distance(a: Pos, b: Pos) -> u8 {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}

#[cfg(test)]
pub mod tests {
    use std::sync::LazyLock;

    use super::*;

    pub static RULES: LazyLock<Rules> = LazyLock::new(|| Rules::load().unwrap());

    #[test]
    fn abilities_grow_with_level() {
        let swordsman = RULES.job(0).unwrap().ability(1);
        assert_eq!((swordsman.max_hp, swordsman.max_mp), (72, 22));
        assert_eq!((swordsman.atk, swordsman.def), (10, 3));
        let mage = RULES.job(1).unwrap().ability(5);
        assert_eq!((mage.atk, mage.def), (20, 3), "소수점은 버린다");
    }

    #[test]
    fn exp_adds_up_over_levels() {
        assert_eq!(exp_need(3), 180);
        assert_eq!(total_exp(1, 5), 5);
        assert_eq!(total_exp(3, 7), 20 + 80 + 7);
    }

    #[test]
    fn stronger_bots_hunt_stronger_monsters() {
        for job in &RULES.jobs {
            let levels = |level| -> Vec<u8> {
                let prey = RULES.prey(job, level);
                prey.iter().map(|m| m.level).collect()
            };
            assert_eq!(levels(1), [2], "가장 약한 것밖에 못 잡는다");
            assert!(!levels(MAX_LEVEL).contains(&2));
            assert!(levels(MAX_LEVEL).last() > levels(10).last());
        }
    }

    #[test]
    fn zones_are_nested_squares() {
        assert_eq!(
            [(104, 151), (103, 128), (72, 128), (128, 220)].map(zone_at),
            [0, 1, 2, 3]
        );
    }
}
