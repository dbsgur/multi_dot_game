//! 스킬로 때린 것이 까닭이 있는지. 내가 때린 것과 남이 때린 것을 같은 규칙으로 본다.

use std::collections::HashMap;

use protocol::{ServerMsg, hit_kind, status};

use super::effects::Effects;
use crate::map::Pos;
use crate::rules::{Aim, Rules, Shape, Skill, is_on_screen};

/// `SkillFx` 하나.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cast {
    pub src: u16,
    pub skill: u8,
    /// 고른 대상의 자리. 나에게 쓰는 것이면 쓴 사람의 자리고, 고른 대상 없이 적에게 쓴 것이면
    /// 바라보는 쪽으로 사거리만큼 앞이다.
    pub on: Pos,
}

impl Cast {
    /// `id`가 뛰어든 것인지.
    pub fn leaps(&self, id: u16, rules: &Rules) -> bool {
        let skill = rules.skill(self.skill);
        self.src == id && skill.is_some_and(|skill| skill.shape == Shape::Dash)
    }

    /// `id`가 쓴 이동 스킬인지.
    pub fn moves(&self, id: u16, rules: &Rules) -> bool {
        self.src == id && rules.skill(self.skill).is_some_and(Skill::moves)
    }

    /// `id`가 이동 스킬로 `to`까지 간 것인지. 쓴 자리에서 곧게, 스킬이 정한 칸 수 안이다.
    pub fn strides(&self, id: u16, to: Pos, rules: &Rules) -> bool {
        let skill = rules.skill(self.skill);
        self.src == id && skill.is_some_and(|skill| skill.strides(self.on, to))
    }
}

/// 프레임 하나에서 누가 누구를 때렸는지. 온 순서와 상관없이 미리 센다.
#[derive(Debug, Default)]
pub struct Strikes {
    /// 기본 공격과 내려치기의 (때린 쪽, 맞은 쪽). 이것만 되돌려줄 수 있다.
    plain: Vec<(u16, u16)>,
    /// 지금까지 읽은 스킬 피해의 (때린 쪽, 맞은 쪽)마다 횟수. 필살기 하나가 수십 마리를 때린다.
    landed: HashMap<(u16, u16), usize>,
    /// 이 프레임에 쓰러진 대상. 스킬이 닿기 전에 쓰러졌을 수 있다.
    slain: Vec<u16>,
    /// 이 프레임에 맞아야 하는 (때린 쪽, 맞을 쪽)과, 이미 맞지 않은 것으로 드러난 것.
    due: Vec<(u16, u16)>,
    missed: Vec<(u16, u16)>,
    /// 스킬 하나로만 맞은 (때린 쪽, 맞은 쪽)이 맞아야 하는 횟수.
    owed: HashMap<(u16, u16), usize>,
}

/// 스킬로 때린 사람이 이 프레임에 한 일과 그의 자리.
pub struct Striker<'a> {
    pub id: u16,
    pub at: Pos,
    /// 이 틱에 비가 내렸다면 서 있던 자리. 비가 먼저 때리고 뛰어들지만, `Teleport`가 `Hit`보다
    /// 앞에 온다.
    pub rained_at: Pos,
    pub effects: &'a Effects,
    pub casts: &'a [Cast],
    /// 이 프레임에 피해를 되돌려주는 효과가 걸리거나 풀렸는지.
    pub may_reflect: bool,
    /// 맞은 쪽의 자리가 이만큼 다를 수 있다.
    pub slack: u8,
    /// 때린 사람의 자리도 이만큼 다를 수 있다.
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
        let slain = msgs.iter().filter_map(|msg| match msg {
            ServerMsg::Death { id } => Some(*id),
            _ => None,
        });
        Self {
            plain: plain.collect(),
            slain: slain.collect(),
            ..Self::default()
        }
    }

    /// `src`가 스킬로 `dst`를 한 번 더 때렸다. 이 프레임에 몇 번째인지 돌려준다.
    pub fn land(&mut self, src: u16, dst: u16) -> usize {
        let times = self.landed.entry((src, dst)).or_default();
        *times += 1;
        *times
    }

    /// `src`가 `dst`를 `sources`로 때렸다. 까닭이 스킬 하나뿐이면 그 횟수를 다 채워야 한다.
    /// 여러 번 때리는 스킬은 대상이 도중에 쓰러져도 남은 횟수만큼 알린다.
    pub fn owe(&mut self, src: u16, dst: u16, sources: &Sources<'_>) {
        match sources.skills[..] {
            [skill] if !sources.rain && sources.returned == 0 => {
                self.owed.insert((src, dst), skill.hits.into());
            }
            _ => _ = self.owed.remove(&(src, dst)),
        }
    }

    /// 횟수를 채우지 못한 (때린 쪽, 맞은 쪽, 맞은 횟수, 맞아야 하는 횟수). 더 맞은 것은 맞을 때 잡는다.
    pub fn short(&self) -> impl Iterator<Item = (u16, u16, usize, usize)> {
        self.owed.iter().filter_map(|(&(src, dst), &owed)| {
            let landed = self.landed.get(&(src, dst)).copied().unwrap_or(0);
            (landed < owed).then_some((src, dst, landed, owed))
        })
    }

    /// `src`가 스킬로 누구든 때렸는지.
    pub fn has_landed(&self, src: u16) -> bool {
        self.landed.keys().any(|&(striker, _)| striker == src)
    }

    /// 이 프레임에 `src`의 스킬이나 비가 `foes`를 모두 때려야 한다.
    pub fn expect(&mut self, src: u16, foes: impl Iterator<Item = u16>) {
        self.due.extend(foes.map(|foe| (src, foe)));
    }

    /// 프레임이 오지 않은 틱에 `src`의 비가 `foes`를 때리지 않았다.
    pub fn miss(&mut self, src: u16, foes: impl Iterator<Item = u16>) {
        self.missed.extend(foes.map(|foe| (src, foe)));
    }

    /// 맞아야 하는데 맞지 않은 (때린 쪽, 맞을 쪽).
    pub fn missed(&self) -> impl Iterator<Item = (u16, u16)> {
        let spared =
            |hit: &&(u16, u16)| !self.landed.contains_key(hit) && !self.slain.contains(&hit.1);
        self.due.iter().filter(spared).chain(&self.missed).copied()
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
            let (from, slack) = match (skill.aim, skill.shape) {
                // 앞쪽을 때리는 것만 쓴 사람의 자리에 달렸다. 나머지는 때린 곳이 함께 온다.
                (Aim::Enemy, Shape::Arc | Shape::Line) => (by.at, by.slack + by.stepped),
                _ => (cast.on, by.slack),
            };
            let reaches = at.is_none_or(|at| skill.reaches(from, cast.on, at, slack));
            (skill.power > 0.0 && reaches).then_some(skill)
        });
        let seen = |at| is_on_screen(by.rained_at, at, by.slack + by.stepped);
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
