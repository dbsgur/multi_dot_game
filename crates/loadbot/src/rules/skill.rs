//! 스킬과 그 효과.

use std::ops::RangeInclusive;

use protocol::status;
use serde::Deserialize;

use super::{Rules, floor, ticks};

pub const MAX_PERCENT: u8 = 75;
/// 오브와 염주. 효과가 무기의 공격력만큼 더 세진다.
const SUPPORTERS: [u8; 2] = [8, 9];
/// 독의 비는 이만큼(틱)마다 때린다.
pub const RAIN_TICKS: u32 = 10;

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
    #[serde(default = "once")]
    pub hits: u8,
    /// 쓰면 체력이 최대 체력의 이만큼으로 떨어진다.
    #[serde(default)]
    pub hp_left: Option<f64>,
    /// 쓴 뒤 이만큼 1초마다 다시 때린다.
    #[serde(default)]
    pub lasts_ms: Option<u32>,
    pub effects: Vec<Effect>,
}

fn once() -> u8 {
    1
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
    /// 바라보는 쪽으로 `size`칸까지 간다.
    Step,
    /// 바라보는 쪽을 본 채 뒤로 `size`칸까지 물러난다.
    Backstep,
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

    /// 전념을 끝까지 쌓아야 열리는 것인지.
    pub fn is_ultimate(&self) -> bool {
        self.unlock == Unlock::Focus6
    }

    /// 때리거나 돕지 않고 쓴 사람을 옮기기만 하는 이동 스킬인지.
    pub fn moves(&self) -> bool {
        matches!(self.shape, Shape::Step | Shape::Backstep)
    }

    /// 몬스터에게 쓰는 것인지. 마을에서는 쓸 수 없거나 아무 일도 없다.
    pub fn is_hostile(&self) -> bool {
        let on_target = |effect: &Effect| effect.to == To::Target;
        self.power > 0.0
            || self.aim == Aim::Enemy
            || self.aim == Aim::Myself && !self.moves() && self.effects.iter().all(on_target)
    }

    /// 받아들여졌으면 적어도 하나는 맞는지. 맞을 것이 없으면 거절되는 스킬이다.
    /// 적에게 쓰는 것은 맞힐 것이 없어도 바라보는 쪽으로 쓸 수 있다.
    pub fn always_strikes(&self) -> bool {
        self.power > 0.0 && self.shape == Shape::Screen
    }

    /// 대상을 골랐든 바라보는 쪽으로 썼든, `SkillFx`의 자리에 서 있는 것은 맞는 스킬인지.
    pub fn strikes_its_spot(&self) -> bool {
        self.power > 0.0 && self.aim == Aim::Enemy
    }

    /// `SkillFx`의 자리만 알면 누가 맞는지 정해지는, 여럿을 때리는 스킬인지. 나머지는 어느 쪽을
    /// 보고 썼는지에 달렸다.
    pub fn strikes_around(&self) -> bool {
        self.power > 0.0 && matches!(self.shape, Shape::Circle | Shape::Screen)
    }

    /// `atk`로 `strength`배 세게 때릴 때, 방어력을 빼기 전의 힘.
    pub fn blow(&self, atk: u32, strength: f64) -> u32 {
        floor(f64::from(atk) * self.power * strength)
    }
}

/// 방어력을 빼기 전의 힘과 방어력이 이 범위일 때 깎을 수 있는 체력.
pub fn wounds(powers: &RangeInclusive<u32>, defs: &RangeInclusive<u16>) -> RangeInclusive<u32> {
    let wound = |power: u32, def: u16| power.saturating_sub(def.into()).max(1);
    wound(*powers.start(), *defs.end())..=wound(*powers.end(), *defs.start())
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
        let focus = counts.get(usize::from(weapon) - 1).copied().unwrap_or(0);
        let mine = self.skills.iter().filter(|skill| skill.weapon == weapon);
        mine.filter(|skill| self.is_open(skill, level, focus))
            .collect()
    }

    /// `focus`는 스킬의 무기에 쌓인 전념.
    pub fn is_open(&self, skill: &Skill, level: u8, focus: u8) -> bool {
        let per_band = self.weapons.focus.levels_per_band;
        let reached = |bands: u8| level >= bands * per_band;
        let focused = |needed: u8| focus >= needed;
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

    /// `status`를 거는 스킬 가운데 가장 긴 시간(ms). 거는 스킬이 없으면 `None`.
    pub fn longest(&self, status: u8) -> Option<u32> {
        let lasts = |skill: &Skill| skill.lasts(status);
        self.skills.iter().filter_map(lasts).max()
    }

    /// 스킬의 세기에 곱하는 배율. `focus`는 스킬의 무기에 쌓인 전념.
    pub fn focused(&self, focus: u8) -> f64 {
        1.0 + self.weapons.focus.power_per_band * f64::from(focus)
    }

    /// 효과의 세기에 곱하는 배율. 오브와 염주에는 손에 든 무기의 공격력 `atk`를
    /// 은혜를 고른 횟수 `times`만큼 키워 더한다.
    pub fn strength(&self, skill: &Skill, focus: u8, atk: u32, times: u16) -> f64 {
        let support = match SUPPORTERS.contains(&skill.weapon) {
            true => {
                let atk = f64::from(atk) * f64::from(self.empowered(times)) / 100.0;
                self.weapons.support_per_atk * atk
            }
            false => 0.0,
        };
        self.focused(focus) + support
    }

    /// 남이 쓴 스킬이라 전념과 강화, 은혜를 모를 때 `strength`가 있을 수 있는 범위.
    /// 은혜 하나는 많아야 환생한 횟수만큼이다.
    pub fn strengths(&self, skill: &Skill, rebirths: u16) -> RangeInclusive<f64> {
        let (focus, atk) = (
            self.most_focus(rebirths),
            self.best_atk(skill.weapon, rebirths),
        );
        1.0..=self.strength(skill, focus, atk, rebirths)
    }

    /// 무기 하나에 쌓을 수 있는 가장 많은 전념. 한 번도 환생하지 않았으면 한 삶의 몫까지다.
    pub fn most_focus(&self, rebirths: u16) -> u8 {
        let rules = &self.weapons.focus;
        match rebirths {
            0 => rules.bands,
            _ => rules.max,
        }
    }
}

