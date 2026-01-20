use serde::Deserialize;

use crate::map::Zone;
use crate::monster::LEASH;
use crate::world::REMEMBER_TICKS;
use crate::{TICK_MS, growth};

const JOBS_JSON: &str = include_str!("../../../shared/data/jobs.json");
const SKILLS_JSON: &str = include_str!("../../../shared/data/skills.json");
const MONSTERS_JSON: &str = include_str!("../../../shared/data/monsters.json");

/// 직업마다 가진 스킬 수.
pub(crate) const SKILL_SLOTS: usize = 3;
/// 몬스터는 플레이어와 번호를 나눠 쓴다.
const MAX_MONSTERS: usize = 10_000;

/// `shared/data`의 직업, 스킬, 몬스터 표. 검사를 통과한 값만 들어 있다.
pub(crate) struct GameData {
    /// 직업 번호 순서.
    pub jobs: Vec<Job>,
    pub monsters: Vec<Kind>,
}

pub(crate) struct Job {
    /// `[기본, 레벨당]`
    hp: [f64; 2],
    mp: [f64; 2],
    atk: [f64; 2],
    def: [f64; 2],
    pub range: u8,
    pub attack_ticks: u32,
    pub skills: [Skill; SKILL_SLOTS],
}

/// 레벨로 정해지는 능력치.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stats {
    pub max_hp: u16,
    pub max_mp: u16,
    pub atk: u16,
    pub def: u16,
}

#[derive(Clone, Copy)]
pub(crate) struct Skill {
    pub id: u8,
    pub level: u8,
    pub mp: u16,
    pub cooldown_ms: u32,
    /// 몬스터를 골라 쓰는 스킬의 사거리. `None`이면 내 자리에서 쓴다.
    pub range: Option<u8>,
    pub radius: u8,
    pub effect: Effect,
}

#[derive(Clone, Copy)]
pub(crate) enum Effect {
    /// `freeze_ms`가 0이 아니면 맞고 살아남은 몬스터를 묶는다.
    Damage {
        power: f64,
        freeze_ms: u16,
    },
    Guard {
        def_bonus: f64,
        ms: u16,
    },
    Heal {
        ratio: f64,
    },
}

/// 몬스터 종류.
#[derive(Clone)]
pub(crate) struct Kind {
    pub id: u8,
    pub level: u8,
    pub zone: Zone,
    pub hp: u16,
    pub atk: u16,
    pub def: u16,
    /// 0이면 먼저 공격하지 않는다.
    pub aggro_range: u8,
    pub attack_range: u8,
    pub move_ticks: u32,
    pub attack_ticks: u32,
    pub count: usize,
    pub group: usize,
    pub respawn_ticks: u32,
}

impl GameData {
    pub fn load() -> Self {
        Self::parse(JOBS_JSON, SKILLS_JSON, MONSTERS_JSON).expect("shared/data is valid")
    }

    fn parse(jobs: &str, skills: &str, monsters: &str) -> Result<Self, String> {
        let jobs: JobFile = serde_json::from_str(jobs).map_err(|e| format!("jobs: {e}"))?;
        let skills: SkillFile = serde_json::from_str(skills).map_err(|e| format!("skills: {e}"))?;
        let monsters: MonsterFile =
            serde_json::from_str(monsters).map_err(|e| format!("monsters: {e}"))?;

        let jobs = jobs
            .jobs
            .into_iter()
            .enumerate()
            .map(|(index, job)| job.check(index, &skills.skills))
            .collect::<Result<Vec<_>, _>>()?;
        let monsters = monsters
            .monsters
            .into_iter()
            .map(MonsterRow::check)
            .collect::<Result<Vec<_>, _>>()?;
        if monsters.iter().map(|kind| kind.count).sum::<usize>() > MAX_MONSTERS {
            return Err(format!("monsters: more than {MAX_MONSTERS}"));
        }
        Ok(Self { jobs, monsters })
    }
}

impl Job {
    /// 능력치 = 기본 + 레벨당 × 레벨(내림).
    pub fn stats(&self, level: u8) -> Stats {
        let at = |[base, per_level]: [f64; 2]| floor(base + per_level * f64::from(level)) as u16;
        Stats {
            max_hp: at(self.hp),
            max_mp: at(self.mp),
            atk: at(self.atk),
            def: at(self.def),
        }
    }
}

