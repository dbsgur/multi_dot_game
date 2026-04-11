use protocol::{ServerMsg, hit_kind, reject};

use crate::combat::{Blow, Refusal, boosted};
use crate::data::skill::{EffectKind, Shape, Skill, Target, To};
use crate::data::{floor, ticks};
use crate::effect::Casting;
use crate::events::{Audience, Who};
use crate::map::Pos;
use crate::world::World;
use crate::zone::zone_at;

mod dash;
mod rain;
mod stride;

impl World {
    /// 스킬을 받아들일 수 있는지 보고, 받아들였으면 값을 치르고 효과를 낸다.
    pub(crate) fn cast(&mut self, slot: u16, id: u8, target: u16) -> Result<(), Refusal> {
        let now = self.tick;
        let skill = self.data.skill(id).ok_or(reject::SKILL_LOCKED)?;
        let player = self.player(slot);
        if player.bag.weapon().id != skill.weapon || !player.focus.unlocks(skill, player.level) {
            return Err(reject::SKILL_LOCKED);
        }
        if player.mp < skill.mp {
            return Err(reject::NOT_ENOUGH_MP);
        }
        if skill.power > 0.0 || skill.target == Target::Enemy {
            self.check_outside_town(slot)?;
        }
        let on = match skill.target {
            Target::Enemy => Who::Monster(self.aim(slot, target, skill.range)?),
            Target::Me => Who::Player(slot),
            Target::Ally => Who::Player(self.aim_ally(slot, target, skill.range)?),
        };
        let center = self.pos_of(on);
        let landing = match skill.shape {
            Shape::Dash => Some(self.landing(slot, center).ok_or(reject::OUT_OF_RANGE)?),
            // 막혀서 한 칸도 못 가면 마력과 재사용을 버리지 않게 한다.
            shape if shape.moves() => {
                Some(self.stride_end(slot, shape).ok_or(reject::OUT_OF_RANGE)?)
            }
            _ => None,
        };
        // 헛되이 체력을 버리고 몇 분을 기다리지 않게 한다.
        let here = self.player(slot).pos;
        if skill.shape == Shape::Screen && self.monsters.hittable_on_screen(here).is_empty() {
            return Err(reject::OUT_OF_RANGE);
        }

        let rest = self.data.weapons.skill_rest_ticks;
        let player = self.player_mut(slot);
        player.mp -= skill.mp;
        let ms = player.boons.cooldown_ms(skill);
        player.cooldowns.start(skill.id, now, now + ticks(ms));
        player.cooldowns.rest(now + rest);
        player.send(&ServerMsg::Cooldown {
            skill: skill.id,
            ms,
        });
        let src = player.id;
        self.face(slot, center);
        self.events.push(
            Audience::seeing(Who::Player(slot)),
            ServerMsg::SkillFx {
                src,
                skill: skill.id,
                x: center.x,
                y: center.y,
            },
        );
        if let Some(left) = skill.hp_left {
            self.pay_with_health(slot, left);
        }
        match landing {
            Some(to) if skill.shape.moves() => self.stride_to(slot, skill.shape, to),
            Some(to) => self.leap(slot, to, Some(center)),
            None => {}
        }
        // 자리만 옮기는 것은 싸운 것이 아니다. 전념을 정하지도, 장비를 묶어 두지도 않는다.
        if !skill.shape.moves() {
            self.fought(slot);
        }
        self.apply_skill(slot, skill, on);
        Ok(())
    }

    /// 체력을 최대 체력의 `left`만큼으로 떨어뜨리고 알린다. 이미 그보다 적으면 그대로고, 죽지는 않는다.
    fn pay_with_health(&mut self, slot: u16, left: f64) {
        let player = self.player_mut(slot);
        let left = floor(f64::from(player.stats.max_hp) * left);
        let paid = player.hp.saturating_sub(left.max(1));
        if paid == 0 {
            return;
        }
        player.hp -= paid;
        let msg = ServerMsg::Hit {
            src: player.id,
            dst: player.id,
            amount: paid,
            kind: hit_kind::OVER_TIME,
            hp_pct: player.hp_pct(),
        };
        self.events.push(Audience::seeing(Who::Player(slot)), msg);
    }

