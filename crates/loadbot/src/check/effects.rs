//! 한 사람이나 몬스터에게 걸려 있다고 들은 효과들.

use std::ops::RangeInclusive;

use protocol::status::*;

use crate::rules::{MAX_PERCENT, Put, Rules, Skill, TICK_MS, ceil, floor, is_capped};

/// `Status` 하나.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heard {
    pub status: u8,
    pub value: u8,
    pub ms: u16,
    pub src: u16,
}

/// 스킬마다 다른 효과의 배율.
type Strength<'a> = &'a dyn Fn(&Skill) -> f64;

/// 효과가 걸린 까닭을 찾을 때 볼 것.
pub struct Reasons<'a> {
    /// 이 프레임에서 본 스킬들.
    pub casts: &'a [(u16, u8)],
    /// 건 사람이 보이지 않아 스킬도 보지 못했을 수 있는지.
    pub hidden: bool,
    /// 막 보이게 된 대상이라 전부터 걸려 있던 것인지.
    pub entered: bool,
    /// 보스에게 걸렸는지. 어떤 효과는 걸리지 않거나 약해진다.
    pub on_boss: bool,
    /// 나와 내가 건 효과의 배율. 스킬마다 다르다.
    pub mine: Option<(u16, Strength<'a>)>,
}

#[derive(Debug, Clone, Copy)]
struct Lasting {
    status: u8,
    value: u8,
    src: u16,
    from: u32,
    /// 이 틱이 되면 끝난다.
    until: u32,
    /// 시간이 다 되기 전에 풀렸다고 들었는지.
    lifted: bool,
}

/// 끝난 것도 다음에 같은 효과가 걸릴 때까지 남겨 둔다. 늦게 온 데이터그램을 그때의 상태로 판정한다.
#[derive(Debug, Clone, Default)]
pub struct Effects(Vec<Lasting>);

