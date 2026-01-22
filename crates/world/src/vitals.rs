use protocol::{ServerMsg, hit_kind};

use crate::TICKS_PER_SEC;
use crate::data::floor;
use crate::events::{Audience, Who};
use crate::map::{Zone, zone_at};
use crate::player::Player;
use crate::world::World;

const REVIVE_TICKS: u32 = 3 * TICKS_PER_SEC;
/// 맞은 뒤 이만큼 지나야 체력이 회복되기 시작한다.
const CALM_TICKS: u32 = 5 * TICKS_PER_SEC;
/// 1초에 회복하는 비율(%).
const REGEN: u32 = 2;
const REGEN_IN_TOWN: u32 = 10;

/// 저절로 회복하는 상태. 1초에 한 번 채운다.
pub(crate) struct Regen {
    /// 체력은 이 틱부터 회복된다.
    pub hp_from: u32,
    next_at: u32,
    /// 아직 1이 되지 못한 회복량(1/100 단위). 최대치가 작아도 비율이 맞게 한다.
    hp_rest: u32,
    mp_rest: u32,
}

impl Regen {
    pub fn new(now: u32, hp_from: u32) -> Self {
        Self {
            hp_from,
            next_at: now + TICKS_PER_SEC,
            hp_rest: 0,
            mp_rest: 0,
        }
    }
}

/// 방어력을 올리는 효과.
pub(crate) struct Guard {
    pub until: u32,
    pub bonus: f64,
}

impl Guard {
    pub fn raise(&self, def: u16) -> u16 {
        floor(f64::from(def) * (1.0 + self.bonus)) as u16
    }
}

impl Player {
    fn regenerate(&mut self, now: u32) {
        if now < self.regen.next_at {
            return;
        }
        self.regen.next_at = now + TICKS_PER_SEC;
        let rate = match zone_at(self.pos) {
            Zone::Town => REGEN_IN_TOWN,
            _ => REGEN,
        };
        let portion = |rest: &mut u32, max: u16| {
            *rest += u32::from(max) * rate;
            let whole = *rest / 100;
            *rest %= 100;
            whole as u16
        };
        self.mp +=
            portion(&mut self.regen.mp_rest, self.stats.max_mp).min(self.stats.max_mp - self.mp);
        if now >= self.regen.hp_from {
            self.hp += portion(&mut self.regen.hp_rest, self.stats.max_hp)
                .min(self.stats.max_hp - self.hp);
        }
    }
}

impl World {
    /// 회복, 끝난 효과, 부활.
    pub(crate) fn update_vitals(&mut self) {
        let now = self.tick;
        for slot in 0..self.players.len() as u16 {
            let Some(player) = &mut self.players[usize::from(slot)] else {
                continue;
            };
            if let Some(at) = player.revive_at {
                if at <= now {
                    self.revive(slot);
                }
                continue;
            }
            if player
                .guard
                .as_ref()
                .is_some_and(|guard| guard.until <= now)
            {
                player.guard = None;
            }
            let before = (player.hp, player.hp_pct());
            player.regenerate(now);
            self.show_recovery(slot, slot, before);
        }
    }

    /// `slot`의 체력이 `before`보다 찬 것을 알린다. 남들에게는 `Hit`이 체력을 아는 유일한 길이라
    /// 저절로 회복한 것도 보내지만, 보이는 비율이 그대로면 보내지 않는다.
    pub(crate) fn show_recovery(&mut self, by: u16, slot: u16, before: (u16, u8)) {
        let (src, player) = (self.player(by).id, self.player(slot));
        let (hp, hp_pct) = before;
        if player.hp_pct() == hp_pct {
            return;
        }
        let msg = ServerMsg::Hit {
            src,
            dst: player.id,
            amount: player.hp - hp,
            kind: hit_kind::HEAL,
            hp_pct: player.hp_pct(),
        };
        self.events
            .push(Audience::Seeing(Who::Player(by), Who::Player(slot)), msg);
    }

