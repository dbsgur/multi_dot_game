//! 몬스터가 다시 나오고, 돌아다니고, 사람을 찾아 쫓고, 포기한다.

use protocol::{ServerMsg, hit_kind};

use super::{LEASH, Monster, Mood, REST_TICKS, can_stand};
use crate::data::skill::EffectKind;
use crate::events::{Audience, Who};
use crate::grid::in_sight;
use crate::map::{Pos, square};
use crate::spawn::is_near_altar;
use crate::world::World;
use crate::zone::{is_quiet, zone_at};

/// 할 일이 없을 때 돌아다니는 범위.
pub(super) const WANDER: u8 = 3;
/// 다시 나올 때 자기 자리에서 떨어질 수 있는 거리.
const RESPAWN_SPREAD: u8 = 2;
/// 한가한 몬스터가 주변을 살피는 간격(틱).
pub(super) const NOTICE_PERIOD: u32 = 5;

impl World {
    /// 다시 나올 때가 된 몬스터를 내보내고, 근처에 사람이 있는 몬스터를 움직인다.
    pub(crate) fn run_monsters(&mut self) {
        let now = self.tick;
        // 맨 끝의 보스는 `run_boss`가 따로 움직인다.
        for slot in 0..self.boss.slot {
            let monster = &self.monsters.all[usize::from(slot)];
            if let Mood::Dead { respawn_at } = monster.mood {
                if respawn_at <= now {
                    self.respawn(slot);
                }
                continue;
            }
            if self.grid.around(monster.pos).next().is_none() {
                continue;
            }
            let (mood, helpless) = (monster.mood, monster.statuses.is_helpless());
            self.monsters.settle(slot, now);
            match mood {
                _ if helpless => {}
                Mood::Idle => self.idle(slot),
                Mood::Chase => self.chase(slot),
                Mood::Return => self.go_home(slot),
                Mood::Dead { .. } => unreachable!("handled above"),
            }
        }
    }

    /// 자기 자리 근처의 빈칸에 나온다. 빈칸이 없으면 다음 틱에 다시 찾는다.
    pub(super) fn respawn(&mut self, slot: u16) {
        let monster = &self.monsters.all[usize::from(slot)];
        let (home, kind) = (monster.home.pos, &self.data.monsters[monster.kind]);
        let open: Vec<Pos> = square(home, RESPAWN_SPREAD)
            .filter(|&pos| {
                zone_at(pos) == kind.zone
                    && !is_quiet(pos)
                    && !is_near_altar(self.data, pos)
                    && self.monsters.is_open(&self.map, pos)
            })
            .collect();
        if !open.is_empty() {
            let id = self.ids.take().expect("more ids than players and monsters");
            let pos = open[self.rng.below(open.len())];
            self.monsters.appear(slot, id, pos, kind, self.tick);
        }
    }

    fn idle(&mut self, slot: u16) {
        let now = self.tick;
        let monster = &self.monsters.all[usize::from(slot)];
        let kind = &self.data.monsters[monster.kind];
        if kind.aggro_range > 0
            && now >= monster.rest_until
            && (now + u32::from(slot)).is_multiple_of(NOTICE_PERIOD)
            && self.nearest_prey(slot, kind.aggro_range).is_some()
        {
            for mate in monster.home.pack.clone() {
                let mate = &mut self.monsters.all[usize::from(mate)];
                if mate.mood == Mood::Idle {
                    mate.give_chase(kind, now);
                }
            }
            return;
        }

        if now < monster.move_at {
            return;
        }
        let (pos, home, zone) = (monster.pos, monster.home.pos, kind.zone);
        let dir = self.rng.below(4) as u8;
        self.monsters.all[usize::from(slot)].move_at = now + 20 + self.rng.below(60) as u32;
        if pos.step(dir).is_some_and(|to| {
            to.distance(home) <= WANDER
                && zone_at(to) == zone
                && !is_quiet(to)
                && !is_near_altar(self.data, to)
                && self.monsters.is_open(&self.map, to)
        }) {
            self.monsters.walk(slot, dir, now);
        }
    }

    pub(crate) fn chase(&mut self, slot: u16) {
        let now = self.tick;
        let Some(target) = self.pick_target(slot) else {
            return self.give_up(slot);
        };
        let prey = self.player(target).pos;
        let monster = &mut self.monsters.all[usize::from(slot)];
        let kind = &self.data.monsters[monster.kind];
        let step_ticks = monster.statuses.step_ticks(kind.move_ticks);
        if monster.pos.distance(prey) <= kind.attack_range {
            if now >= monster.attack_at {
                monster.attack_at = now + kind.attack_ticks;
                // 때리느라 멈칫하는 사이에 달아날 틈이 생긴다.
                monster.move_at = monster.move_at.max(now + step_ticks);
                self.monsters.face(slot, prey, now);
                self.hurt_player(slot, target, kind.atk);
            }
            return;
        }
        if now < monster.move_at || monster.statuses.has(EffectKind::Root) {
            return;
        }
        monster.move_at = now + step_ticks;

        let (from, home, reach) = (monster.pos, monster.home.pos, kind.attack_range);
        // 보스는 제단 둘레를 벗어나지 않고, 갈 수 있는 데까지만 간다.
        let roam = match kind.is_boss() {
            true => self.data.boss.roam_radius,
            false => u8::MAX,
        };
        let open = |pos: Pos| pos.distance(home) <= roam && self.monsters.is_open(&self.map, pos);
        let route = self.paths.search(home, from, prey, reach, open);
        if !route.complete && !kind.is_boss() {
            // 다른 몬스터에 막힌 것이면 기다리고, 지형 때문에 더 다가갈 수 없으면 포기한다.
            // 물 건너에서 마음 놓고 쏘지 못하게 한다.
            let land = |pos| can_stand(&self.map, pos);
            let ideal = self.paths.search(home, from, prey, reach, land);
            if !ideal.complete && ideal.dir.is_none() {
                return self.turn_back(slot);
            }
        }
        if let Some(dir) = route.dir {
            let too_far = from.step(dir).is_some_and(|to| to.distance(home) > LEASH);
            // 남의 사냥감을 도발로 끌고 가 되돌리지 못하게 한다.
            if too_far && self.end_taunt(slot) {
                return;
            }
            self.monsters.walk(slot, dir, now);
            if too_far {
                self.give_up(slot);
            }
        }
    }