impl Effects {
    /// 들은 대로 적고, 스킬로 설명되지 않으면 `false`.
    pub fn hear(&mut self, tick: u32, heard: Heard, why: &Reasons<'_>, rules: &Rules) -> bool {
        let old = self.0.iter().position(|e| e.status == heard.status);
        let running = old
            .map(|at| self.0[at])
            .filter(|effect| tick < effect.until);
        if heard.ms == 0 {
            let Some(at) = old else {
                return false;
            };
            let effect = &mut self.0[at];
            // 틱 사이에 건 사람이 나가면 다음 프레임에 풀린다. 마침 저절로 끝나는 틱일 수 있다.
            let ok = !effect.lifted && tick <= effect.until;
            effect.until = effect.until.min(tick);
            effect.lifted = true;
            return ok;
        }

        let until = tick + u32::from(heard.ms) / TICK_MS;
        let fits = rules.longest(heard.status).is_some_and(|longest| {
            let ms = u32::from(heard.ms);
            let put = Put {
                status: heard.status,
                value: heard.value,
                ms,
                on_boss: why.on_boss,
            };
            let from_skill = |&(src, skill): &(u16, u8)| {
                rules.skill(skill).is_some_and(|skill| {
                    let strengths = match why.mine {
                        Some((me, strength)) if src == me => {
                            let strength = strength(skill);
                            strength..=strength
                        }
                        _ => rules.strengths(skill),
                    };
                    src == heard.src && put.comes_from(skill, &strengths)
                })
            };
            // 이미 걸린 것과 세기가 같으면 먼저 건 사람의 이름으로 시간만 늘어난다.
            let extended = running
                .is_some_and(|e| (e.src, e.value) == (heard.src, heard.value) && until > e.until);
            ms <= longest
                && ms.is_multiple_of(TICK_MS)
                && (heard.value <= MAX_PERCENT || !is_capped(heard.status))
                && (why.entered || why.hidden || extended || why.casts.iter().any(from_skill))
        });
        let new = Lasting {
            status: heard.status,
            value: heard.value,
            src: heard.src,
            from: running.map_or(tick, |effect| effect.from),
            until,
            lifted: false,
        };
        match old {
            Some(at) => self.0[at] = new,
            None => self.0.push(new),
        }
        fits
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// `tick`에 걸려 있는 효과의 세기(%).
    pub fn value(&self, status: u8, tick: u32) -> Option<u8> {
        let found = self.0.iter().find(|effect| effect.status == status)?;
        (found.from <= tick && tick < found.until).then_some(found.value)
    }

    pub fn has(&self, status: u8, tick: u32) -> bool {
        self.value(status, tick).is_some()
    }

    /// 화상, 출혈, 독은 끝나는 틱에도 마지막으로 한 번 깎는다.
    pub fn hurts_over_time(&self, tick: u32) -> bool {
        let hurts = |e: &Lasting| matches!(e.status, BURN | BLEED | POISON);
        self.0
            .iter()
            .any(|e| hurts(e) && e.from < tick && tick <= e.until)
    }

    /// 기절하거나 얼어서 아무것도 못 하는지. 막 걸린 틱은 순서를 알 수 없어 뺀다.
    pub fn is_helpless(&self, tick: u32) -> bool {
        self.holds(tick, |status| matches!(status, STUN | FREEZE))
    }

    /// 걸을 수 없는지. 막 걸린 틱은 뺀다.
    pub fn is_rooted(&self, tick: u32) -> bool {
        self.holds(tick, |status| matches!(status, STUN | FREEZE | ROOT))
    }

    fn holds(&self, tick: u32, wanted: impl Fn(u8) -> bool) -> bool {
        self.0
            .iter()
            .any(|e| wanted(e.status) && e.from < tick && tick < e.until)
    }

    /// `up`만큼 높이고 `down`만큼 낮춘 능력치. 비율은 반올림해서 오므로 정확한 값이 아니라 범위다.
    pub fn scaled(&self, base: u16, up: u8, down: u8, tick: u32) -> RangeInclusive<u16> {
        let ratio = |status, off: f64| match self.value(status, tick) {
            Some(percent) => (f64::from(percent) + off) / 100.0,
            None => 0.0,
        };
        let at = |off: f64| {
            let sum = (1.0 + ratio(up, off) - ratio(down, -off)).max(0.0);
            floor(f64::from(base) * sum).min(u16::MAX.into()) as u16
        };
        at(-0.5)..=at(0.5)
    }

    /// 기본 공격 사이의 가장 짧은 간격.
    pub fn attack_ticks(&self, ticks: u32, tick: u32) -> u32 {
        let haste = self
            .value(HASTE, tick)
            .map_or(0.0, |percent| (f64::from(percent) + 0.5) / 100.0);
        ceil(f64::from(ticks) * (1.0 - haste))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::tests::RULES;

    const KNOWN: Reasons<'static> = Reasons {
        casts: &[],
        hidden: false,
        entered: false,
        on_boss: false,
        mine: None,
    };

    fn heard(status: u8, value: u8, ms: u16) -> Heard {
        Heard {
            status,
            value,
            ms,
            src: 7,
        }
    }

    fn cast(skill: u8, effects: &mut Effects, tick: u32, heard: Heard) -> bool {
        let casts = [(7, skill)];
        let why = Reasons {
            casts: &casts,
            ..KNOWN
        };
        effects.hear(tick, heard, &why, &RULES)
    }

    #[test]
    fn a_status_needs_a_skill_that_lasts_that_long() {
        let mut on = Effects::default();
        let bash = |ms| heard(STUN, 0, ms);
        assert!(cast(25, &mut on, 10, bash(1000)));
        assert!(!cast(25, &mut on, 40, bash(1500)), "큰 방패 치기는 1초");
        assert!(!cast(33, &mut on, 60, bash(1000)), "기절시키는 스킬이 아님");
        let mut far = Effects::default();
        let hidden = Reasons {
            hidden: true,
            ..KNOWN
        };
        assert!(far.hear(10, bash(1000), &hidden, &RULES));
        assert!(
            !far.hear(40, bash(1100), &hidden, &RULES),
            "가장 긴 것도 1초"
        );
        assert!(
            !far.hear(40, heard(18, 0, 100), &hidden, &RULES),
            "없는 효과"
        );
        assert!(!cast(22, &mut on, 90, heard(HASTE, 76, 8000)), "75%까지");
    }

    #[test]
    fn effects_end_on_time() {
        let mut on = Effects::default();
        assert!(cast(22, &mut on, 10, heard(HASTE, 30, 8000)));
        assert_eq!(on.value(HASTE, 89), Some(30));
        assert_eq!(on.value(HASTE, 90), None);
        assert_eq!((on.attack_ticks(10, 50), on.attack_ticks(10, 90)), (7, 10));
    }

    #[test]
    fn only_a_running_effect_can_be_lifted_early() {
        let mut on = Effects::default();
        assert!(!cast(25, &mut on, 5, heard(STUN, 0, 0)));
        assert!(cast(25, &mut on, 10, heard(STUN, 0, 1000)));
        assert!(on.is_helpless(15));
        assert!(cast(25, &mut on, 15, heard(STUN, 0, 0)));
        assert!(!on.is_helpless(16));
        assert!(!cast(25, &mut on, 30, heard(STUN, 0, 0)), "이미 끝났다");
    }

    #[test]
    fn an_effect_can_be_lifted_once_on_the_very_tick_it_ends() {
        let lift = |on: &mut Effects, tick| on.hear(tick, heard(TAUNT, 0, 0), &KNOWN, &RULES);
        for (tick, ok) in [(69, true), (70, true), (71, false)] {
            let mut on = Effects::default();
            assert!(cast(26, &mut on, 10, heard(TAUNT, 0, 6000)));
            assert_eq!(lift(&mut on, tick), ok, "{tick}");
            assert!(!lift(&mut on, tick), "두 번 풀리지 않는다");
        }
    }

    #[test]
    fn the_same_strength_only_lasts_longer() {
        let mut on = Effects::default();
        assert!(cast(57, &mut on, 10, heard(ATK_UP, 24, 15_000)));
        // 다른 사람이 보이지 않는 곳에서 이어 주면 처음 건 사람의 이름으로 온다.
        assert!(on.hear(50, heard(ATK_UP, 24, 15_000), &KNOWN, &RULES));
        assert!(!on.hear(50, heard(ATK_UP, 30, 15_000), &KNOWN, &RULES));
    }

    #[test]
    fn abilities_are_scaled_within_the_rounding_of_the_percentage() {
        let mut on = Effects::default();
        assert_eq!(on.scaled(100, ATK_UP, ATK_DOWN, 10), 100..=100);
        cast(57, &mut on, 10, heard(ATK_UP, 24, 15_000));
        assert_eq!(on.scaled(100, ATK_UP, ATK_DOWN, 10), 123..=124);
        assert_eq!(on.scaled(100, ATK_UP, ATK_DOWN, 160), 100..=100);
    }
}
