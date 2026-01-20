use protocol::ServerMsg;

use crate::data::Job;
use crate::events::{Audience, Who};
use crate::player::Player;
use crate::world::World;

pub(crate) const MAX_LEVEL: u8 = 30;

/// 다음 레벨까지 필요한 경험치.
pub(crate) fn exp_need(level: u8) -> u32 {
    20 * u32::from(level).pow(2)
}

/// 몬스터 하나가 주는 경험치 전체.
pub(crate) fn exp_of(monster_level: u8) -> u32 {
    5 + 3 * u32::from(monster_level)
}

/// 전체 피해 중 `part`만큼 준 사람의 몫. 반올림하고, 조금이라도 때렸으면 최소 1.
pub(crate) fn share(exp: u32, part: u32, whole: u32) -> u32 {
    ((exp * part * 2 + whole) / (whole * 2)).max(1)
}

impl Player {
    /// 레벨이 올랐으면 `true`.
    fn gain_exp(&mut self, job: &Job, gained: u32) -> bool {
        let before = self.level;
        self.exp += gained;
        while self.level < MAX_LEVEL && self.exp >= exp_need(self.level) {
            self.exp -= exp_need(self.level);
            self.level += 1;
        }
        if self.level == MAX_LEVEL {
            self.exp = 0;
        }
        if self.level == before {
            return false;
        }
        self.stats = job.stats(self.level);
        // 죽어 있을 때 오른 레벨은 부활하면서 채운다.
        if !self.is_dead() {
            self.fill();
        }
        true
    }

    pub fn lose_exp(&mut self) {
        self.exp -= self.exp / 20;
    }
}

impl World {
    pub(crate) fn reward(&mut self, slot: u16, exp: u32) {
        let player = self.players[usize::from(slot)]
            .as_mut()
            .expect("slot is occupied");
        if player.level == MAX_LEVEL {
            return;
        }
        let before = (player.hp, player.hp_pct());
        let leveled = player.gain_exp(&self.data.jobs[usize::from(player.job)], exp);
        let (id, level) = (player.id, player.level);
        self.events
            .push(Audience::Only(slot), ServerMsg::Reward { exp, gold: 0 });
        if leveled {
            self.show_recovery(slot, slot, before);
            self.events.push(
                Audience::seeing(Who::Player(slot)),
                ServerMsg::LevelUp { id, level },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::CharacterSave;
    use crate::world::testing::Sim;

    #[test]
    fn numbers_from_the_rules() {
        assert_eq!([1, 2, 29].map(exp_need), [20, 80, 16_820]);
        assert_eq!([2, 28].map(exp_of), [11, 89]);
    }

    #[test]
    fn shares_are_rounded_and_never_zero() {
        assert_eq!(share(11, 56, 56), 11);
        assert_eq!(share(10, 1, 4), 3, "2.5는 올린다");
        assert_eq!(share(10, 24, 100), 2);
        assert_eq!(share(11, 1, 394), 1);
        for whole in 1..=400 {
            for part in 0..=whole {
                let sum = share(89, part, whole) + share(89, whole - part, whole);
                assert!((89..=90).contains(&sum), "{part}/{whole}: {sum}");
            }
        }
    }

    #[test]
    fn a_big_reward_can_raise_several_levels() {
        let mut sim = Sim::new();
        let id = sim.join_at("가", 90, 90);
        sim.tick(id);
        (sim.player(id).hp, sim.player(id).mp) = (1, 0);
        let slot = sim.world.slot(id).unwrap();
        sim.world.reward(slot, 20 + 80 + 7);
        let msgs = sim.tick(id);
        assert!(msgs.contains(&ServerMsg::Reward { exp: 107, gold: 0 }));
        assert!(msgs.contains(&ServerMsg::LevelUp { id, level: 3 }));
        let player = sim.player(id);
        assert_eq!((player.level, player.exp), (3, 7));
        assert_eq!(player.hp, player.stats.max_hp, "체력과 마력을 모두 채운다");
        assert_eq!(player.mp, player.stats.max_mp);
        let ServerMsg::Stats { exp, exp_need, .. } = msgs[msgs.len() - 1] else {
            panic!("{msgs:?}");
        };
        assert_eq!((exp, exp_need), (7, 180));
    }

    #[test]
    fn nothing_piles_up_at_the_highest_level() {
        let mut sim = Sim::new();
        let id = sim.join_as("가", 0, MAX_LEVEL - 1, 90, 90);
        sim.tick(id);
        let slot = sim.world.slot(id).unwrap();
        sim.world.reward(slot, exp_need(MAX_LEVEL - 1) + 50);
        sim.tick(id);
        assert_eq!((sim.player(id).level, sim.player(id).exp), (MAX_LEVEL, 0));
        sim.world.reward(slot, 50);
        assert!(sim.tick(id).is_empty());
    }

    #[test]
    fn a_level_gained_while_dead_does_not_revive() {
        let mut sim = Sim::new();
        let id = sim.join(CharacterSave {
            pos: Some(crate::Pos::new(90, 90)),
            ..CharacterSave::new_guest("가".into(), 0)
        });
        sim.tick(id);
        sim.player(id).hp = 0;
        sim.player(id).revive_at = Some(20);
        let slot = sim.world.slot(id).unwrap();
        sim.world.reward(slot, 20);
        sim.tick(id);
        assert_eq!((sim.player(id).level, sim.player(id).hp), (2, 0));
    }
}
