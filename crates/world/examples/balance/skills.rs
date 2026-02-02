//! 스킬을 고르는 눈. 스킬마다 지금 쓰면 얻는 것을 "준 피해" 단위로 어림한다.

use world::{Pos, TICKS_PER_SEC, Zone, zone_at};

use crate::bot::{Bot, Friend};
use crate::common::Monster;
use crate::common::rules::{Effect, EffectKind, Kind, Shape, Skill, Target};

/// 무기 번호.
pub const ORB: u8 = 8;
pub const BEADS: u8 = 9;

/// 지켜 낸 체력 1이 준 피해 몇과 같은지. 잃은 체력은 쉬면서 채워야 해서 더 비싸다.
const HP_WORTH: f64 = 3.0;
/// 버프가 걸려 있는 동안 실제로 싸우는 시간의 비율.
const BUSY: f64 = 0.7;
/// 보스의 체력은 사람 수에 따라 달라서 그냥 아주 많다고 본다.
const ENDLESS: f64 = 1e6;

impl Bot<'_> {
    /// 전념으로 세진 배율.
    pub fn scale(&self) -> f64 {
        1.0 + self.rules.power_per_focus * f64::from(self.focus())
    }

    /// 효과에 곱하는 배율. 오브와 염주는 공격력만큼 더 세다.
    pub fn effect_scale(&self) -> f64 {
        match self.weapon.id {
            ORB | BEADS => self.scale() + self.rules.support_per_atk * self.weapon_atk(),
            _ => self.scale(),
        }
    }

    /// 지금 쓸 수 없거나 쓸모가 없으면 0 이하.
    pub fn gain(&self, skill: &Skill, target: Option<u16>, friends: &[Friend]) -> f64 {
        let chosen = target.and_then(|id| self.me.monsters.get(&id));
        let hostile = skill.power > 0.0 || skill.target == Target::Enemy;
        if hostile && self.in_town() {
            return 0.0;
        }
        if skill.target == Target::Enemy
            && chosen.is_none_or(|m| m.at.distance(self.me.at) > skill.range)
        {
            return 0.0;
        }
        let me = self.as_friend();
        let foes = self.foes(skill, chosen);
        let mut dealt = 0.0;
        for foe in &foes {
            let kind = self.rules.kind(foe.kind);
            let blow = blow(me.atk * skill.power * self.scale(), kind) * f64::from(skill.hits);
            dealt += match skill.power > 0.0 {
                true => blow.min(hp_left(foe, kind)),
                false => 0.0,
            };
        }
        let effects = skill.effects.iter();
        let extra: f64 = effects
            .map(|effect| self.effect_gain(skill, effect, dealt, chosen, &foes, friends))
            .sum();

        // 쉬는 동안 못 하는 기본 공격과, 모자랄 때의 마력값을 뺀다.
        let in_reach = chosen.filter(|m| m.at.distance(self.me.at) <= self.weapon.range);
        let missed = in_reach.map_or(0.0, |foe| {
            0.7 * blow(me.atk, self.rules.kind(foe.kind)) / me.every
        });
        let price = match self.mp_ratio() < 0.3 {
            true => f64::from(skill.mp) * me.atk / 10.0,
            false => 0.0,
        };
        dealt + extra - missed - price
    }

    fn effect_gain(
        &self,
        skill: &Skill,
        effect: &Effect,
        dealt: f64,
        chosen: Option<&Monster>,
        foes: &[&Monster],
        friends: &[Friend],
    ) -> f64 {
        use EffectKind::*;
        let value = effect.value * self.effect_scale();
        let secs = f64::from(effect.ms) / 1000.0;
        let near = |radius: u8| friends.iter().filter(move |f| self.is_near(f, radius));
        let status = effect.kind.status().unwrap_or(0);
        let soon = self.now + TICKS_PER_SEC;
        let is_on_me = self
            .me
            .effects
            .get(&status)
            .is_some_and(|&until| until > soon);
        let fresh = foes
            .iter()
            .filter(|foe| foe.effects.get(&status).is_none_or(|&until| until <= soon));
        // 함께 이 상대를 때리는 사람들의 초당 피해.
        let strength = |kind: &Kind| -> f64 {
            let all = friends.iter().filter(|f| f.hp > 0.0);
            all.map(|f| 1.5 * blow(f.atk, kind) / f.every).sum()
        };
        let pain: f64 = friends.iter().map(|f| f.pain).sum();
        match effect.kind {
            Heal | Mana => {
                let (radius, only_one) = match skill.target {
                    Target::Ally => (skill.range, true),
                    _ => (skill.size, false),
                };
                let filled = |f: &Friend| {
                    let (now, max) = match effect.kind {
                        Heal => (f.hp, f.max_hp),
                        _ => (f.mp, f.max_mp),
                    };
                    let (missing, amount) = (max - now, max * value);
                    // 급하면 넘치더라도 채운다.
                    let urgent = now < max * 0.35;
                    match missing >= amount * 0.7 || urgent {
                        true if now <= 0.0 => 0.0,
                        true => missing.min(amount) * if urgent { 3.0 } else { 1.0 },
                        false => 0.0,
                    }
                };
                let all = near(radius).map(filled);
                HP_WORTH
                    * match only_one {
                        true => all.fold(0.0, f64::max),
                        false => all.sum(),
                    }
            }
            Regen => match is_on_me {
                true => 0.0,
                false => {
                    let kept =
                        |f: &Friend| (f.max_hp - f.hp + f.pain * secs).min(f.max_hp * value * secs);
                    HP_WORTH * near(skill.size).map(kept).sum::<f64>()
                }
            },
            Lifesteal => {
                let missing = f64::from(self.me.stats.max_hp - self.me.stats.hp);
                HP_WORTH * missing.min(dealt * value)
            }
            AtkUp | Haste if chosen.is_some() && !is_on_me => {
                let kind = self.rules.kind(chosen.unwrap().kind);
                let more = |f: &Friend| match effect.kind {
                    AtkUp => 1.5 * f.atk * value / f.every,
                    _ => blow(f.atk, kind) / f.every * value / (1.0 - value.min(0.75)),
                };
                BUSY * secs * near(skill.size).map(more).sum::<f64>()
            }
            DefUp | Reduce | Shield | Reflect if chosen.is_some() && !is_on_me => {
                let kind = self.rules.kind(chosen.unwrap().kind);
                let kept = |f: &Friend| {
                    let bite = (f64::from(kind.atk) - f.def).max(1.0);
                    let coming = f.pain * secs;
                    match effect.kind {
                        DefUp => HP_WORTH * coming * (f.def * value / bite).min(1.0),
                        Reduce => HP_WORTH * coming * value.min(0.75),
                        Shield => HP_WORTH * coming.min(f.max_hp * value),
                        _ => coming * value.min(0.75),
                    }
                };
                near(skill.size).map(kept).sum()
            }
            Burn | Bleed | Poison => fresh
                .map(|foe| {
                    let kind = self.rules.kind(foe.kind);
                    let left = (hp_left(foe, kind) - dealt).max(0.0);
                    let lasts = secs.min(left / strength(kind).max(1.0));
                    f64::from(self.me.stats.atk) * value * lasts
                })
                .sum(),
            DefDown => fresh
                .map(|foe| {
                    let kind = self.rules.kind(foe.kind);
                    let lasts = secs.min(hp_left(foe, kind) / strength(kind).max(1.0));
                    let hits: f64 = friends.iter().map(|f| 1.3 / f.every).sum();
                    f64::from(kind.def) * value.min(0.75) * hits * lasts
                })
                .sum(),
            AtkDown => {
                let weaker = |foe: &&&Monster| {
                    let kind = self.rules.kind(foe.kind);
                    let lasts = secs.min(hp_left(foe, kind) / strength(kind).max(1.0));
                    let def = friends.iter().map(|f| f.def).fold(0.0, f64::max);
                    let atk = f64::from(kind.atk);
                    let share = (atk * value.min(0.75) / (atk - def).max(1.0)).min(1.0);
                    HP_WORTH * pain / foes.len() as f64 * share * lasts
                };
                fresh.map(|foe| weaker(&foe)).sum()
            }
            Stun | Freeze | Root => {
                let stoppable = foes.iter().any(|foe| foe.kind != self.rules.boss.id);
                if stoppable { pain * secs } else { 0.0 }
            }
            // 붙잡는 일은 함께하는 사람이 있을 때만 쓸모가 있다.
            Taunt if friends.len() > 1 => 1000.0 * fresh.count() as f64,
            _ => 0.0,
        }
    }

    fn is_near(&self, friend: &Friend, radius: u8) -> bool {
        friend.hp > 0.0 && friend.at.distance(self.me.at) <= radius
    }

    fn foes<'m>(&'m self, skill: &Skill, chosen: Option<&'m Monster>) -> Vec<&'m Monster> {
        let here = self.me.at;
        let around = |center: Pos, size: u8| {
            let all = self.me.monsters.values();
            all.filter(move |m| m.at.distance(center) <= size && zone_at(m.at) != Zone::Town)
        };
        match (skill.shape, skill.target, chosen) {
            (Shape::Circle, Target::Enemy, Some(foe)) => around(foe.at, skill.size).collect(),
            (Shape::Circle, Target::Me, _) => around(here, skill.size).collect(),
            (Shape::Arc | Shape::Line, _, Some(foe)) => {
                let is_line = skill.shape == Shape::Line;
                around(here, skill.size)
                    .filter(|m| std::ptr::eq(*m, foe) || ahead(here, foe.at, m.at, is_line))
                    .collect()
            }
            (_, Target::Enemy, Some(foe)) => vec![foe],
            _ => Vec::new(),
        }
    }
}

/// `here`에서 `front` 쪽을 볼 때 `at`이 앞에 있는지. 직선이면 바로 앞줄만이다.
fn ahead(here: Pos, front: Pos, at: Pos, is_line: bool) -> bool {
    let off = |to: Pos| {
        let axis = |to: u8, from: u8| i32::from(to) - i32::from(from);
        (axis(to.x, here.x), axis(to.y, here.y))
    };
    let ((fx, fy), (x, y)) = (off(front), off(at));
    let (forward, aside) = match fx.abs() >= fy.abs() {
        true => (x * fx.signum(), y),
        false => (y * fy.signum(), x),
    };
    forward >= 0 && (aside == 0 || !is_line)
}

/// 한 대의 피해.
pub fn blow(atk: f64, kind: &Kind) -> f64 {
    (atk - f64::from(kind.def)).max(1.0)
}

fn hp_left(monster: &Monster, kind: &Kind) -> f64 {
    match kind.hp {
        0 => ENDLESS,
        hp => f64::from(hp) * f64::from(monster.hp_pct) / 100.0,
    }
}
