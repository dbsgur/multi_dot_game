use protocol::{ServerMsg, hit_kind, reject};

use crate::data::{SKILL_SLOTS, floor};
use crate::events::{Audience, Who};
use crate::growth::{exp_of, share};
use crate::map::{Pos, Zone, zone_at};
use crate::movement::SETTLE_TICKS;
use crate::output::Trace;
use crate::world::World;

/// 아직 때릴 수 없을 때 온 요청을 기다려 주는 틱 수.
const WAIT_TICKS: u32 = 2;
/// 대상이 최근 이만큼 안에 움직였으면 사거리를 1칸 더 봐준다.
const LAG_TICKS: u32 = 3;
/// 스킬을 쓴 뒤 기본 공격이 쉬는 틱 수.
pub(crate) const REST_AFTER_SKILL: u32 = 5;

const ACTIONS: usize = 1 + SKILL_SLOTS;
pub(crate) const ATTACK: usize = 0;

pub(crate) fn skill_action(index: usize) -> usize {
    ATTACK + 1 + index
}

/// 기본 공격과 스킬마다, 다시 쓸 수 있는 때와 기다리는 요청의 대상.
#[derive(Default)]
pub(crate) struct Cooldowns {
    ready_at: [u32; ACTIONS],
    waiting: [Option<u16>; ACTIONS],
}

impl Cooldowns {
    /// 기다리던 요청은 버리고 시각만 이어받는다.
    pub fn carried_over(&self) -> Self {
        Self {
            ready_at: self.ready_at,
            waiting: [None; ACTIONS],
        }
    }

    /// `now`에 처리할 요청을 받는다. 너무 이르거나 이미 기다리는 요청이 있으면 `false`.
    fn ask(&mut self, action: usize, target: u16, now: u32) -> bool {
        let accepted = self.waiting[action].is_none() && self.ready_at[action] <= now + WAIT_TICKS;
        if accepted {
            self.waiting[action] = Some(target);
        }
        accepted
    }

    fn take_ready(&mut self, action: usize, now: u32) -> Option<u16> {
        if self.ready_at[action] <= now {
            self.waiting[action].take()
        } else {
            None
        }
    }

    pub fn rest_until(&mut self, action: usize, at: u32) {
        self.ready_at[action] = self.ready_at[action].max(at);
    }

    pub fn cancel(&mut self) {
        self.waiting = [None; ACTIONS];
    }
}

/// `reject`의 이유.
pub(crate) type Refusal = u8;

impl World {
    /// 기본 공격이나 스킬 요청. 다음 틱에 걸음을 처리한 뒤 판정한다.
    pub(crate) fn ask_action(&mut self, slot: u16, action: usize, target: u16) {
        let now = self.tick + 1;
        let player = self.player_mut(slot);
        if player.is_dead() {
            return;
        }
        let code = if action >= ACTIONS {
            reject::SKILL_LOCKED
        } else if !player.cooldowns.ask(action, target, now) {
            reject::COOLDOWN
        } else {
            return;
        };
        player.send(&ServerMsg::Reject { code });
    }

    pub(crate) fn run_actions(&mut self) {
        let now = self.tick;
        for slot in 0..self.players.len() as u16 {
            for action in 0..ACTIONS {
                let Some(player) = &mut self.players[usize::from(slot)] else {
                    break;
                };
                let Some(target) = player.cooldowns.take_ready(action, now) else {
                    continue;
                };
                let result = match action {
                    ATTACK => self.strike(slot, target),
                    skill => self.cast(slot, skill - 1, target),
                };
                if let Err(code) = result {
                    self.player_mut(slot).send(&ServerMsg::Reject { code });
                }
            }
        }
    }

    /// 기본 공격.
    fn strike(&mut self, slot: u16, target: u16) -> Result<(), Refusal> {
        let now = self.tick;
        self.check_outside_town(slot)?;
        let player = self.player(slot);
        let job = &self.data.jobs[usize::from(player.job)];
        let (range, atk) = (job.range, u32::from(player.stats.atk));
        let rest = now + job.attack_ticks;
        let monster = self.aim(slot, target, range)?;

        self.player_mut(slot).cooldowns.rest_until(ATTACK, rest);
        self.face(slot, self.monsters.all[usize::from(monster)].pos);
        self.hurt_monster(slot, monster, atk, hit_kind::NORMAL);
        Ok(())
    }

    pub(crate) fn check_outside_town(&self, slot: u16) -> Result<(), Refusal> {
        match zone_at(self.player(slot).pos) {
            Zone::Town => Err(reject::NOT_IN_TOWN),
            _ => Ok(()),
        }
    }