    /// 몬스터에게 맞는다.
    pub(crate) fn hurt_player(&mut self, monster: u16, slot: u16) {
        let now = self.tick;
        let attacker = &self.monsters.all[usize::from(monster)];
        let (src, atk) = (attacker.id, self.data.monsters[attacker.kind].atk);
        let player = self.player_mut(slot);
        let amount = atk.saturating_sub(player.def()).max(1);
        player.hp = player.hp.saturating_sub(amount);
        player.regen.hp_from = now + CALM_TICKS;
        let msg = ServerMsg::Hit {
            src,
            dst: player.id,
            amount,
            kind: hit_kind::NORMAL,
            hp_pct: player.hp_pct(),
        };
        let died = player.hp == 0;
        self.events.push(
            Audience::Seeing(Who::Monster(monster), Who::Player(slot)),
            msg,
        );
        if died {
            self.die(slot);
        }
    }

    fn die(&mut self, slot: u16) {
        let now = self.tick;
        let player = self.player_mut(slot);
        player.revive_at = Some(now + REVIVE_TICKS);
        player.lose_exp();
        player.guard = None;
        player.cooldowns.cancel();
        player.refuse_steps();
        let id = player.id;
        self.events
            .push(Audience::seeing(Who::Player(slot)), ServerMsg::Death { id });
    }

    fn revive(&mut self, slot: u16) {
        let to = self.town_spawn();
        let player = self.player_mut(slot);
        let from = std::mem::replace(&mut player.pos, to);
        player.revive_at = None;
        player.settle_at = None;
        player.fill();
        let msg = ServerMsg::Teleport {
            id: player.id,
            x: to.x,
            y: to.y,
        };
        self.grid.relocate(slot, from, to);
        self.refresh_now.push(slot);
        self.events.push(Audience::seeing(Who::Player(slot)), msg);
    }
}

#[cfg(test)]
mod tests {
    use protocol::dir::RIGHT;
    use protocol::player_flag;

    use super::*;
    use crate::growth::exp_need;
    use crate::map::Pos;
    use crate::player::CharacterSave;
    use crate::world::testing::{Sim, hits, refusals};

    const TIGER: u8 = 9;

    /// 다음 틱에 몬스터 0에게 맞는다. 체력은 `hp`만 남아 있다.
    fn about_to_be_hit(sim: &mut Sim, id: u16, hp: u16) {
        sim.player(id).hp = hp;
        let monster = &mut sim.world.monsters.all[0];
        monster.frozen_until = 0;
        monster.attack_at = 0;
        monster.mood = crate::monster::Mood::Chase;
    }

    fn arena(level: u8) -> (Sim, u16) {
        let mut sim = Sim::with_monsters(&[(TIGER, 30, 30)]);
        sim.hold_monsters();
        let id = sim.join_as("가", 0, level, 29, 30);
        sim.advance_by(5);
        (sim, id)
    }

    #[test]
    fn a_monster_takes_attack_minus_defence() {
        let (mut sim, id) = arena(30);
        let (hp, def) = (sim.player(id).hp, sim.player(id).stats.def);
        about_to_be_hit(&mut sim, id, hp);
        let msgs = sim.tick(id);
        let damage = sim.world.data.monsters[8].atk - def;
        let src = sim.monster(0).id;
        assert_eq!(sim.player(id).hp, hp - damage);
        let pct = sim.player(id).hp_pct();
        assert_eq!(hits(&msgs), [(src, id, damage, hit_kind::NORMAL, pct)]);

        sim.player(id).stats.def = 1000;
        about_to_be_hit(&mut sim, id, 10);
        assert_eq!(hits(&sim.tick(id))[0].2, 1, "아무리 단단해도 1은 아프다");
    }

    /// `ticks` 동안 회복한 (체력, 마력).
    fn recovered(sim: &mut Sim, id: u16, ticks: u32) -> (u16, u16) {
        let before = (sim.player(id).hp, sim.player(id).mp);
        sim.advance_by(ticks);
        (sim.player(id).hp - before.0, sim.player(id).mp - before.1)
    }