/// 내림. `2.2 × 15`처럼 딱 떨어져야 할 값이 소수 오차 때문에 1 작아지지 않게 한다.
pub(crate) fn floor(value: f64) -> u32 {
    (value + 1e-6) as u32
}

pub(crate) fn ticks(ms: u32) -> u32 {
    ms.div_ceil(TICK_MS as u32)
}

#[derive(Deserialize)]
struct JobFile {
    jobs: Vec<JobRow>,
}

#[derive(Deserialize)]
struct SkillFile {
    skills: Vec<SkillRow>,
}

#[derive(Deserialize)]
struct MonsterFile {
    monsters: Vec<MonsterRow>,
}

#[derive(Deserialize)]
struct JobRow {
    id: u8,
    hp: [f64; 2],
    mp: [f64; 2],
    atk: [f64; 2],
    def: [f64; 2],
    range: u8,
    attack_ticks: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Target {
    Enemy,
    #[serde(rename = "self")]
    Me,
}

#[derive(Deserialize)]
struct SkillRow {
    id: u8,
    job: u8,
    slot: u8,
    level: u8,
    mp: u16,
    cooldown_ms: u32,
    target: Target,
    range: u8,
    radius: u8,
    power: f64,
    #[serde(default)]
    duration_ms: u16,
    #[serde(default)]
    def_bonus: f64,
    #[serde(default)]
    heal: f64,
}

#[derive(Deserialize)]
struct MonsterRow {
    id: u8,
    level: u8,
    zone: u8,
    hp: u16,
    atk: u16,
    def: u16,
    aggro_range: u8,
    attack_range: u8,
    move_ticks: u32,
    attack_ticks: u32,
    count: usize,
    group: usize,
    respawn_ticks: u32,
}

impl JobRow {
    fn check(self, index: usize, skills: &[SkillRow]) -> Result<Job, String> {
        let id = self.id;
        let fail = |why: &str| Err(format!("job {id}: {why}"));
        if usize::from(id) != index {
            return fail("ids must count up from 0");
        }
        if self.range == 0 || self.attack_ticks == 0 {
            return fail("range and attack_ticks must be positive");
        }
        for [base, per_level] in [self.hp, self.mp, self.atk, self.def] {
            let highest = base + per_level * f64::from(growth::MAX_LEVEL);
            // 방어력은 스킬로 두 배까지 오른다.
            if base < 0.0 || per_level < 0.0 || highest > f64::from(u16::MAX / 2) {
                return fail("stats must fit in u16");
            }
        }
        if self.hp[0] < 1.0 {
            return fail("hp must be positive");
        }

        let mut own: Vec<&SkillRow> = skills.iter().filter(|skill| skill.job == id).collect();
        own.sort_by_key(|skill| skill.slot);
        if !own
            .iter()
            .map(|skill| usize::from(skill.slot))
            .eq(0..SKILL_SLOTS)
        {
            return fail("needs one skill for each slot");
        }
        let skills = own
            .into_iter()
            .map(SkillRow::check)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Job {
            hp: self.hp,
            mp: self.mp,
            atk: self.atk,
            def: self.def,
            range: self.range,
            attack_ticks: self.attack_ticks,
            skills: skills.try_into().ok().expect("slots were counted"),
        })
    }
}

impl SkillRow {
    fn check(&self) -> Result<Skill, String> {
        let fail = |why: &str| Err(format!("skill {}: {why}", self.id));
        if !(1..=growth::MAX_LEVEL).contains(&self.level) {
            return fail("level out of range");
        }
        if ticks(self.cooldown_ms) > REMEMBER_TICKS {
            return fail("cooldown is longer than the world remembers people who left");
        }
        if self.def_bonus > 1.0 || self.heal > 1.0 {
            return fail("def_bonus and heal must not exceed 1");
        }
        let range = match self.target {
            Target::Enemy if self.range == 0 => return fail("range must be positive"),
            Target::Enemy => Some(self.range),
            Target::Me => None,
        };
        let effect = match (self.power > 0.0, self.def_bonus > 0.0, self.heal > 0.0) {
            (true, false, false) => Effect::Damage {
                power: self.power,
                freeze_ms: self.duration_ms,
            },
            (false, true, false) if range.is_none() && self.duration_ms > 0 => Effect::Guard {
                def_bonus: self.def_bonus,
                ms: self.duration_ms,
            },
            (false, false, true) if range.is_none() => Effect::Heal { ratio: self.heal },
            _ => return fail("needs exactly one of power, def_bonus and heal"),
        };
        Ok(Skill {
            id: self.id,
            level: self.level,
            mp: self.mp,
            cooldown_ms: self.cooldown_ms,
            range,
            radius: self.radius,
            effect,
        })
    }
}

