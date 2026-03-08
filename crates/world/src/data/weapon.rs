use serde::Deserialize;

use super::{Check, ensure, read, ticks};
use crate::growth::MAX_LEVEL;
use crate::player::WEAPON_KINDS;

/// 모든 무기에 함께 적용되는 값과 무기 9종.
pub(crate) struct Weapons {
    pub base: Base,
    pub swap_ms: u32,
    /// 스킬을 쓴 뒤 다른 스킬과 기본 공격이 모두 쉬는 틱 수.
    pub skill_rest_ticks: u32,
    /// 오브와 염주가 효과의 배율에 더하는, 무기 공격력 1마다의 값.
    pub support_per_atk: f64,
    pub focus: FocusRules,
    kinds: Vec<Weapon>,
}

/// 레벨로 정해지는 능력치. 모두 `[기본, 레벨당]`.
#[derive(Deserialize)]
pub(crate) struct Base {
    pub hp: [f64; 2],
    pub mp: [f64; 2],
    pub atk: [f64; 2],
    pub def: [f64; 2],
}

#[derive(Deserialize)]
pub(crate) struct FocusRules {
    /// 첫 구간이 시작되는 레벨.
    pub first_level: u8,
    /// 구간이 시작되고 이 시간 안에 싸운 것은 세지 않는다.
    pub grace_ms: u32,
    pub levels_per_band: u8,
    /// 한 삶의 구간 수.
    pub bands: u8,
    /// 여러 삶을 합쳐 무기 하나에 쌓을 수 있는 전념. 다 채우면 필살기가 열린다.
    pub max: u8,
    /// 전념 하나마다 스킬이 세지는 비율.
    pub power_per_band: f64,
}

pub(crate) struct Weapon {
    pub id: u8,
    pub range: u8,
    pub attack_ticks: u32,
    /// 능력치마다의 배율.
    pub hp: f64,
    pub mp: f64,
    pub atk: f64,
    pub def: f64,
    /// 버프와 치유가 무기 공격력을 따라 세지는지.
    pub supports: bool,
}

#[derive(Deserialize)]
struct File {
    base: Base,
    swap_cooldown_ms: u32,
    skill_rest_ms: u32,
    support_per_atk: f64,
    focus: FocusRules,
    weapons: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    id: u8,
    key: String,
    range: u8,
    attack_ticks: u32,
    hp: f64,
    mp: f64,
    atk: f64,
    def: f64,
}

/// 버프와 치유로 돕는 무기: 오브와 염주.
const SUPPORTERS: [&str; 2] = ["orb", "beads"];
/// 이보다 먼 대상은 화면 밖일 수 있다. 근처를 찾는 표도 이만큼까지만 확실히 살핀다.
pub(super) const LONGEST_REACH: u8 = 15;

impl Weapons {
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        let file: File = read("weapons", text)?;
        let focus = &file.focus;
        ensure(
            focus.levels_per_band > 0
                && (1..focus.levels_per_band).contains(&focus.first_level)
                && u16::from(focus.bands) * u16::from(focus.levels_per_band)
                    == u16::from(MAX_LEVEL),
            "weapons: focus bands must cover every level up to the last",
        )?;
        ensure(
            focus.bands <= focus.max,
            "weapons: focus max must hold every band of one life",
        )?;
        ensure(
            file.swap_cooldown_ms > 0 && file.skill_rest_ms > 0,
            "weapons: swap_cooldown_ms and skill_rest_ms must be positive",
        )?;
        ensure(
            focus.power_per_band >= 0.0 && file.support_per_atk >= 0.0,
            "weapons: power_per_band and support_per_atk must not be negative",
        )?;
        ensure(
            file.weapons.len() == usize::from(WEAPON_KINDS),
            "weapons: there must be nine kinds",
        )?;
        let kinds = file
            .weapons
            .into_iter()
            .zip(1..)
            .map(|(row, id)| row.check(id, &file.base))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            base: file.base,
            swap_ms: file.swap_cooldown_ms,
            skill_rest_ticks: ticks(file.skill_rest_ms),
            support_per_atk: file.support_per_atk,
            focus: file.focus,
            kinds,
        })
    }

    /// `kind`는 1~9.
    pub fn kind(&self, kind: u8) -> &Weapon {
        &self.kinds[usize::from(kind) - 1]
    }
}

impl Row {
    fn check(self, id: u8, base: &Base) -> Result<Weapon, String> {
        let check = Check {
            what: "weapon",
            id: self.id,
        };
        check.ensure(self.id == id, "ids must count up from 1")?;
        check.ensure(
            (1..=LONGEST_REACH).contains(&self.range) && self.attack_ticks > 0,
            "range and attack_ticks must be positive, and range within sight",
        )?;
        for ([start, per_level], scale) in [
            (base.hp, self.hp),
            (base.mp, self.mp),
            (base.atk, self.atk),
            (base.def, self.def),
        ] {
            let at = |level: u8| (start + per_level * f64::from(level)) * scale;
            check.ensure(
                per_level >= 0.0 && at(1) >= 0.0 && at(MAX_LEVEL) <= f64::from(u16::MAX / 4),
                "stats must fit in u16 with room for gear and buffs",
            )?;
        }
        check.ensure(
            (base.hp[0] + base.hp[1]) * self.hp >= 1.0,
            "hp must be positive",
        )?;
        Ok(Weapon {
            id,
            range: self.range,
            attack_ticks: self.attack_ticks,
            hp: self.hp,
            mp: self.mp,
            atk: self.atk,
            def: self.def,
            supports: SUPPORTERS.contains(&self.key.as_str()),
        })
    }
}