    #[test]
    fn rest_restores_two_percent_a_second_and_ten_in_town() {
        for (at, percent) in [(90, 2), (120, 10)] {
            let mut sim = Sim::new();
            let id = sim.join_as("가", 0, 20, at, at);
            sim.tick(id);
            (sim.player(id).hp, sim.player(id).mp) = (1, 0);
            let (max_hp, max_mp) = (sim.player(id).stats.max_hp, sim.player(id).stats.max_mp);
            assert_eq!(
                recovered(&mut sim, id, 50),
                (max_hp * percent * 5 / 100, max_mp * percent * 5 / 100)
            );
            sim.advance_by(600);
            assert_eq!((sim.player(id).hp, sim.player(id).mp), (max_hp, max_mp));
        }
    }

    #[test]
    fn hp_waits_five_seconds_after_a_hit_but_mp_does_not() {
        let (mut sim, id) = arena(30);
        let hp = sim.player(id).hp;
        about_to_be_hit(&mut sim, id, hp);
        sim.player(id).mp = 0;
        sim.advance();
        sim.hold_monsters();
        let (hp, mp) = recovered(&mut sim, id, 49);
        assert_eq!(hp, 0);
        assert!(mp > 0);
        assert!(recovered(&mut sim, id, 10).0 > 0);

        // 나갔다 들어와도 기다리는 시간은 그대로다.
        about_to_be_hit(&mut sim, id, 100);
        sim.advance();
        sim.hold_monsters();
        let save = sim.leave(id);
        let id = sim.join(save);
        assert_eq!(recovered(&mut sim, id, 49).0, 0);
    }

    #[test]
    fn others_see_recovery() {
        let mut sim = Sim::new();
        let id = sim.join_at("가", 90, 90);
        let watcher = sim.join_at("나", 95, 90);
        sim.advance_by(5);
        sim.player(id).hp = 1;
        sim.advance_by(700);
        assert_eq!(sim.player(id).hp_pct(), 100);
        assert_eq!(sim.clients[&watcher].others[&id].hp_pct, 100);
    }

    #[test]
    fn death_costs_five_percent_and_ends_in_town_after_three_seconds() {
        let (mut sim, id) = arena(10);
        let watcher = sim.join_at("나", 29, 33);
        sim.advance_by(5);
        sim.player(id).exp = 1000;
        sim.step(id, 1, protocol::dir::UP);
        sim.step(id, 2, protocol::dir::UP);
        about_to_be_hit(&mut sim, id, 1);
        let msgs = sim.tick(id);
        assert!(msgs.contains(&ServerMsg::Death { id }));
        assert!(sim.last(watcher).contains(&ServerMsg::Death { id }));
        assert!(
            msgs.contains(&ServerMsg::StepAck {
                seq: 2,
                x: 29,
                y: 29,
                ok: false
            }),
            "줄 서 있던 걸음은 거절된다"
        );
        assert_eq!((sim.player(id).hp, sim.player(id).exp), (0, 950));
        assert_eq!(sim.player(id).level, 10);
        sim.hold_monsters();

        // 쓰러져 있는 동안에는 말만 할 수 있다.
        let target = sim.monster(0).id;
        sim.step(id, 3, RIGHT);
        sim.attack(id, target);
        sim.skill(id, 0, target);
        sim.skill(id, 9, target);
        sim.say(id, "살려 주세요");
        let msgs = sim.tick(id);
        assert!(
            matches!(
                msgs[..],
                [
                    ServerMsg::StepAck {
                        seq: 3,
                        x: 29,
                        y: 29,
                        ok: false
                    },
                    ServerMsg::Chat { .. }
                ]
            ),
            "{msgs:?}"
        );

        // 나중에 온 사람도 쓰러져 있는 것을 안다.
        let late = sim.join_at("다", 29, 35);
        let flags = sim.tick(late).iter().find_map(|msg| match *msg {
            ServerMsg::EnterPlayer {
                id: who,
                flags,
                hp_pct: 0,
                ..
            } if who == id => Some(flags),
            _ => None,
        });
        assert_eq!(flags, Some(player_flag::DEAD));

        sim.advance_by(30 - 3);
        assert!(sim.player(id).is_dead());
        let msgs = sim.tick(id);
        let pos = sim.player(id).pos;
        assert_eq!(zone_at(pos), Zone::Town);
        assert_eq!(
            msgs[0],
            ServerMsg::Teleport {
                id,
                x: pos.x,
                y: pos.y
            }
        );
        assert!(matches!(msgs[1], ServerMsg::Stats { .. }));
        let player = sim.player(id);
        assert_eq!(player.hp, player.stats.max_hp);
        assert_eq!(player.mp, player.stats.max_mp);
        assert!(
            !sim.sees(id).contains(&watcher),
            "새 자리에서 바로 다시 본다"
        );
        sim.advance_by(5);
        assert!(!sim.sees(watcher).contains(&id));
    }

