use protocol::{ServerMsg, hit_kind, reject, status};

use crate::combat::{ATTACK, REST_AFTER_SKILL, Refusal, boosted, skill_action};
use crate::data::{Effect, floor, ticks};
use crate::events::{Audience, Who};
use crate::map::Pos;
use crate::vitals::Guard;
use crate::world::World;

impl World {
    pub(crate) fn cast(&mut self, slot: u16, index: usize, target: u16) -> Result<(), Refusal> {
        let now = self.tick;
        let player = self.player(slot);
        let skill = self.data.jobs[usize::from(player.job)].skills[index];
        if player.level < skill.level {
            return Err(reject::SKILL_LOCKED);
        }
        if player.mp < skill.mp {
            return Err(reject::NOT_ENOUGH_MP);
        }
        let (id, atk, here) = (player.id, player.stats.atk, player.pos);
        if let Effect::Damage { .. } = skill.effect {
            self.check_outside_town(slot)?;
        }
        let center = match skill.range {
            Some(range) => {
                let monster = self.aim(slot, target, range)?;
                self.monsters.all[usize::from(monster)].pos
            }
            None => here,
        };

        let player = self.player_mut(slot);
        player.mp -= skill.mp;
        player
            .cooldowns
            .rest_until(skill_action(index), now + ticks(skill.cooldown_ms));
        player.cooldowns.rest_until(ATTACK, now + REST_AFTER_SKILL);
        player.send(&ServerMsg::Cooldown {
            slot: index as u8,
            ms: skill.cooldown_ms,
        });
        self.face(slot, center);
        self.events.push(
            Audience::seeing(Who::Player(slot)),
            ServerMsg::SkillFx {
                src: id,
                skill: skill.id,
                x: center.x,
                y: center.y,
            },
        );

        match skill.effect {
            Effect::Damage { power, freeze_ms } => {
                for monster in self.monsters.hittable(center, skill.radius) {
                    let alive =
                        self.hurt_monster(slot, monster, boosted(atk, power), hit_kind::SKILL);
                    if alive && freeze_ms > 0 {
                        self.freeze(monster, freeze_ms);
                    }
                }
            }
            Effect::Guard { def_bonus, ms } => {
                self.player_mut(slot).guard = Some(Guard {
                    until: now + ticks(u32::from(ms)),
                    bonus: def_bonus,
                });
                self.show_status(Who::Player(slot), id, status::GUARD, ms);
            }
            Effect::Heal { ratio } => self.heal_around(slot, here, skill.radius, ratio),
        }
        Ok(())
    }

    fn freeze(&mut self, slot: u16, ms: u16) {
        let until = self.tick + ticks(u32::from(ms));
        let monster = &mut self.monsters.all[usize::from(slot)];
        monster.frozen_until = monster.frozen_until.max(until);
        let id = monster.id;
        self.show_status(Who::Monster(slot), id, status::FROZEN, ms);
    }

    fn show_status(&mut self, who: Who, id: u16, status: u8, ms: u16) {
        self.events
            .push(Audience::seeing(who), ServerMsg::Status { id, status, ms });
    }

    fn heal_around(&mut self, by: u16, center: Pos, radius: u8, ratio: f64) {
        let near: Vec<u16> = self
            .grid
            .around(center)
            .filter(|entry| entry.pos.distance(center) <= radius)
            .map(|entry| entry.slot)
            .collect();
        for slot in near {
            let player = self.player_mut(slot);
            if player.is_dead() {
                continue;
            }
            let before = (player.hp, player.hp_pct());
            let max_hp = player.stats.max_hp;
            let amount = floor(f64::from(max_hp) * ratio) as u16;
            player.hp += amount.min(max_hp - player.hp);
            self.show_recovery(by, slot, before);
        }
    }
}

#[cfg(test)]
mod tests {
    use protocol::dir::RIGHT;

    use super::*;
    use crate::data::GameData;
    use crate::world::testing::{Sim, hits, refusals};

    const FOX: u8 = 7;
    const SWORD: u8 = 0;
    const MAGE: u8 = 1;

    /// (90, 90)에 선 사람과, 맞기만 하는 몬스터들.
    fn arena(job: u8, level: u8, monsters: &[(u8, u8)]) -> (Sim, u16, Vec<u16>) {
        let foxes: Vec<_> = monsters.iter().map(|&(x, y)| (FOX, x, y)).collect();
        let mut sim = Sim::with_monsters(&foxes);
        sim.hold_monsters();
        let id = sim.join_as("가", job, level, 90, 90);
        sim.advance_by(5);
        let targets = sim.world.monsters.all.iter().map(|m| m.id).collect();
        (sim, id, targets)
    }