impl MonsterRow {
    fn check(self) -> Result<Kind, String> {
        let id = self.id;
        let fail = |why: &str| Err(format!("monster {id}: {why}"));
        let zone = match self.zone {
            1 => Zone::Beginner,
            2 => Zone::Middle,
            3 => Zone::Advanced,
            _ => return fail("zone must be 1, 2 or 3"),
        };
        if self.hp == 0 || self.group == 0 || self.attack_range == 0 {
            return fail("hp, group and attack_range must be positive");
        }
        if self.move_ticks == 0 || self.attack_ticks == 0 || self.respawn_ticks == 0 {
            return fail("move_ticks, attack_ticks and respawn_ticks must be positive");
        }
        if self.aggro_range > LEASH {
            return fail("aggro_range is longer than the leash");
        }
        Ok(Kind {
            id,
            level: self.level,
            zone,
            hp: self.hp,
            atk: self.atk,
            def: self.def,
            aggro_range: self.aggro_range,
            attack_range: self.attack_range,
            move_ticks: self.move_ticks,
            attack_ticks: self.attack_ticks,
            count: self.count,
            group: self.group,
            respawn_ticks: self.respawn_ticks,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_grow_with_level() {
        let data = GameData::load();
        let [sword, mage] = &data.jobs[..] else {
            panic!("직업은 둘이다");
        };
        let raw: serde_json::Value = serde_json::from_str(JOBS_JSON).unwrap();
        for (job, row) in [sword, mage]
            .into_iter()
            .zip(raw["jobs"].as_array().unwrap())
        {
            for level in [1, 15, 30] {
                let expected = |key: &str| {
                    let at = |i: usize| (row[key][i].as_f64().unwrap() * 10.0).round() as u32;
                    ((at(0) + at(1) * u32::from(level)) / 10) as u16
                };
                let stats = job.stats(level);
                assert_eq!(stats.max_hp, expected("hp"));
                assert_eq!(stats.max_mp, expected("mp"));
                assert_eq!(stats.atk, expected("atk"));
                assert_eq!(stats.def, expected("def"));
            }
        }
    }

    #[test]
    fn floor_ignores_float_noise() {
        assert_eq!(floor(2.2 * 15.0), 33);
        assert_eq!(floor(1.1 * 1.1 * 100.0), 121);
        assert_eq!(floor(32.99), 32);
    }

    #[test]
    fn bad_data_is_refused_at_start() {
        let broken = |file: &str, from: &str, to: &str| {
            assert!(file.contains(from), "{from}");
            file.replacen(from, to, 1)
        };
        let jobs =
            |from, to| GameData::parse(&broken(JOBS_JSON, from, to), SKILLS_JSON, MONSTERS_JSON);
        let skills =
            |from, to| GameData::parse(JOBS_JSON, &broken(SKILLS_JSON, from, to), MONSTERS_JSON);
        let monsters =
            |from, to| GameData::parse(JOBS_JSON, SKILLS_JSON, &broken(MONSTERS_JSON, from, to));
        for (result, why) in [
            (jobs("\"id\": 0", "\"id\": 7"), "count up from 0"),
            (jobs("\"range\": 1", "\"range\": 0"), "range"),
            (skills("\"slot\": 1", "\"slot\": 0"), "each slot"),
            (
                skills("\"cooldown_ms\": 4000", "\"cooldown_ms\": 900000"),
                "remembers",
            ),
            (skills("\"power\": 2.2", "\"power\": 0"), "exactly one"),
            (skills("\"heal\": 0.25", "\"heal\": 2.5"), "must not exceed"),
            (monsters("\"zone\": 1", "\"zone\": 0"), "zone"),
            (
                monsters("\"aggro_range\": 0", "\"aggro_range\": 40"),
                "leash",
            ),
            (monsters("\"group\": 1", "\"group\": 0"), "group"),
            (monsters("\"count\": ", "\"count\": 99999"), "more than"),
            (
                monsters("\"monsters\": [", "\"monsters\": [{},"),
                "missing field",
            ),
        ] {
            let error = result.err().expect(why);
            assert!(error.contains(why), "{error}");
        }
    }
}