    #[test]
    fn death_ends_the_guard_and_the_waiting_attack() {
        let (mut sim, id) = arena(30);
        let target = sim.monster(0).id;
        sim.skill(id, 2, 0);
        sim.advance_by(5);
        assert!(sim.player(id).guard.is_some());
        sim.attack(id, target);
        assert_eq!(hits(&sim.tick(id))[0].0, id);
        sim.advance_by(7);

        // 두 틱 뒤에 나갈 공격을 걸어 두고 죽는다.
        sim.attack(id, target);
        about_to_be_hit(&mut sim, id, 1);
        assert!(sim.tick(id).contains(&ServerMsg::Death { id }));
        assert!(sim.player(id).guard.is_none());
        sim.hold_monsters();
        for _ in 0..5 {
            assert!(hits(&sim.tick(id)).is_empty());
        }
    }

    #[test]
    fn leaving_while_dead_starts_over_in_town() {
        let (mut sim, id) = arena(10);
        about_to_be_hit(&mut sim, id, 1);
        sim.advance();
        let save = sim.leave(id);
        assert_eq!((save.hp, save.pos), (0, Some(Pos::new(29, 30))));
        let id = sim.join(CharacterSave { mp: 0, ..save });
        let player = sim.player(id);
        assert!(!player.is_dead());
        assert_eq!(zone_at(player.pos), Zone::Town);
        assert_eq!(
            (player.hp, player.mp),
            (player.stats.max_hp, player.stats.max_mp)
        );
    }

    #[test]
    fn the_wounded_stay_wounded_after_reconnecting() {
        let (mut sim, id) = arena(10);
        (sim.player(id).hp, sim.player(id).mp, sim.player(id).exp) = (7, 3, 500);
        let save = sim.leave(id);
        assert_eq!((save.hp, save.mp, save.exp), (7, 3, 500));
        let id = sim.join(save);
        let player = sim.player(id);
        assert_eq!((player.hp, player.mp, player.exp), (7, 3, 500));
    }

    #[test]
    fn impossible_saves_are_brought_into_range() {
        let mut sim = Sim::new();
        let save = |level, exp| CharacterSave {
            level,
            exp,
            ..CharacterSave::new_guest("가".into(), 1)
        };
        for (level, exp, fixed) in [
            (0, 5, (1, 5)),
            (3, u32::MAX, (3, exp_need(3) - 1)),
            (200, 10, (30, 0)),
        ] {
            let id = sim.join(save(level, exp));
            let player = sim.player(id);
            assert_eq!((player.level, player.exp), fixed);
            assert_eq!(
                (player.hp, player.mp),
                (player.stats.max_hp, player.stats.max_mp)
            );
            sim.tick(id);
            sim.leave(id);
        }
        let unknown_job = CharacterSave::new_guest("나".into(), 9);
        assert_eq!(sim.world.join(unknown_job), None);
        assert_eq!(sim.world.online(), 0);
        assert!(refusals(&[]).is_empty());
    }
}