impl Skill {
    /// 이 스킬이 거는 `status`가 이어지는 시간(ms). 걸지 않으면 `None`.
    fn lasts(&self, status: u8) -> Option<u32> {
        if status == status::RAIN {
            return self.lasts_ms;
        }
        let mut effects = self.effects.iter();
        let same = effects.find(|effect| effect.kind.status() == Some(status));
        same.map(|effect| effect.ms)
    }
}

impl Put {
    /// `skill`이 `strengths`배의 세기로 걸 수 있는 효과인지.
    pub fn comes_from(&self, skill: &Skill, strengths: &RangeInclusive<f64>) -> bool {
        if self.status == status::RAIN {
            return skill.lasts_ms == Some(self.ms) && self.value == 0;
        }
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
        // 곱하는 차례에 따라 반올림이 갈리지 않게 한다.
        let percent =
            |value: f64, off: f64| ((value * 100.0).min(most) * weaken + off).round() as u8;
        skill.effects.iter().any(|effect| {
            let least = percent(effect.value * strengths.start(), -1e-6);
            let values = least..=percent(effect.value * strengths.end(), 1e-6);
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
        REDUCE | REFLECT | SLOW | HASTE | ATK_DOWN | DEF_DOWN | ATK_UP | SHIELD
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
        // 이동 스킬은 82번부터 무기마다 하나씩이고 처음부터 열려 있다.
        assert_eq!(open(1, 9, counts), [1, 2, 82]);
        assert_eq!(open(1, 10, counts), [1, 2, 3, 82]);
        assert_eq!(open(1, 30, counts), [1, 2, 3, 4, 5, 82]);
        counts[1] = 2;
        assert_eq!(open(2, 20, counts), [9, 10, 11, 12, 14, 15, 83]);
        assert_eq!(open(1, 20, counts), [1, 2, 3, 4, 82]);
        // 넷째와 다섯째 전념은 스킬을 열지 않고, 여섯째는 필살기를 연다.
        for (count, last) in [(3, 8), (5, 8), (6, 73)] {
            counts[0] = count;
            let fighting: Vec<_> = open(1, 1, counts);
            let mut fighting = fighting.iter().filter(|&&id| id < 82);
            assert_eq!(fighting.next_back(), Some(&last), "전념 {count}");
        }
    }

    #[test]
    fn every_weapon_moves_with_its_own_skill_and_only_the_bow_backs_away() {
        for weapon in 1..=9 {
            let skill = RULES.skill(81 + weapon).unwrap();
            assert!(skill.moves() && !skill.is_hostile() && !skill.always_strikes());
            assert!(!skill.strikes_around() && !skill.is_ultimate());
            assert_eq!((skill.weapon, skill.aim), (weapon, Aim::Myself));
            assert_eq!(skill.shape == Shape::Backstep, weapon == 7);
        }
        let sizes = (82..=90).map(|id| RULES.skill(id).unwrap().size);
        assert_eq!(sizes.collect::<Vec<_>>(), [4, 5, 3, 3, 4, 6, 4, 5, 5]);
        assert!(!(1..=81).any(|id| RULES.skill(id).unwrap().moves()));
    }

    #[test]
    fn taunts_and_blows_are_for_monsters_and_blessings_are_not() {
        let hostile = |id| RULES.skill(id).unwrap().is_hostile();
        assert!([1, 3, 26, 58, 66, 72].into_iter().all(hostile));
        assert!(![7, 29, 57, 62, 65, 67, 82, 88].into_iter().any(hostile));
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
        assert_eq!(puts(6, 1.0, status::SLOW, 40, 3000), (true, false));
        assert_eq!(puts(6, 1.0, status::SLOW, 20, 3000), (false, true));
        assert_eq!(
            puts(6, 2.0, status::SLOW, 75, 3000),
            (true, false),
            "75%까지만"
        );
        assert_eq!(RULES.longest(status::FREEZE), Some(2000));

        // 전념 3에 공격력 40짜리 오브의 고양은 37%.
        let uplift = RULES.skill(57).unwrap();
        let strength = RULES.strength(uplift, 3, 40, 0);
        assert_eq!(puts(57, strength, status::ATK_UP, 37, 15_000), (true, true));
        assert!(!puts(57, strength, status::ATK_UP, 36, 15_000).0);
        assert!(RULES.strengths(uplift, 0).contains(&strength));
        assert_eq!(RULES.strength(RULES.skill(7).unwrap(), 2, 40, 9), 1.3);
        // 독의 비는 스킬이 정한 10초이고 세기가 없다.
        assert_eq!(puts(80, 9.0, status::RAIN, 0, 10_000), (true, true));
        assert_eq!(puts(80, 1.0, status::RAIN, 1, 10_000), (false, false));
        assert_eq!(puts(79, 1.0, status::RAIN, 0, 10_000), (false, false));
        assert_eq!(RULES.longest(status::RAIN), Some(10_000));
    }

    #[test]
    fn the_power_boon_makes_an_orb_support_more_and_attack_and_shield_stop_at_75_percent() {
        // 먹구름 오브+8(공격력 50), 전념 3인 고양.
        let uplift = RULES.skill(57).unwrap();
        let percent = |times| {
            let strength = RULES.strength(uplift, 3, 50, times);
            (0.2 * strength * 1000.0).round() / 10.0
        };
        assert_eq!([0, 1, 2, 10].map(percent), [39.0, 40.0, 41.0, 49.0]);
        assert_eq!(RULES.gear(48, 8).unwrap().atk, 50);
        let shows = |skill, status, value, ms| {
            let put = Put {
                status,
                value,
                ms,
                on_boss: false,
            };
            let skill = RULES.skill(skill).unwrap();
            put.comes_from(skill, &(100.0..=100.0))
        };
        for value in [75, 76] {
            let capped = value == 75;
            assert_eq!(shows(57, status::ATK_UP, value, 15_000), capped);
            assert_eq!(shows(59, status::SHIELD, value, 8000), capped);
        }
        assert!(shows(71, status::DEF_UP, 255, 8000), "나머지는 255%까지");
        // 남의 전념은 환생해야 셋을 넘는다.
        assert_eq!([0, 1, 9].map(|n| RULES.most_focus(n)), [3, 6, 6]);
        let most = |rebirths| *RULES.strengths(uplift, rebirths).end();
        assert!(most(0) < most(1) && most(1) < most(2));
    }

    #[test]
    fn only_a_skill_refused_without_a_foe_always_strikes_something() {
        let always = |id| RULES.skill(id).unwrap().always_strikes();
        assert!([73, 77, 80].into_iter().all(always));
        // 적에게 쓰는 것은 필살기라도 맞힐 것이 없으면 바라보는 쪽으로 쓸 수 있다.
        assert!(![1, 48, 79, 3, 26, 58, 65, 81].into_iter().any(always));
        let spot = |id| RULES.skill(id).unwrap().strikes_its_spot();
        assert!([1, 2, 4, 10, 41, 48, 51, 79].into_iter().all(spot));
        assert!(![3, 26, 58, 73, 82].into_iter().any(spot));
    }

    #[test]
    fn a_skill_cast_ahead_reaches_the_tile_it_names() {
        // 바라보는 쪽으로 사거리만큼 앞에 쓰므로, 앞쪽을 때리는 모양은 사거리만큼은 뻗어야 한다.
        for skill in RULES.skills.iter().filter(|skill| skill.strikes_its_spot()) {
            let fits =
                !matches!(skill.shape, Shape::Arc | Shape::Line) || skill.size >= skill.range;
            assert!(fits, "스킬 {}", skill.id);
        }
    }

    #[test]
    fn blows_lose_the_defense_and_never_overflow() {
        let katana = RULES.skill(74).unwrap();
        assert_eq!(katana.blow(142, RULES.focused(6)), 2158);
        assert_eq!(RULES.skill(80).unwrap().blow(100, RULES.focused(6)), 380);
        assert_eq!(wounds(&(100..=120), &(5..=20)), 80..=115);
        assert_eq!(wounds(&(3..=3), &(20..=20)), 1..=1);
        assert_eq!(wounds(&(900_000..=900_000), &(20..=20)), 899_980..=899_980);
        let half = [73, 76].map(|id| RULES.skill(id).unwrap().hp_left);
        assert_eq!(half, [Some(0.1); 2]);
    }
}
