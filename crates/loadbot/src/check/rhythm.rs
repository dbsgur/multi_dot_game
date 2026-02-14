//! 한 사람의 공격 간격과 재사용 대기.

use crate::rules::{Skill, ticks};

/// 서버가 알린 공격만 보고, 언제부터 다시 공격할 수 있는지 센다.
#[derive(Debug, Default)]
pub struct Rhythm {
    struck_at: u32,
    attack_from: u32,
    cast_at: Option<u32>,
    /// 스킬마다 다시 쓸 수 있는 때.
    ready: Vec<(u8, u32)>,
}

impl Rhythm {
    /// 기본 공격이 나갔다. `every`는 다음 공격까지의 간격, `rest`는 스킬을 쓴 뒤 쉬는 틱.
    /// 너무 일렀으면 `false`.
    pub fn strike(&mut self, tick: u32, every: u32, rest: u32) -> bool {
        // 같은 틱이면 기본 공격이 먼저고 스킬이 나중이다.
        let rested = self
            .cast_at
            .is_none_or(|at| at == tick || tick >= at + rest);
        let ready = tick >= self.attack_from;
        (self.struck_at, self.attack_from) = (tick, tick + every);
        rested && ready
    }

    /// 공격 간격이 `every`로 짧아졌다. 같은 틱에 먼저 빨라지고 때렸을 수 있다.
    pub fn hasten(&mut self, tick: u32, every: u32) {
        if self.struck_at == tick {
            self.attack_from = self.attack_from.min(tick + every);
        }
    }

    /// 스킬을 썼다. 너무 일렀으면 `false`.
    pub fn cast(&mut self, tick: u32, skill: &Skill, rest: u32) -> bool {
        let rested = self.cast_at.is_none_or(|at| tick >= at + rest);
        let from = tick + ticks(skill.cooldown_ms);
        let ready = match self.ready.iter_mut().find(|(id, _)| *id == skill.id) {
            Some((_, ready_at)) => std::mem::replace(ready_at, from) <= tick,
            None => {
                self.ready.push((skill.id, from));
                true
            }
        };
        self.cast_at = Some(tick);
        rested && ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::tests::RULES;

    const REST: u32 = 7;

    #[test]
    fn attacks_keep_their_distance() {
        let mut arm = Rhythm::default();
        assert!(arm.strike(10, 11, REST));
        assert!(arm.strike(21, 11, REST));
        assert!(!arm.strike(31, 11, REST));
        assert!(arm.strike(42, 11, REST));
        arm.hasten(42, 8);
        assert!(arm.strike(50, 8, REST));
        arm.hasten(52, 4);
        assert!(!arm.strike(55, 8, REST), "때린 뒤에 빨라진 것은 다음부터다");
    }

    #[test]
    fn a_skill_waits_for_its_cooldown_and_everything_rests_after_it() {
        let skill = |id| RULES.skill(id).unwrap();
        let mut arm = Rhythm::default();
        assert!(arm.cast(10, skill(1), REST), "4초마다");
        assert!(arm.strike(10, 11, REST), "때리고 나서 스킬을 썼다");
        assert!(arm.cast(17, skill(2), REST));
        assert!(!arm.strike(23, 11, REST));
        assert!(!arm.cast(30, skill(1), REST));
        assert!(!arm.cast(33, skill(3), REST));
        assert!(arm.cast(70, skill(1), REST));
    }
}