    /// `target`이 `range` 안에서 때릴 수 있는 몬스터면 그 자리 번호.
    pub(crate) fn aim(&self, slot: u16, target: u16, range: u8) -> Result<u16, Refusal> {
        let at = self.player(slot).pos;
        let now = self.tick;
        let found = self.monsters.find(target).ok_or(reject::NOT_FOUND)?;
        let monster = &self.monsters.all[usize::from(found)];
        if !monster.can_be_hurt() {
            return Err(reject::NOT_FOUND);
        }
        let lag = monster.moved_at.is_some_and(|at| now - at <= LAG_TICKS);
        if at.distance(monster.pos) > range + u8::from(lag) {
            return Err(reject::OUT_OF_RANGE);
        }
        Ok(found)
    }

    /// `to` 쪽을 본다.
    pub(crate) fn face(&mut self, slot: u16, to: Pos) {
        let now = self.tick;
        let player = self.player_mut(slot);
        if let Some(dir) = player.pos.toward(to).filter(|&dir| dir != player.dir) {
            player.dir = dir;
            player.settle_at = Some(now + SETTLE_TICKS);
            self.traces[usize::from(slot)] = Trace::moved(player.id, player.pos, dir);
        }
    }

    /// `power`(방어력을 빼기 전의 공격력)로 몬스터를 때린다. 살아남았으면 `true`.
    pub(crate) fn hurt_monster(&mut self, slot: u16, target: u16, power: u32, kind: u8) -> bool {
        let src = self.player(slot).id;
        let monster = &mut self.monsters.all[usize::from(target)];
        let def = self.data.monsters[monster.kind].def;
        let amount = power
            .saturating_sub(u32::from(def))
            .clamp(1, u32::from(u16::MAX)) as u16;
        // 보상은 실제로 깎은 체력으로 나눈다.
        let dealt = amount.min(monster.hp);
        monster.hp -= dealt;
        monster.blame(src, dealt);
        let alive = monster.hp > 0;
        let msg = ServerMsg::Hit {
            src,
            dst: monster.id,
            amount,
            kind,
            hp_pct: monster.hp_pct(&self.data.monsters[monster.kind]),
        };
        self.events.push(
            Audience::Seeing(Who::Player(slot), Who::Monster(target)),
            msg,
        );
        if alive {
            self.provoke(target, src);
        } else {
            self.kill(target);
        }
        alive
    }

    /// 몬스터가 죽었다. 때린 사람 가운데 아직 접속해 있는 모두에게 준 피해만큼 나눠 준다.
    fn kill(&mut self, slot: u16) {
        let monster = &mut self.monsters.all[usize::from(slot)];
        let id = monster.id;
        let kind = &self.data.monsters[monster.kind];
        let (exp, max_hp) = (exp_of(kind.level), u32::from(kind.hp));
        let damage = std::mem::take(&mut monster.damage);
        let respawn_at = self.tick + kind.respawn_ticks;

        self.events.push(
            Audience::seeing(Who::Monster(slot)),
            ServerMsg::Death { id },
        );
        self.monsters.remove(slot, respawn_at);
        self.ids.give_back(id);
        for (player, dealt) in damage {
            if dealt > 0
                && let Some(player) = self.slot(player)
            {
                self.reward(player, share(exp, u32::from(dealt), max_hp));
            }
        }
    }
}

/// 스킬 위력을 곱한 공격력(내림).
pub(crate) fn boosted(atk: u16, power: f64) -> u32 {
    floor(f64::from(atk) * power)
}

#[cfg(test)]
mod tests {
    use protocol::dir::{DOWN, LEFT, RIGHT};
    use protocol::hit_kind::NORMAL;

    use super::*;
    use crate::data::GameData;
    use crate::growth::exp_need;
    use crate::monster::Mood;
    use crate::world::testing::{Sim, hits, refusals};

    const INK: u8 = 1;
    const FOX: u8 = 7;

    /// 가만히 맞기만 하는 몬스터 옆에 선 검사.
    fn duel(kind: u8, level: u8) -> (Sim, u16, u16) {
        let mut sim = Sim::with_monsters(&[(kind, 91, 90)]);
        sim.hold_monsters();
        let id = sim.join_as("가", 0, level, 90, 90);
        sim.advance();
        let target = sim.monster(0).id;
        (sim, id, target)
    }

    /// 검사의 공격 간격.
    fn attack_ticks() -> u32 {
        GameData::load().jobs[0].attack_ticks
    }

