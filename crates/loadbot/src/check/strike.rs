//! 스킬로 때린 것이 까닭이 있는지. 내가 때린 것과 남이 때린 것을 같은 규칙으로 본다.

use std::collections::HashMap;

use protocol::{ServerMsg, hit_kind, status};

use super::effects::Effects;
use crate::map::Pos;
use crate::rules::{Aim, Rules, Skill, is_on_screen};

/// `SkillFx` 하나.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cast {
    pub src: u16,
    pub skill: u8,
    /// 고른 대상의 자리. 나에게 쓰는 것이면 쓴 사람의 자리다.
    pub on: Pos,
}

/// 프레임 하나에서 누가 누구를 때렸는지. 온 순서와 상관없이 미리 센다.
#[derive(Debug, Default)]
pub struct Strikes {
    /// 기본 공격과 내려치기의 (때린 쪽, 맞은 쪽). 이것만 되돌려줄 수 있다.
    plain: Vec<(u16, u16)>,
    /// 지금까지 읽은 스킬 피해의 (때린 쪽, 맞은 쪽)마다 횟수. 필살기 하나가 수십 마리를 때린다.
    landed: HashMap<(u16, u16), usize>,
}

/// 스킬로 때린 사람이 이 프레임에 한 일과 그의 자리.
pub struct Striker<'a> {
    pub id: u16,
    pub at: Pos,
    pub effects: &'a Effects,
    pub casts: &'a [Cast],
    /// 이 프레임에 피해를 되돌려주는 효과가 걸리거나 풀렸는지.
    pub may_reflect: bool,
    /// 맞은 쪽의 자리가 이만큼 다를 수 있다.
    pub slack: u8,
    /// 때린 사람도 이 틱에 이만큼 걸었을 수 있다.
    pub stepped: u8,
}

/// 스킬 피해 하나가 나올 수 있는 까닭.
#[derive(Default)]
pub struct Sources<'a> {
    /// 이 프레임에 쓴, 거기까지 닿는 스킬.
    pub skills: Vec<&'a Skill>,
    /// 내리고 있는 독의 비.
    pub rain: bool,
    /// 되돌려줄 수 있는 횟수.
    pub returned: usize,
}

impl Strikes {
    pub fn new(msgs: &[ServerMsg]) -> Self {
        let plain = msgs.iter().filter_map(|msg| match *msg {
            ServerMsg::Hit {
                src,
                dst,
                kind: hit_kind::NORMAL | hit_kind::BLOCKED,
                ..
            } => Some((src, dst)),
            _ => None,
        });
        Self {
            plain: plain.collect(),
            landed: HashMap::new(),
        }
    }

    /// `src`가 스킬로 `dst`를 한 번 더 때렸다. 이 프레임에 몇 번째인지 돌려준다.
    pub fn land(&mut self, src: u16, dst: u16) -> usize {
        let times = self.landed.entry((src, dst)).or_default();
        *times += 1;
        *times
    }

    /// `src`가 스킬로 누구든 때렸는지.
    pub fn has_landed(&self, src: u16) -> bool {
        self.landed.keys().any(|&(striker, _)| striker == src)
    }

    /// `by`가 스킬로 `dst`를 때릴 수 있는 까닭. `at`은 `dst`의 자리이고, 모르면 어디든 닿는다고 본다.
    pub fn sources<'a>(
        &self,
        tick: u32,
        by: &Striker<'_>,
        dst: u16,
        at: Option<Pos>,
        rules: &'a Rules,
    ) -> Sources<'a> {
        let mine = by.casts.iter().filter(|cast| cast.src == by.id);
        let skills = mine.filter_map(|cast| {
            let skill = rules.skill(cast.skill)?;
            // 자기에게 쓰는 스킬은 어디서 썼는지가 함께 온다.
            let (from, slack) = match skill.aim {
                Aim::Myself => (cast.on, by.slack),
                Aim::Enemy | Aim::Ally => (by.at, by.slack + by.stepped),
            };
            let reaches = at.is_none_or(|at| skill.reaches(from, cast.on, at, slack));
            (skill.power > 0.0 && reaches).then_some(skill)
        });
        let seen = |at| is_on_screen(by.at, at, by.slack + by.stepped);
        let reflects = by.may_reflect || by.effects.has(status::REFLECT, tick);
        let struck = self.plain.iter().filter(|&&hit| hit == (dst, by.id));
        Sources {
            skills: skills.collect(),
            rain: by.effects.rains(tick) && at.is_none_or(seen),
            returned: if reflects { struck.count() } else { 0 },
        }
    }
}

impl Sources<'_> {
    /// 한 프레임에 같은 대상을 많아야 이만큼 때린다.
    pub fn most(&self) -> usize {
        let hits = self.skills.iter().map(|skill| usize::from(skill.hits));
        hits.sum::<usize>() + usize::from(self.rain) + self.returned
    }
}
