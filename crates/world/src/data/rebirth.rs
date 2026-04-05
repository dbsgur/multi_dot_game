use serde::Deserialize;

use super::skill::Skill;
use super::{ensure, read};
use crate::TICK_MS;

/// 은혜 없이 한 칸 걷는 데 걸리는 시간.
const STEP_MS: u16 = 300;
/// 추가 무기 칸은 5~11번뿐이다.
pub(super) const MOST_SLOTS: u8 = 7;

/// 환생하며 고르는 은혜의 세기와 끝.
#[derive(Deserialize)]
pub(crate) struct Rebirth {
    /// 무기 칸을 고를 수 있는 횟수.
    pub max_slots: u8,
    /// 재사용을 한 번 고를 때마다 주는 시간.
    pub cooldown_step_ms: u32,
    /// 재사용은 원래의 몇 %까지 주는지.
    pub cooldown_min_percent: u32,
    /// 공격력을 한 번 고를 때마다 더하는 %.
    pub atk_percent: u32,
    /// 환생할 때마다 최대 체력과 방어력에 더하는 %. 무엇을 골랐든 오른다.
    pub body_percent: u32,
    /// 환생할 때마다 최대 마력에 더하는 %. 무엇을 골랐든 오른다.
    pub mp_percent: u32,
    /// 최대 마력에 더하는 %의 끝. 회복이 최대치의 비율이라, 끝없이 오르면 마력이 마르지 않는다.
    pub mp_max_percent: u32,
    /// 이동 속도를 고른 횟수마다, 한 칸 걷는 데 걸리는 시간.
    pub step_ms: Vec<u16>,
}

impl Rebirth {
    /// `skill_rest_ticks`는 스킬을 쓴 뒤 모두가 쉬는 시간.
    pub(super) fn parse(
        text: &str,
        skills: &[Skill],
        skill_rest_ticks: u32,
    ) -> Result<Self, String> {
        let this: Self = read("rebirth", text)?;
        ensure(
            this.max_slots <= MOST_SLOTS,
            "rebirth: max_slots is more than the slots there are",
        )?;
        ensure(
            [this.cooldown_step_ms, this.atk_percent, this.body_percent]
                .iter()
                .all(|&grows| grows > 0),
            "rebirth: cooldown_step_ms, atk_percent and body_percent must be positive",
        )?;
        ensure(
            this.mp_percent > 0 && this.mp_max_percent.is_multiple_of(this.mp_percent),
            "rebirth: mp_max_percent must be reached in whole steps of mp_percent",
        )?;
        ensure(
            (1..=100).contains(&this.cooldown_min_percent),
            "rebirth: cooldown_min_percent must be between 1 and 100",
        )?;
        ensure(
            this.step_ms.first() == Some(&STEP_MS),
            "rebirth: step_ms must start at the usual step",
        )?;
        ensure(
            this.step_ms.is_sorted_by(|slow, fast| slow > fast),
            "rebirth: step_ms must keep getting shorter",
        )?;
        // 한 틱에 한 칸까지만 걷는다.
        ensure(
            this.step_ms.iter().all(|&ms| u64::from(ms) >= TICK_MS),
            "rebirth: step_ms must not be shorter than a tick",
        )?;
        for skill in skills {
            let percents = u64::from(skill.cooldown_ms) * u64::from(this.cooldown_min_percent);
            ensure(
                percents.is_multiple_of(100 * TICK_MS),
                &format!("rebirth: skill {} must wait whole ticks", skill.id),
            )?;
            ensure(
                percents / 100 > u64::from(skill_rest_ticks) * TICK_MS,
                &format!("rebirth: skill {} must outlast skill_rest_ms", skill.id),
            )?;
        }
        Ok(this)
    }

    /// 이동 속도를 고를 수 있는 횟수.
    pub fn max_speed(&self) -> u8 {
        // 1ms씩 줄어도 300에서 100까지라 u8에 들어간다.
        (self.step_ms.len() - 1) as u8
    }
}