    /// 요청 뒤 `ticks` 동안 온 `Hit`과 거절을 틱과 함께 모은다.
    fn answers(sim: &mut Sim, id: u16, ticks: u32) -> Vec<(u32, Option<u8>)> {
        let mut answers = Vec::new();
        for tick in 1..=ticks {
            let msgs = sim.tick(id);
            answers.extend(hits(&msgs).iter().map(|_| (tick, None)));
            answers.extend(refusals(&msgs).iter().map(|&code| (tick, Some(code))));
        }
        answers
    }

    #[test]
    fn a_blow_takes_attack_minus_defence() {
        let (mut sim, id, target) = duel(INK, 5);
        let (atk, kind) = (sim.player(id).stats.atk, sim.world.data.monsters[0].clone());
        sim.attack(id, target);
        let msgs = sim.tick(id);
        let damage = atk - kind.def;
        let left = kind.hp - damage;
        assert_eq!(sim.monster(0).hp, left);
        let pct = (left * 100 / kind.hp) as u8;
        assert_eq!(hits(&msgs), [(id, target, damage, NORMAL, pct)]);
    }

    #[test]
    fn a_hopeless_blow_still_takes_one() {
        let (mut sim, id, target) = duel(FOX, 1);
        assert!(sim.player(id).stats.atk < sim.world.data.monsters[6].def);
        sim.attack(id, target);
        assert_eq!(hits(&sim.tick(id)), [(id, target, 1, NORMAL, 99)]);
    }

    #[test]
    fn attacking_turns_towards_the_target() {
        let (mut sim, id, target) = duel(INK, 1);
        let watcher = sim.join_at("나", 95, 90);
        sim.advance_by(5);
        sim.attack(id, target);
        sim.advance();
        assert_eq!(sim.player(id).dir, RIGHT);
        assert_eq!(sim.moves(watcher), [(id, 90, 90, RIGHT)]);
        assert!(sim.moves(id).is_empty(), "본인에게는 보내지 않는다");
    }

    #[test]
    fn requests_wait_two_ticks_but_not_three() {
        let period = attack_ticks();
        for early in 0..=4 {
            let (mut sim, id, target) = duel(FOX, 1);
            sim.attack(id, target);
            assert_eq!(answers(&mut sim, id, period - early), [(1, None)]);
            sim.attack(id, target);
            let expected = match early {
                0..=2 => (1 + early, None),
                _ => (0, Some(reject::COOLDOWN)),
            };
            let answer = match answers(&mut sim, id, 6)[..] {
                [(_, Some(code))] => (0, Some(code)),
                [answer] => answer,
                ref other => panic!("{other:?}"),
            };
            assert_eq!(answer, expected, "{early}틱 일찍");
        }
    }

    #[test]
    fn only_one_request_waits() {
        let (mut sim, id, target) = duel(FOX, 1);
        for _ in 0..3 {
            sim.attack(id, target);
        }
        assert_eq!(
            answers(&mut sim, id, 30),
            [
                (1, None),
                (1, Some(reject::COOLDOWN)),
                (1, Some(reject::COOLDOWN))
            ]
        );
    }

    #[test]
    fn flooding_does_not_hit_faster() {
        let (mut sim, id, target) = duel(FOX, 1);
        let mut landed = 0;
        for _ in 0..200 {
            for _ in 0..3 {
                sim.attack(id, target);
            }
            landed += hits(&sim.tick(id)).len();
        }
        assert_eq!(landed as u32, 200 / attack_ticks());
    }

    #[test]
    fn reconnecting_does_not_reset_the_cooldown() {
        let (mut sim, mut id, target) = duel(FOX, 1);
        let mut landed = 0;
        for _ in 0..50 {
            sim.attack(id, target);
            landed += hits(&sim.tick(id)).len();
            let save = sim.leave(id);
            id = sim.join(save);
        }
        assert_eq!(landed as u32, 50 / attack_ticks());
    }

    #[test]
    fn reach_is_measured_on_the_server_with_one_tile_for_moving_targets() {
        for (job, range) in [(0, 1), (1, 5)] {
            for (distance, moved_ago, lands) in [
                (range, None, true),
                (range + 1, None, false),
                (range + 1, Some(3), true),
                (range + 1, Some(4), false),
                (range + 2, Some(1), false),
            ] {
                let mut sim = Sim::with_monsters(&[(INK, 80 + distance, 81)]);
                sim.hold_monsters();
                let id = sim.join_as("가", job, 1, 80, 80);
                sim.advance_by(9);
                let target = sim.monster(0).id;
                sim.world.monsters.all[0].moved_at = moved_ago.map(|ago| 10 - ago);
                sim.attack(id, target);
                let expected = match lands {
                    true => None,
                    false => Some(reject::OUT_OF_RANGE),
                };
                assert_eq!(
                    answers(&mut sim, id, 1),
                    [(1, expected)],
                    "직업 {job}, {distance}칸, {moved_ago:?}"
                );
            }
        }
    }

