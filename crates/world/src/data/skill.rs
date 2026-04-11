use protocol::status;
use serde::Deserialize;

use super::weapon::{FocusRules, LONGEST_REACH};
use super::{Check, ensure, read};
use crate::player::WEAPON_KINDS;

/// 필살기와 이동 스킬을 뺀, 무기마다 가진 스킬 수. 필살기의 `order`이기도 하다.
const PER_WEAPON: u8 = 8;
/// 이동 스킬의 `order`.
const MOVE_ORDER: u8 = PER_WEAPON + 1;
/// 필살기와 이동 스킬은 있던 번호가 바뀌지 않게 이 번호 뒤에 무기마다 하나씩 차례로 덧붙였다.
const COMMON: u8 = WEAPON_KINDS * PER_WEAPON;
/// 줄이거나 막는 비율과, 공격력과 보호막은 아무리 세져도 이만큼까지다. 공격력 은혜에 끝이 없어
/// 묶지 않으면 보호막이 최대 체력을 넘는다.
const MAX_RATIO: f64 = 0.75;
/// 나머지 효과의 끝. 세기를 `u8` 백분율로 알리므로 더 세지면 알리는 값과 어긋난다.
const MAX_VALUE: f64 = 2.55;

pub(crate) struct Skill {
    pub id: u8,
    /// 이 스킬을 쓰는 무기의 종류.
    pub weapon: u8,
    pub unlock: Unlock,
    pub mp: u16,
    pub cooldown_ms: u32,
    pub target: Target,
    /// 대상까지의 거리. `Target::Me`면 0.
    pub range: u8,
    pub shape: Shape,
    /// 피해를 되풀이하는 횟수. `power`가 0이면 0.
    pub hits: u8,
    pub power: f64,
    pub effects: Vec<Effect>,
    /// 쓰면 내 체력이 최대 체력의 이만큼으로 떨어진다.
    pub hp_left: Option<f64>,
    /// 이 시간 동안 1초마다 다시 때린다.
    pub lasts_ms: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unlock {
    Base,
    /// 이 레벨이 되면.
    Level(u8),
    /// 그 무기의 전념이 이만큼 쌓이면.
    Focus(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Target {
    Enemy,
    #[serde(rename = "self")]
    Me,
    /// 고른 사람, 없으면 가까이 있는 가장 다친 사람.
    Ally,
}

/// 닿는 범위. 숫자는 칸 수.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Single,
    /// 바라보는 쪽 반원.
    Arc(u8),
    /// 바라보는 쪽 직선.
    Line(u8),
    /// `Target::Enemy`면 대상, `Target::Me`면 나를 가운데로.
    Circle(u8),
    /// 대상 옆으로 뛰어든 뒤 때린다.
    Dash,
    /// 쓴 사람의 화면 전체.
    Screen,
    /// 바라보는 쪽으로 이만큼 간다. 걸을 수 없는 칸 앞에서 멈춘다.
    Step(u8),
    /// 바라보는 쪽을 본 채 뒤로 이만큼 물러난다.
    Backstep(u8),
}

impl Shape {
    /// 때리거나 돕지 않고 쓴 사람을 옮기기만 하는 모양인지.
    pub fn moves(self) -> bool {
        matches!(self, Self::Step(_) | Self::Backstep(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub(crate) struct Effect {
    pub kind: EffectKind,
    pub to: To,
    /// 세기. 전념과 무기를 곱하기 전의 값.
    pub value: f64,
    /// 곧바로 끝나는 효과는 0.
    pub ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum To {
    /// 스킬이 닿은 대상.
    Target,
    #[serde(rename = "self")]
    Me,
    /// 범위 안의 모든 사람(나 포함).
    Allies,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EffectKind {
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
    /// 나를 따라다니며 1초마다 때리는 독의 비. 표에는 효과가 아니라 `lasts_ms`로 적는다.
    #[serde(skip_deserializing)]
    Rain,
}

impl EffectKind {
    /// `protocol::status`의 번호. 곧바로 끝나는 효과는 상태로 남지 않아 `None`.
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
            Self::Rain => status::RAIN,
            Self::Heal | Self::Mana | Self::Lifesteal => return None,
        })
    }

    /// 몬스터에게 거는 해로운 효과인지. 나머지는 모두 사람에게 이롭다.
    pub fn harms(self) -> bool {
        use EffectKind::*;
        matches!(
            self,
            AtkDown | DefDown | Slow | Root | Stun | Freeze | Burn | Bleed | Poison | Taunt
        )
    }

    /// 1초마다 체력을 깎는 것.
    pub fn is_over_time(self) -> bool {
        matches!(self, Self::Burn | Self::Bleed | Self::Poison)
    }

    /// 배율을 곱한 세기를 이 효과가 허락하는 데까지 낮춘다.
    pub fn capped(self, value: f64) -> f64 {
        use EffectKind::*;
        match self {
            AtkUp | AtkDown | DefDown | Shield | Reduce | Reflect | Slow | Haste | Lifesteal => {
                value.min(MAX_RATIO)
            }
            _ => value.min(MAX_VALUE),
        }
    }

    /// 걸리거나 안 걸리거나 둘 중 하나라 세기가 없는 것.
    fn has_no_strength(self) -> bool {
        matches!(self, Self::Root | Self::Stun | Self::Freeze | Self::Taunt)
    }
}

#[derive(Deserialize)]
struct File {
    /// 숫자 키 1~9와 `Z`에 차례로 놓을 `order`. 브라우저만 쓴다.
    key_order: Vec<u8>,
    skills: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    id: u8,
    weapon: u8,
    order: u8,
    unlock: String,
    mp: u16,
    cooldown_ms: u32,
    target: Target,
    range: u8,
    shape: ShapeName,
    size: u8,
    hits: u8,
    power: f64,
    effects: Vec<Effect>,
    hp_left: Option<f64>,
    lasts_ms: Option<u32>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ShapeName {
    Single,
    Arc,
    Line,
    Circle,
    Dash,
    Screen,
    Step,
    Backstep,
}

pub(super) fn parse(text: &str, focus: &FocusRules) -> Result<Vec<Skill>, String> {
    let file: File = read("skills", text)?;
    let mut keys = file.key_order;
    keys.sort_unstable();
    ensure(
        keys.into_iter().eq(0..=MOVE_ORDER),
        "skills: key_order must name every order once",
    )?;
    ensure(
        file.skills.len() == usize::from(COMMON + 2 * WEAPON_KINDS),
        "skills: every weapon needs eight skills, an ultimate and a move",
    )?;
    let rows = file.skills.into_iter().zip(0..);
    rows.map(|(row, index)| row.check(index, focus)).collect()
}

impl Row {
    fn check(self, index: u8, focus: &FocusRules) -> Result<Skill, String> {
        let check = Check {
            what: "skill",
            id: self.id,
        };
        let (weapon, order) = match index.checked_sub(COMMON) {
            None => (index / PER_WEAPON + 1, index % PER_WEAPON),
            Some(added) => (added % WEAPON_KINDS + 1, PER_WEAPON + added / WEAPON_KINDS),
        };
        check.ensure(
            (self.id, self.weapon, self.order) == (index + 1, weapon, order),
            "id, weapon and order must count up together",
        )?;
        // 열리는 때는 순서로 정해져 있다: 처음 둘, 레벨 셋, 전념 셋, 전념을 다 채우면 필살기.
        // 이동 스킬은 처음부터 열려 있다.
        let (name, unlock) = match self.order {
            0 | 1 | MOVE_ORDER => ("base".to_owned(), Unlock::Base),
            n @ 2..=4 => (
                format!("level{}", n - 1),
                Unlock::Level((n - 1) * focus.levels_per_band),
            ),
            PER_WEAPON => (format!("focus{}", focus.max), Unlock::Focus(focus.max)),
            n => (format!("focus{}", n - 4), Unlock::Focus(n - 4)),
        };
        check.ensure(self.unlock == name, "unlock does not match order")?;
        check.remembered(self.cooldown_ms)?;
        check.ensure(
            (self.range > 0) == (self.target != Target::Me),
            "range must be positive unless the target is self",
        )?;
        check.ensure(
            self.range.max(self.size) <= LONGEST_REACH,
            "range and size must stay within sight",
        )?;
        let shape = match self.shape {
            ShapeName::Single => Shape::Single,
            ShapeName::Arc => Shape::Arc(self.size),
            ShapeName::Line => Shape::Line(self.size),
            ShapeName::Circle => Shape::Circle(self.size),
            ShapeName::Dash => Shape::Dash,
            ShapeName::Screen => Shape::Screen,
            ShapeName::Step => Shape::Step(self.size),
            ShapeName::Backstep => Shape::Backstep(self.size),
        };
        check.ensure(
            (self.size > 0) != matches!(shape, Shape::Single | Shape::Dash | Shape::Screen),
            "size does not fit the shape",
        )?;
        check.ensure(
            shape.moves() == (self.order == MOVE_ORDER),
            "only the move skill steps",
        )?;
        check.ensure(
            !shape.moves() || (self.target == Target::Me && self.power == 0.0),
            "a step moves the caster and hurts nobody",
        )?;
        check.ensure(
            self.target == Target::Enemy
                || !matches!(shape, Shape::Dash | Shape::Arc(_) | Shape::Line(_)),
            "dash, arc and line need an enemy",
        )?;
        check.ensure(
            self.target == Target::Me || shape != Shape::Screen,
            "screen surrounds only the caster",
        )?;
        check.ensure(
            self.power >= 0.0 && (self.power > 0.0) == (self.hits > 0),
            "hits and power go together",
        )?;
        check.ensure(
            self.power > 0.0 || !self.effects.is_empty() || shape.moves(),
            "needs power, effects or a step",
        )?;
        check.ensure(
            self.power == 0.0 || self.target != Target::Ally,
            "allies cannot be hurt",
        )?;
        for effect in &self.effects {
            effect.check(&check, self.target, self.power)?;
        }
        let skill = Skill {
            id: self.id,
            weapon: self.weapon,
            unlock,
            mp: self.mp,
            cooldown_ms: self.cooldown_ms,
            target: self.target,
            range: self.range,
            shape,
            hits: self.hits,
            power: self.power,
            effects: self.effects,
            hp_left: self.hp_left,
            lasts_ms: self.lasts_ms,
        };
        skill.check_price_and_length(&check)?;
        Ok(skill)
    }
}

impl Skill {
    fn check_price_and_length(&self, check: &Check<'_>) -> Result<(), String> {
        check.ensure(
            self.hp_left.is_none_or(|left| 0.0 < left && left < 1.0),
            "hp_left must be between 0 and 1",
        )?;
        check.ensure(
            self.hp_left.is_none() || (self.target == Target::Me && self.power > 0.0),
            "hp_left needs power and self",
        )?;
        // 상태의 남은 시간으로도 보내므로 u16을 넘지 않아야 한다.
        check.ensure(
            self.lasts_ms
                .is_none_or(|ms| ms > 0 && ms.is_multiple_of(1000) && ms <= u32::from(u16::MAX)),
            "lasts_ms must be whole seconds that fit in u16",
        )?;
        check.ensure(
            self.lasts_ms.is_none() || self.shape == Shape::Screen,
            "only a screen can last",
        )
    }
}

impl Effect {
    fn check(&self, check: &Check<'_>, target: Target, power: f64) -> Result<(), String> {
        let Self {
            kind,
            to,
            value,
            ms,
        } = *self;
        check.ensure(
            match kind.has_no_strength() {
                true => value == 0.0,
                false => value > 0.0 && value <= 1.0,
            },
            "effect value must be between 0 and 1, or 0 when it has no strength",
        )?;
        check.ensure(
            (ms > 0) == kind.status().is_some() && ms <= u32::from(u16::MAX),
            "effect ms must fit in u16, or be 0 for instant effects",
        )?;
        let hits_people = to != To::Target || target == Target::Ally;
        check.ensure(kind.harms() != hits_people, "effect goes to the wrong side")?;
        check.ensure(
            kind != EffectKind::Lifesteal || (power > 0.0 && to == To::Me),
            "lifesteal needs power and goes to self",
        )
    }
}