    pub(crate) fn go_home(&mut self, slot: u16) {
        let now = self.tick;
        let monster = &mut self.monsters.all[usize::from(slot)];
        if now < monster.move_at {
            return;
        }
        let kind = &self.data.monsters[monster.kind];
        monster.move_at = now + monster.statuses.step_ticks(kind.move_ticks);
        let (from, home) = (monster.pos, monster.home.pos);
        let open = |pos| self.monsters.is_open(&self.map, pos);
        match self.paths.search(home, from, home, 0, open).dir {
            Some(dir) => self.monsters.walk(slot, dir, now),
            // 자기 자리에 다른 몬스터가 서 있으면 그 옆이면 된다.
            None if from.distance(home) <= WANDER => {
                let monster = &mut self.monsters.all[usize::from(slot)];
                monster.mood = Mood::Idle;
                monster.rest_until = now + REST_TICKS;
            }
            None => {}
        }
    }

    /// 추격을 포기하고 체력을 모두 채운다.
    pub(crate) fn give_up(&mut self, slot: u16) {
        self.monsters.all[usize::from(slot)].mood = Mood::Return;
        self.restore(slot);
    }

    /// 싸운 사람과 걸려 있던 효과를 잊고 체력을 모두 채운다.
    pub(crate) fn restore(&mut self, slot: u16) {
        self.cleanse(slot);
        let monster = &mut self.monsters.all[usize::from(slot)];
        let healed = monster.max_hp - monster.hp;
        monster.hp = monster.max_hp;
        if slot == self.boss.slot {
            self.boss.hp_moved |= healed > 0;
        } else if healed > 0 {
            let msg = ServerMsg::Hit {
                src: monster.id,
                dst: monster.id,
                amount: healed,
                kind: hit_kind::HEAL,
                hp_pct: 100,
            };
            self.events.push(Audience::seeing(Who::Monster(slot)), msg);
        }
    }

    /// 맞은 몬스터와 그 무리가 때린 사람을 쫓기 시작한다.
    pub(crate) fn provoke(&mut self, slot: u16, player: u16) {
        let now = self.tick;
        for mate in self.monsters.all[usize::from(slot)].home.pack.clone() {
            let mate = &mut self.monsters.all[usize::from(mate)];
            if mate.mood == Mood::Idle {
                let kind = &self.data.monsters[mate.kind];
                mate.give_chase(kind, now);
                mate.blame(player, 0);
                // 맞자마자 되받아치지는 않는다.
                mate.attack_at = mate.attack_at.max(now + kind.attack_ticks / 2);
            }
        }
    }

    /// 도발한 사람, 피해를 가장 많이 준 사람. 없으면, 먼저 공격하는 몬스터는 가장 가까운 사람.
    pub(crate) fn pick_target(&self, slot: u16) -> Option<u16> {
        let monster = &self.monsters.all[usize::from(slot)];
        let taunter = monster.statuses.taunter().and_then(|id| self.slot(id));
        if let Some(player) = taunter.filter(|&player| self.is_prey(monster, player)) {
            return Some(player);
        }
        let mut worst = None;
        for &(player, dealt) in &monster.damage {
            if worst.is_none_or(|(_, most)| dealt > most)
                && let Some(player) = self.slot(player)
                && self.is_prey(monster, player)
            {
                worst = Some((player, dealt));
            }
        }
        match worst {
            Some((player, _)) => Some(player),
            None if self.data.monsters[monster.kind].aggro_range > 0 => {
                self.nearest_prey(slot, u8::MAX)
            }
            None => None,
        }
    }

    /// 쫓을 수 있는 상대인지: 살아 있고, 마을 밖에 있고, 멀리 달아나지 않았다.
    /// 보스는 제단에서 잰 거리만 본다.
    fn is_prey(&self, monster: &Monster, slot: u16) -> bool {
        let (player, boss) = (self.player(slot), &self.data.boss);
        let near = match self.data.monsters[monster.kind].is_boss() {
            true => player.pos.distance(boss.altar()) <= boss.aim_radius,
            false => in_sight(monster.pos, player.pos),
        };
        !player.is_dead() && !zone_at(player.pos).is_safe() && near
    }

    /// 먼저 공격할 만한 가장 가까운 사람. 자기보다 안쪽 구역에 있는 사람은 건드리지 않는다.
    /// 그러지 않으면 구역 경계의 몬스터가 초급 구역의 새내기를 쫓아온다.
    fn nearest_prey(&self, slot: u16, range: u8) -> Option<u16> {
        let monster = &self.monsters.all[usize::from(slot)];
        let zone = self.data.monsters[monster.kind].zone;
        let mut nearest: Option<(u8, u16)> = None;
        for entry in self.grid.around(monster.pos) {
            let distance = entry.pos.distance(monster.pos);
            if distance <= range
                && nearest.is_none_or(|(best, _)| distance < best)
                && zone_at(entry.pos).rank() >= zone.rank()
                && self.is_prey(monster, entry.slot)
            {
                nearest = Some((distance, entry.slot));
            }
        }
        nearest.map(|(_, player)| player)
    }
}
