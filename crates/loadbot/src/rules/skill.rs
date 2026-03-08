//! 스킬과 그 효과.

use std::ops::RangeInclusive;

use protocol::status;
use serde::Deserialize;

use super::{Rules, ticks};

pub const MAX_PERCENT: u8 = 75;
/// 오브와 염주. 효과가 무기의 공격력만큼 더 세진다.
const SUPPORTERS: [u8; 2] = [8, 9];

#[derive(Deserialize)]
pub struct Skill {
    pub id: u8,
    pub weapon: u8,
    unlock: Unlock,
    pub mp: u16,
    pub cooldown_ms: u32,
    #[serde(rename = "target")]
    pub aim: Aim,
    pub range: u8,
    pub shape: Shape,
    pub size: u8,
    pub power: f64,
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aim {
    Enemy,
    #[serde(rename = "self")]
    Myself,
    Ally,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Single,
    Arc,
    Line,
    Circle,
    Dash,
    Screen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unlock {
    Base,
    Level1,
    Level2,
    Level3,
    Focus1,
    Focus2,
    Focus3,
    Focus6,
}

#[derive(Deserialize)]
pub struct Effect {
    pub kind: EffectKind,
    pub to: To,
    value: f64,
    pub ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum To {
    Target,
    #[serde(rename = "self")]
    Myself,
    Allies,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    AtkUp,
    DefUp,
    AtkDown,
    DefDown,
    Haste,
    Slow,
    Root,
    Stun,
    Freeze,
    Burn,
    Bleed,
    Poison,
    Taunt,
    Reduce,
    Shield,
    Reflect,
    Regen,
    Heal,
    Mana,
    Lifesteal,
}

impl EffectKind {
    /// `Status`에 담기는 번호. 곧바로 끝나는 효과면 `None`.
    pub fn status(self) -> Option<u8> {
        Some(match self {
            Self::AtkUp => status::ATK_UP,
            Self::DefUp => status::DEF_UP,
            Self::AtkDown => status::ATK_DOWN,
            Self::DefDown => status::DEF_DOWN,
            Self::Haste => status::HASTE,
            Self::Slow => status::SLOW,
            Self::Root => status::ROOT,
            Self::Stun => status::STUN,
            Self::Freeze => status::FREEZE,
            Self::Burn => status::BURN,
            Self::Bleed => status::BLEED,
            Self::Poison => status::POISON,
            Self::Taunt => status::TAUNT,
            Self::Reduce => status::REDUCE,
            Self::Shield => status::SHIELD,
            Self::Reflect => status::REFLECT,
            Self::Regen => status::REGEN,
            Self::Heal | Self::Mana | Self::Lifesteal => return None,
        })
    }
}

impl Skill {
    pub fn has(&self, kind: EffectKind) -> bool {
        self.effects.iter().any(|effect| effect.kind == kind)
    }

    /// 몬스터에게 쓰는 것인지. 마을에서는 쓸 수 없거나 아무 일도 없다.
    pub fn is_hostile(&self) -> bool {
        let on_target = |effect: &Effect| effect.to == To::Target;
        self.power > 0.0
            || self.aim == Aim::Enemy
            || self.aim == Aim::Myself && self.effects.iter().all(on_target)
    }
}

/// 누군가에게 걸린 효과 하나.
#[derive(Debug, Clone, Copy)]
pub struct Put {
    pub status: u8,
    /// 백분율.
    pub value: u8,
    pub ms: u32,
    pub on_boss: bool,
}

impl Rules {
    pub fn skill(&self, id: u8) -> Option<&Skill> {
        self.skills.iter().find(|skill| skill.id == id)
    }

    /// `weapon`을 든 `level`인 사람에게 열려 있는 스킬. `counts`는 무기마다 쌓인 전념.
    pub fn open_skills(&self, weapon: u8, level: u8, counts: &[u8]) -> Vec<&Skill> {
        let focus = counts.get(usize::from(weapon) - 1);
        let mine = self.skills.iter().filter(|skill| skill.weapon == weapon);
        mine.filter(|skill| self.is_open(skill, level, focus))
            .collect()
    }

    /// `focus`는 스킬의 무기에 쌓인 전념이고, 모르면 `None`이다. 모르면 막지 않는다.
    pub fn is_open(&self, skill: &Skill, level: u8, focus: Option<&u8>) -> bool {
        let per_band = self.weapons.focus.levels_per_band;
        let reached = |bands: u8| level >= bands * per_band;
        let focused = |needed: u8| focus.is_none_or(|&count| count >= needed);
        match skill.unlock {
            Unlock::Base => true,
            Unlock::Level1 => reached(1),
            Unlock::Level2 => reached(2),
            Unlock::Level3 => reached(3),
            Unlock::Focus1 => focused(1),
            Unlock::Focus2 => focused(2),
            Unlock::Focus3 => focused(3),
            Unlock::Focus6 => focused(6),
        }
    }

    /// `status`를 거는 효과 가운데 가장 긴 시간(ms). 거는 스킬이 없으면 `None`.
    pub fn longest(&self, status: u8) -> Option<u32> {
        let effects = self.skills.iter().flat_map(|skill| &skill.effects);
        let same = effects.filter(|effect| effect.kind.status() == Some(status));
        same.map(|effect| effect.ms).max()
    }

    /// 효과의 세기에 곱하는 배율. `focus`는 스킬의 무기에 쌓인 전념, `atk`는 손에 든 무기의 공격력.
    pub fn strength(&self, skill: &Skill, focus: u8, atk: u16) -> f64 {
        let rules = &self.weapons;
        let support = match SUPPORTERS.contains(&skill.weapon) {
            true => rules.support_per_atk * f64::from(atk),
            false => 0.0,
        };
        1.0 + rules.focus.power_per_band * f64::from(focus) + support
    }

    /// 남이 쓴 스킬이라 전념과 강화를 모를 때 `strength`가 있을 수 있는 범위.
    pub fn strengths(&self, skill: &Skill) -> RangeInclusive<f64> {
        let most = self.strength(skill, self.weapons.focus.bands, self.best_atk(skill.weapon));
        1.0..=most
    }
}

impl Put {
    /// `skill`이 `strengths`배의 세기로 걸 수 있는 효과인지.
    pub fn comes_from(&self, skill: &Skill, strengths: &RangeInclusive<f64>) -> bool {
        // 보스는 멈추지 않고, 절반만 느려진다.
        let weaken = match (self.on_boss, self.status) {
            (true, status::STUN | status::FREEZE | status::ROOT) => return false,
            (true, status::SLOW) => 0.5,
            _ => 1.0,
        };
        let most = match is_capped(self.status) {
            true => f64::from(MAX_PERCENT),
            false => f64::from(u8::MAX),
        };
        let percent = |value: f64| ((value * 100.0).min(most) * weaken).round() as u8;
        skill.effects.iter().any(|effect| {
            let values =
                percent(effect.value * strengths.start())..=percent(effect.value * strengths.end());
            effect.kind.status() == Some(self.status)
                && ticks(effect.ms) == ticks(self.ms)
                && values.contains(&self.value)
        })
    }
}

/// 아무리 세도 [`MAX_PERCENT`]까지인 효과.
pub fn is_capped(status: u8) -> bool {
    use status::*;
    matches!(
        status,
        REDUCE | REFLECT | SLOW | HASTE | ATK_DOWN | DEF_DOWN
    )
}

#[cfg(test)]
mod tests {
    use super::super::tests::RULES;
    use super::*;

    fn open(weapon: u8, level: u8, counts: [u8; 9]) -> Vec<u8> {
        let skills = RULES.open_skills(weapon, level, &counts);
        skills.iter().map(|skill| skill.id).collect()
    }

    #[test]
    fn skills_open_by_level_for_all_and_by_focus_for_one_weapon() {
        let mut counts = [0; 9];
        assert_eq!(open(1, 9, counts), [1, 2]);
        assert_eq!(open(1, 10, counts), [1, 2, 3]);
        assert_eq!(open(1, 30, counts), [1, 2, 3, 4, 5]);
        counts[1] = 2;
        assert_eq!(open(2, 20, counts), [9, 10, 11, 12, 14, 15]);
        assert_eq!(open(1, 20, counts), [1, 2, 3, 4]);
        // 넷째와 다섯째 전념은 스킬을 열지 않고, 여섯째는 필살기를 연다.
        for (count, last) in [(3, 8), (5, 8), (6, 73)] {
            counts[0] = count;
            assert_eq!(open(1, 1, counts).last(), Some(&last), "전념 {count}");
        }
    }

    #[test]
    fn taunts_and_blows_are_for_monsters_and_blessings_are_not() {
        let hostile = |id| RULES.skill(id).unwrap().is_hostile();
        assert!([1, 3, 26, 58, 66, 72].into_iter().all(hostile));
        assert!(![7, 29, 57, 62, 65, 67].into_iter().any(hostile));
    }

    #[test]
    fn a_status_lasts_as_long_and_is_as_strong_as_the_skill_says() {
        let puts = |id, strength, status, value, ms| {
            let put = |on_boss| {
                let put = Put {
                    status,
                    value,
                    ms,
                    on_boss,
                };
                put.comes_from(RULES.skill(id).unwrap(), &(strength..=strength))
            };
            (put(false), put(true))
        };
        assert_eq!(puts(25, 1.0, status::STUN, 0, 1000), (true, false));
        assert_eq!(puts(25, 1.0, status::STUN, 0, 2000), (false, false));
        assert_eq!(puts(25, 1.0, status::ROOT, 0, 1000), (false, false));
        assert_eq!(puts(63, 1.0, status::SLOW, 60, 5000), (true, false));
        assert_eq!(puts(63, 1.0, status::SLOW, 30, 5000), (false, true));
        assert_eq!(
            puts(63, 2.0, status::SLOW, 75, 5000),
            (true, false),
            "75%까지만"
        );
        assert_eq!(RULES.longest(status::FREEZE), Some(2000));

        // 전념 3에 공격력 40짜리 오브의 고양은 37%.
        let uplift = RULES.skill(57).unwrap();
        let strength = RULES.strength(uplift, 3, 40);
        assert_eq!(puts(57, strength, status::ATK_UP, 37, 15_000), (true, true));
        assert!(!puts(57, strength, status::ATK_UP, 36, 15_000).0);
        assert!(RULES.strengths(uplift).contains(&strength));
        assert_eq!(RULES.strength(RULES.skill(7).unwrap(), 2, 40), 1.3);
    }
}