    fn skill_of(job: u8, slot: usize) -> crate::data::Skill {
        GameData::load().jobs[usize::from(job)].skills[slot]
    }

    /// 스킬 피해.
    fn damage(sim: &mut Sim, id: u16, power: f64) -> u16 {
        let def = sim.world.data.monsters[usize::from(FOX) - 1].def;
        boosted(sim.player(id).stats.atk, power) as u16 - def
    }

    fn victims(msgs: &[ServerMsg]) -> Vec<u16> {
        let mut victims: Vec<u16> = hits(msgs).iter().map(|hit| hit.1).collect();
        victims.sort_unstable();
        victims
    }

    #[test]
    fn heavy_strike_hits_one_and_starts_the_cooldown() {
        let (mut sim, id, targets) = arena(SWORD, 20, &[(91, 90), (91, 91)]);
        let skill = skill_of(SWORD, 0);
        let mp = sim.player(id).mp;
        sim.skill(id, 0, targets[0]);
        let msgs = sim.tick(id);
        assert_eq!(
            msgs[..2],
            [
                ServerMsg::Cooldown {
                    slot: 0,
                    ms: skill.cooldown_ms
                },
                ServerMsg::SkillFx {
                    src: id,
                    skill: skill.id,
                    x: 91,
                    y: 90
                },
            ]
        );
        assert_eq!(victims(&msgs), [targets[0]]);
        let damage = damage(&mut sim, id, 2.2);
        assert_eq!(
            (hits(&msgs)[0].2, hits(&msgs)[0].3),
            (damage, hit_kind::SKILL)
        );
        assert_eq!(sim.player(id).mp, mp - skill.mp);
        assert_eq!(sim.player(id).dir, RIGHT);
    }

    #[test]
    fn every_skill_checks_level_mp_and_cooldown() {
        for job in [SWORD, MAGE] {
            for slot in 0..3u8 {
                let skill = skill_of(job, slot.into());
                if skill.level > 1 {
                    let (mut sim, id, targets) = arena(job, skill.level - 1, &[(91, 90)]);
                    sim.skill(id, slot, targets[0]);
                    assert_eq!(refusals(&sim.tick(id)), [reject::SKILL_LOCKED]);
                }

                let (mut sim, id, targets) = arena(job, skill.level, &[(91, 90)]);
                sim.player(id).mp = skill.mp - 1;
                sim.skill(id, slot, targets[0]);
                assert_eq!(refusals(&sim.tick(id)), [reject::NOT_ENOUGH_MP]);

                sim.player(id).mp = skill.mp;
                let mut used_at = Vec::new();
                for tick in 0..=ticks(skill.cooldown_ms) {
                    sim.player(id).mp = skill.mp;
                    sim.skill(id, slot, targets[0]);
                    let msgs = sim.tick(id);
                    if msgs.iter().any(|m| matches!(m, ServerMsg::Cooldown { .. })) {
                        used_at.push(tick);
                    }
                }
                assert_eq!(
                    used_at,
                    [0, ticks(skill.cooldown_ms)],
                    "직업 {job}, {slot}번"
                );
            }
        }
        let (mut sim, id, _) = arena(SWORD, 30, &[]);
        sim.skill(id, 3, 0);
        assert_eq!(refusals(&sim.tick(id)), [reject::SKILL_LOCKED]);
    }

    #[test]
    fn reconnecting_does_not_reset_a_long_cooldown() {
        let (mut sim, id, _) = arena(SWORD, 30, &[]);
        sim.skill(id, 2, 0);
        assert!(refusals(&sim.tick(id)).is_empty());
        let save = sim.leave(id);
        // 가장 긴 재사용 대기가 끝날 무렵까지 나가 있는다.
        sim.advance_by(ticks(skill_of(SWORD, 2).cooldown_ms) - 5);
        let id = sim.join(save);
        sim.skill(id, 2, 0);
        assert_eq!(refusals(&sim.tick(id)), [reject::COOLDOWN]);
    }

    #[test]
    fn a_skill_rests_the_basic_attack_for_five_ticks() {
        let (mut sim, id, targets) = arena(SWORD, 20, &[(91, 90)]);
        sim.skill(id, 0, targets[0]);
        sim.advance();
        let mut answers = Vec::new();
        for tick in 1..=6 {
            sim.attack(id, targets[0]);
            let msgs = sim.tick(id);
            answers.push((tick, refusals(&msgs).len(), hits(&msgs).len()));
        }
        assert_eq!(
            answers,
            [
                (1, 1, 0),
                (2, 1, 0),
                (3, 0, 0),
                (4, 1, 0),
                (5, 1, 1),
                (6, 1, 0)
            ],
            "3틱째 요청이 기다렸다가 5틱째에 나간다"
        );
    }