    #[test]
    fn what_cannot_be_attacked() {
        let (mut sim, id, target) = duel(INK, 1);
        let friend = sim.join_at("나", 90, 91);
        for wrong in [0, 9999, id, friend] {
            sim.attack(id, wrong);
            assert_eq!(refusals(&sim.tick(id)), [reject::NOT_FOUND], "{wrong}");
        }
        sim.world.monsters.all[0].mood = Mood::Return;
        sim.attack(id, target);
        assert_eq!(refusals(&sim.tick(id)), [reject::NOT_FOUND]);
        // 거절당한 공격은 간격을 쓰지 않는다.
        sim.world.monsters.all[0].mood = Mood::Idle;
        sim.attack(id, target);
        assert_eq!(hits(&sim.tick(id)).len(), 1);
    }

    #[test]
    fn nobody_attacks_from_town() {
        let mut sim = Sim::with_monsters(&[(INK, 103, 120)]);
        sim.hold_monsters();
        for (job, name) in [(0, "가"), (1, "나")] {
            let id = sim.join_as(name, job, 5, 104, 120);
            sim.advance();
            let target = sim.monster(0).id;
            sim.attack(id, target);
            assert_eq!(refusals(&sim.tick(id)), [reject::NOT_IN_TOWN]);
            for slot in 0..2 {
                sim.skill(id, slot, target);
                assert_eq!(refusals(&sim.tick(id)), [reject::NOT_IN_TOWN]);
            }
        }
    }

    #[test]
    fn walking_and_fighting_do_not_disturb_each_other() {
        let (mut sim, id, target) = duel(FOX, 1);
        sim.step(id, 1, DOWN);
        sim.step(id, 2, LEFT);
        sim.attack(id, target);
        let msgs = sim.tick(id);
        assert!(msgs.contains(&ServerMsg::StepAck {
            seq: 1,
            x: 90,
            y: 91,
            ok: true
        }));
        assert_eq!(hits(&msgs).len(), 1);
        assert_eq!(sim.player(id).dir, RIGHT, "때리는 쪽을 본다");
        sim.advance_by(3);
        assert_eq!(sim.player(id).pos, Pos::new(89, 91));
    }

    /// 체력이 `hp` 남은 몬스터를 `id`가 때려 잡는다.
    fn finish(sim: &mut Sim, id: u16) -> Vec<ServerMsg> {
        sim.world.monsters.all[0].hp = 1;
        let target = sim.monster(0).id;
        sim.attack(id, target);
        sim.tick(id)
    }

    fn reward_of(msgs: &[ServerMsg]) -> Option<u32> {
        msgs.iter().find_map(|msg| match msg {
            ServerMsg::Reward { exp, .. } => Some(*exp),
            _ => None,
        })
    }

    #[test]
    fn a_kill_is_told_in_the_agreed_order() {
        let (mut sim, id, target) = duel(INK, 1);
        let watcher = sim.join_at("나", 95, 90);
        sim.advance_by(5);
        sim.player(id).exp = exp_need(1) - 1;
        sim.player(id).hp = 10;
        sim.world.monsters.all[0].blame(id, 55);
        let names = |msgs: &[ServerMsg]| -> Vec<String> {
            let name = |msg: &ServerMsg| format!("{msg:?}").split(' ').next().unwrap().to_owned();
            msgs.iter().map(name).collect()
        };
        let msgs = finish(&mut sim, id);
        assert_eq!(
            names(&msgs),
            ["Hit", "Hit", "Death", "Reward", "LevelUp", "Stats"],
            "두 번째 Hit은 레벨이 올라 찬 체력이다"
        );
        assert_eq!(hits(&msgs)[0].4, 0, "죽으면 0%");
        assert!(msgs.contains(&ServerMsg::Death { id: target }));
        assert!(msgs.contains(&ServerMsg::LevelUp { id, level: 2 }));
        assert_eq!(
            names(sim.last(watcher)),
            ["Hit", "Hit", "Death", "LevelUp", "Moves"]
        );
    }