    /// 치유할 사람. 사람을 골랐으면 그 사람, 아니면 사거리 안에서 체력 비율이 가장 낮은 사람.
    /// 같으면 나, 그다음 가까운 사람이다. 적을 고른 채로도 치유할 수 있다.
    fn aim_ally(&self, slot: u16, target: u16, range: u8) -> Result<u16, Refusal> {
        if let Some(chosen) = self.slot(target) {
            let ally = self.player(chosen);
            if ally.is_dead() {
                return Err(reject::NOT_FOUND);
            }
            self.check_reach(slot, ally.pos, ally.moved_at, range)?;
            return Ok(chosen);
        }
        let here = self.player(slot).pos;
        let near = self.grid.around(here).filter_map(|entry| {
            let ally = self.player(entry.slot);
            let distance = entry.pos.distance(here);
            (distance <= range && !ally.is_dead()).then_some((entry.slot, distance, ally))
        });
        let most_hurt = near.min_by(|(a, a_far, x), (b, b_far, y)| {
            // 체력 비율은 나누지 않고 엇갈려 곱해 비교한다.
            let ratio = |hp: u32, other_max: u32| u64::from(hp) * u64::from(other_max);
            ratio(x.hp, y.stats.max_hp)
                .cmp(&ratio(y.hp, x.stats.max_hp))
                .then((*a != slot, a_far, x.id).cmp(&(*b != slot, b_far, y.id)))
        });
        Ok(most_hurt.map_or(slot, |(ally, ..)| ally))
    }

    fn pos_of(&self, who: Who) -> Pos {
        match who {
            Who::Player(slot) => self.player(slot).pos,
            Who::Monster(slot) => self.monsters.all[usize::from(slot)].pos,
        }
    }

    /// 받아들인 스킬의 피해와 효과. `on`은 고른 대상이고, `Target::Me`면 쓴 사람이다.
    fn apply_skill(&mut self, slot: u16, skill: &'static Skill, on: Who) {
        let player = self.player(slot);
        let blow = Blow {
            weapon: skill.weapon,
            power: boosted(player.atk(), skill.power * player.focus.scale(skill.weapon)),
            kind: hit_kind::SKILL,
        };
        let foes = self.foes_in_reach(slot, skill, on);
        let mut dealt = 0;
        for _ in 0..skill.hits {
            for &foe in &foes {
                dealt += self.hurt_monster(slot, foe, blow);
            }
        }
        if let Some(ms) = skill.lasts_ms {
            self.call_rain(slot, blow, ms);
        }

        let scale = self.effect_scale(slot);
        for effect in &skill.effects {
            let cast = Casting {
                by: slot,
                kind: effect.kind,
                value: effect.kind.capped(effect.value * scale),
                ms: effect.ms,
                helps: skill.power == 0.0,
            };
            match (effect.to, on) {
                (_, _) if cast.kind == EffectKind::Lifesteal => {
                    self.heal(slot, slot, floor(f64::from(dealt) * cast.value));
                }
                (To::Me, _) => self.bless(slot, cast),
                (To::Allies, _) => {
                    for ally in self.allies_in_reach(skill, on) {
                        self.bless(ally, cast);
                    }
                }
                (To::Target, Who::Player(ally)) if skill.target == Target::Ally => {
                    self.bless(ally, cast);
                }
                (To::Target, _) => {
                    for &foe in &foes {
                        self.afflict(foe, cast);
                    }
                }
            }
        }
    }

    /// 스킬이 닿는 몬스터들. 바라보는 쪽은 이미 정해져 있다.
    fn foes_in_reach(&self, slot: u16, skill: &Skill, on: Who) -> Vec<u16> {
        let player = self.player(slot);
        let (here, dir) = (player.pos, player.dir);
        // 마을 안의 사람은 노릴 수 없으므로, 마을에서 한 도발은 아무 몬스터도 듣지 않는다.
        if zone_at(here).is_safe() {
            return Vec::new();
        }
        let mut foes = match skill.shape {
            Shape::Single | Shape::Dash | Shape::Step(_) | Shape::Backstep(_) => Vec::new(),
            Shape::Circle(size) => self.monsters.hittable(self.pos_of(on), size),
            Shape::Screen => self.monsters.hittable_on_screen(here),
            Shape::Arc(size) | Shape::Line(size) => {
                let is_line = matches!(skill.shape, Shape::Line(_));
                let mut near = self.monsters.hittable(here, size);
                near.retain(|&foe| {
                    let (ahead, aside) = here.seen_from(dir, self.pos_of(Who::Monster(foe)));
                    ahead >= 0 && (aside == 0 || !is_line)
                });
                near
            }
        };
        // 고른 대상은 비스듬히 있거나 방금 한 칸 벗어났어도 맞는다.
        if let Who::Monster(chosen) = on
            && !foes.contains(&chosen)
        {
            foes.push(chosen);
        }
        foes
    }

    /// 스킬이 닿는, 살아 있는 사람들(나 포함).
    fn allies_in_reach(&self, skill: &Skill, on: Who) -> Vec<u16> {
        let center = self.pos_of(on);
        let radius = match skill.shape {
            Shape::Circle(size) => size,
            _ => 0,
        };
        self.people_within(center, radius)
    }
}

#[cfg(test)]
mod tests;