    #[test]
    fn whirl_hits_everything_next_to_me() {
        let around = [(89, 89), (90, 91), (91, 90), (92, 90)];
        let (mut sim, id, targets) = arena(SWORD, 20, &around);
        sim.skill(id, 1, 0);
        assert_eq!(victims(&sim.tick(id)), targets[..3]);
    }

    #[test]
    fn fireball_hits_around_the_target() {
        let spots = [(95, 90), (96, 91), (94, 89), (97, 90)];
        let (mut sim, id, targets) = arena(MAGE, 20, &spots);
        sim.skill(id, 0, targets[0]);
        let msgs = sim.tick(id);
        assert_eq!(victims(&msgs), targets[..3]);
        sim.advance_by(ticks(skill_of(MAGE, 0).cooldown_ms));
        sim.skill(id, 0, targets[3]);
        assert_eq!(refusals(&sim.tick(id)), [reject::OUT_OF_RANGE]);
    }

    #[test]
    fn frost_field_holds_the_survivors() {
        let (mut sim, id, targets) = arena(MAGE, 20, &[(92, 90), (94, 92), (95, 90)]);
        for monster in &mut sim.world.monsters.all {
            monster.frozen_until = 0;
        }
        sim.world.monsters.all[1].hp = 1;
        sim.skill(id, 1, targets[0]);
        let msgs = sim.tick(id);
        assert_eq!(victims(&msgs), targets[..2]);
        let Effect::Damage { freeze_ms, .. } = skill_of(MAGE, 1).effect else {
            panic!("빙결진은 피해를 준다");
        };
        let frozen: Vec<_> = msgs
            .iter()
            .filter(|m| matches!(m, ServerMsg::Status { .. }))
            .collect();
        assert_eq!(
            frozen,
            [&ServerMsg::Status {
                id: targets[0],
                status: status::FROZEN,
                ms: freeze_ms
            }],
            "죽은 몬스터는 얼지 않는다"
        );

        let at = sim.monster(0).pos;
        for _ in 0..ticks(freeze_ms.into()) - 1 {
            let msgs = sim.tick(id);
            assert!(hits(&msgs).iter().all(|hit| hit.0 != targets[0]));
            assert_eq!(sim.monster(0).pos, at);
        }
        sim.advance_by(20);
        assert_ne!(sim.monster(0).pos, at, "풀리면 다시 쫓아온다");
    }

    #[test]
    fn iron_guard_raises_defence_for_a_while() {
        let (mut sim, id, _) = arena(SWORD, 20, &[]);
        let def = sim.player(id).stats.def;
        let Effect::Guard { ms, .. } = skill_of(SWORD, 2).effect else {
            panic!("철벽은 방어력을 올린다");
        };
        sim.skill(id, 2, 0);
        let msgs = sim.tick(id);
        assert!(msgs.contains(&ServerMsg::Status {
            id,
            status: status::GUARD,
            ms
        }));
        let told = |msgs: &[ServerMsg]| {
            msgs.iter().find_map(|m| match m {
                ServerMsg::Stats { def, .. } => Some(*def),
                _ => None,
            })
        };
        assert_eq!(told(&msgs), Some(def * 3 / 2));
        sim.advance_by(ticks(ms.into()) - 1);
        assert_eq!(sim.player(id).def(), def * 3 / 2);
        assert_eq!(told(&sim.tick(id)), Some(def));
    }

    #[test]
    fn healing_breeze_heals_the_living_nearby() {
        let (mut sim, id, _) = arena(MAGE, 20, &[]);
        let spots = [("나", 93), ("다", 94), ("라", 92), ("마", 91)];
        let [near, far, dead, healthy] = spots.map(|(name, x)| sim.join_at(name, x, 90));
        sim.advance_by(5);
        for hurt in [id, near, far] {
            sim.player(hurt).hp = 10;
        }
        sim.player(dead).hp = 0;
        sim.player(dead).revive_at = Some(1000);
        // 저절로 회복하는 것과 섞이지 않게 한다.
        for player in sim.world.players.iter_mut().flatten() {
            player.regen.hp_from = u32::MAX;
        }

        sim.skill(id, 2, 0);
        let msgs = sim.tick(id);
        assert_eq!(victims(&msgs), [id, near], "가득 찬 사람은 알리지 않는다");
        for healed in [id, near] {
            let player = sim.player(healed);
            assert_eq!(player.hp, 10 + player.stats.max_hp / 4);
        }
        assert!(
            hits(&msgs)
                .iter()
                .all(|h| h.0 == id && h.3 == hit_kind::HEAL)
        );
        assert_eq!(sim.player(far).hp, 10);
        assert_eq!(sim.player(dead).hp, 0);
        let healthy = sim.player(healthy);
        assert_eq!(healthy.hp, healthy.stats.max_hp);
    }
}