    #[test]
    fn exp_is_shared_by_damage_really_dealt() {
        let (mut sim, id, _) = duel(INK, 1);
        let kind = sim.world.data.monsters[0].clone();
        let exp = exp_of(kind.level);
        let friend = sim.join_at("나", 92, 90);
        let gone = sim.join_at("다", 92, 91);
        let dead = sim.join_at("라", 92, 89);
        // 무리의 다른 몬스터를 때려서 쫓기기만 한 사람.
        let chased = sim.join_at("마", 92, 88);
        sim.advance();
        sim.world.monsters.all[0].blame(chased, 0);
        let quarter = kind.hp / 4;
        for other in [friend, gone, dead] {
            sim.world.monsters.all[0].blame(other, quarter);
        }
        sim.player(dead).revive_at = Some(1000);
        sim.player(dead).hp = 0;
        sim.leave(gone);

        // 남은 체력을 넘는 피해는 몫에 들어가지 않는다.
        let left = kind.hp - 3 * quarter;
        sim.world.monsters.all[0].hp = left;
        let target = sim.monster(0).id;
        sim.player(id).stats.atk = 500;
        sim.attack(id, target);
        sim.advance();

        let part = |dealt: u16| share(exp, u32::from(dealt), u32::from(kind.hp));
        assert_eq!(reward_of(sim.last(id)), Some(part(left)));
        assert_eq!(reward_of(sim.last(friend)), Some(part(quarter)));
        assert_eq!(
            reward_of(sim.last(dead)),
            Some(part(quarter)),
            "쓰러져 있어도 몫은 받는다"
        );
        assert_eq!(reward_of(sim.last(chased)), None);
        assert!(part(left) + 3 * part(quarter) <= exp + 2);
    }

    #[test]
    fn a_monster_killed_in_time_does_not_strike() {
        let (mut sim, id, target) = duel(FOX, 30);
        sim.world.provoke(0, id);
        let monster = &mut sim.world.monsters.all[0];
        (monster.hp, monster.attack_at, monster.frozen_until) = (1, 0, 0);
        sim.attack(id, target);
        let msgs = sim.tick(id);
        assert!(msgs.contains(&ServerMsg::Death { id: target }));
        assert_eq!(hits(&msgs).len(), 1);
    }

    #[test]
    fn a_stale_target_does_not_hit_the_next_monster() {
        let (mut sim, id, target) = duel(INK, 1);
        finish(&mut sim, id);
        let respawn = sim.world.data.monsters[0].respawn_ticks;
        sim.advance_by(respawn - 1);
        assert_eq!(sim.world.monsters.find(target), None);
        assert!(
            sim.world
                .monsters
                .grid
                .around(Pos::new(91, 90))
                .next()
                .is_none()
        );
        sim.advance();
        let next = sim.monster(0);
        assert_ne!(next.id, target);
        assert!(next.pos.distance(Pos::new(91, 90)) <= 2);
        assert_eq!(next.hp, sim.world.data.monsters[0].hp);
        sim.attack(id, target);
        assert_eq!(refusals(&sim.tick(id)), [reject::NOT_FOUND]);
    }

    #[test]
    fn fights_are_told_only_to_those_who_see_either_side() {
        // 때리는 사람은 구역 (5, 5), 몬스터는 (6, 5)에 있고, 가로로 두 구역까지 보인다.
        let mut sim = Sim::with_monsters(&[(FOX, 96, 90)]);
        sim.hold_monsters();
        let id = sim.join_at("가", 95, 90);
        let sees_both = sim.join_at("나", 100, 90);
        let sees_target = sim.join_at("다", 128, 90);
        let sees_attacker = sim.join_at("라", 63, 90);
        let far = sim.join_at("마", 200, 200);
        sim.advance_by(5);
        assert_eq!(sim.sees(sees_target).len(), 2, "공격자는 안 보인다");
        assert_eq!(sim.sees(sees_attacker).len(), 1, "몬스터는 안 보인다");

        let target = sim.monster(0).id;
        sim.attack(id, target);
        sim.advance();
        for viewer in [id, sees_both, sees_target, sees_attacker] {
            assert_eq!(hits(sim.last(viewer)).len(), 1);
        }
        assert!(sim.last(far).is_empty());
    }

    #[test]
    fn a_new_player_with_the_same_number_does_not_inherit_damage() {
        let (mut sim, id, _) = duel(INK, 1);
        let gone = sim.join_at("나", 92, 90);
        sim.world.monsters.all[0].blame(gone, 30);
        let save = sim.leave(gone);
        assert!(sim.monster(0).damage.is_empty());
        let again = sim.join(save);
        finish(&mut sim, id);
        assert_eq!(reward_of(sim.last(again)), None);
    }
}
