//! 어떤 몬스터를 잡으러 갈지 어림한다.

use world::TICKS_PER_SEC;

use crate::bot::Bot;
use crate::common::rules::{EffectKind, Kind, Shape};
use crate::skills::blow;

/// 자기보다 이만큼 넘게 약한 몬스터는 잡지 않는다.
const LEVEL_GAP: u8 = 8;

/// 한 마리를 잡는 데 드는 것.
#[derive(Clone, Copy)]
pub struct Cost {
    /// 잃는 체력.
    pub toll: f64,
    pub seconds: f64,
}

impl<'a> Bot<'a> {
    /// 쉬는 시간까지 더해 경험치를 가장 빨리 주는 상대. 체력을 너무 많이 잃는 상대와,
    /// 레벨이 너무 낮은 상대는 피한다. `fear`는 죽었을 때의 내 레벨과 나를 죽인 몬스터의 레벨이다.
    pub fn best_prey(&self, fear: Option<(u8, u8)>) -> &'a Kind {
        let level = self.me.stats.level;
        let max_hp = f64::from(self.me.stats.max_hp);
        let feared =
            |kind: &Kind| fear.is_some_and(|(at, killer)| at == level && kind.level >= killer);
        let rules = self.rules;
        let affordable = || {
            let all = rules.monsters.iter();
            all.filter(|&kind| self.cost_of(kind).toll <= 0.6 * max_hp && !feared(kind))
        };
        let gain = |kind: &Kind| {
            let worth = kind.level.min(level + 5);
            f64::from(5 + 3 * u16::from(worth)) / self.cost_of(kind).seconds
        };
        affordable()
            .filter(|kind| kind.level + LEVEL_GAP >= level)
            .max_by(|a, b| gain(a).total_cmp(&gain(b)))
            .or(affordable().next_back())
            .unwrap_or(&rules.monsters[0])
    }

    pub fn is_worth(&self, kind: &Kind, prey: &Kind) -> bool {
        let fitting = kind.level + LEVEL_GAP >= self.me.stats.level;
        kind.id == prey.id || (fitting && kind.level < prey.level)
    }

    pub fn cost_of(&self, kind: &Kind) -> Cost {
        let me = self.as_friend();
        let ticks = f64::from(TICKS_PER_SEC);
        let (scale, support) = (self.scale(), self.effect_scale());
        let (mut rest, mut mp, mut skills, mut healed, mut faster) = (0.0, 0.0, 0.0, 0.0, 1.0);
        for skill in self
            .rules
            .open_skills(self.weapon.id, self.me.stats.level, self.focus())
        {
            let per_sec = 1000.0 / f64::from(skill.cooldown_ms);
            let mut used = skill.power > 0.0;
            let many = !matches!(skill.shape, Shape::Single | Shape::Dash) && kind.group > 1;
            let hit = blow(me.atk * skill.power * scale, kind) * f64::from(skill.hits);
            if used {
                skills += per_sec * hit * if many { 1.4 } else { 1.0 };
            }
            for effect in &skill.effects {
                let value = effect.value * support;
                let secs = f64::from(effect.ms) / 1000.0;
                match effect.kind {
                    EffectKind::Burn | EffectKind::Bleed | EffectKind::Poison => {
                        skills += per_sec * me.atk * value * secs * 0.6;
                    }
                    EffectKind::Heal => healed += per_sec * me.max_hp * value,
                    EffectKind::Regen => healed += per_sec * me.max_hp * value * secs,
                    EffectKind::Lifesteal => healed += per_sec * hit * value,
                    EffectKind::AtkUp | EffectKind::Haste => {
                        faster += value * (secs * per_sec).min(1.0);
                    }
                    _ => continue,
                }
                used = true;
            }
            if used {
                rest += 0.7 * per_sec;
                mp += f64::from(skill.mp) * per_sec;
            }
        }
        // 마력이 모자라면 그만큼 덜 쓴다. 물약을 마시면 조금 넉넉하다.
        let supply = me.max_mp
            * if self.me.stats.potions[1] > 0 {
                0.04
            } else {
                0.03
            };
        let uses = (supply / mp.max(0.01)).min(1.0).min(0.6 / rest);
        let dps = faster * (blow(me.atk, kind) / me.every * (1.0 - uses * rest) + uses * skills);
        let fight = f64::from(kind.hp) / dps;

        // 멀리서 쏘는 무기는 다가오는 동안 맞지 않고, 느린 상대에게서는 물러나며 쏜다.
        let walk = f64::from(kind.move_ticks) / ticks;
        let exposed = match self.weapon.range {
            0..=2 => fight,
            range => {
                let slow = if kind.move_ticks > 3 { 0.6 } else { 0.9 };
                (fight - f64::from(range - 1) * walk).max(0.0) * slow
            }
        };
        // 무리는 한 마리씩 줄이는 동안 나머지에게도 맞는다.
        let together = f64::from(kind.group + 1) / 2.0;
        let hits = together * exposed * ticks / f64::from(kind.attack_ticks);
        let bite = (f64::from(kind.atk) - me.def).max(1.0);
        let toll = (hits * bite - uses * healed * fight).max(0.0);
        let recovery = me.max_hp
            * if self.me.stats.potions[0] > 0 {
                0.05
            } else {
                0.02
            };
        Cost {
            toll,
            seconds: fight + 4.0 + toll / recovery,
        }
    }
}
