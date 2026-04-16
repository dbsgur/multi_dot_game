use protocol::ServerMsg;

use crate::events::{Audience, Who};
use crate::map::Pos;
use crate::movement::SETTLE_TICKS;
use crate::output::Trace;
use crate::world::World;

/// 한 걸음에 갈 수 있는 쪽.
const WAYS: std::ops::RangeInclusive<u8> = protocol::dir::DOWN..=protocol::dir::RIGHT;

impl World {
    /// `target`으로 뛰어들 때 설 칸. 걸어서 가장 가까운 옆 칸이고, 이미 옆이면 지금 자리다.
    /// 몬스터는 지나갈 수 있지만 그 위에 서지는 않는다. 대상에게서 지금보다 멀어져야만
    /// 갈 수 있는 곳은 길이 없는 것으로 친다. 물 건너로 뛰어들지 못하게 한다.
    pub(super) fn landing(&self, slot: u16, target: Pos) -> Option<Pos> {
        let from = self.player(slot).pos;
        let far = from.distance(target);
        if far <= 1 {
            return Some(from);
        }
        let mut found = vec![from];
        let mut next = 0;
        while let Some(&at) = found.get(next) {
            next += 1;
            if at.distance(target) == 1 && self.monsters.is_open(&self.map, at) {
                return Some(at);
            }
            for to in WAYS.filter_map(|dir| at.step(dir)) {
                if to.distance(target) <= far && self.map.is_walkable(to) && !found.contains(&to) {
                    found.push(to);
                }
            }
        }
        None
    }

    /// `to`로 옮겨 간다. `target`이 있으면 그쪽을 본다. 줄 서 있던 걸음은 버린다.
    pub(super) fn leap(&mut self, slot: u16, to: Pos, target: Option<Pos>) {
        let now = self.tick;
        let player = self.player_mut(slot);
        if player.pos == to {
            return;
        }
        player.refuse_steps();
        let from = std::mem::replace(&mut player.pos, to);
        if let Some(dir) = target.and_then(|target| to.toward(target)) {
            player.dir = dir;
        }
        player.moved_at = Some(now);
        player.settle_at = Some(now + SETTLE_TICKS);
        let msg = ServerMsg::Teleport {
            id: player.id,
            x: to.x,
            y: to.y,
        };
        self.grid.relocate(slot, from, to);
        self.traces[usize::from(slot)] = Trace::Still;
        self.leapt.push(slot);
        self.events.push(Audience::seeing(Who::Player(slot)), msg);
    }

    /// 지난 틱에 뛰어든 사람의 방향을 알린다. 브라우저는 `Teleport`와 같은 틱의 `Moves`를
    /// 버리므로 한 틱 늦게 보낸다. 그 틱에 또 옮겨졌다고 알릴 사람은 한 틱 더 미룬다.
    pub(crate) fn show_landings(&mut self) {
        let now = self.tick;
        let later = std::mem::take(&mut self.leapt_away);
        for slot in std::mem::replace(&mut self.leapt, later) {
            if let Some(player) = &mut self.players[usize::from(slot)] {
                // 이 틱에 멈춘 자리를 다시 알리려던 것은 이 소식을 지우지 않게 미룬다.
                player.settle_at = Some(now + SETTLE_TICKS);
                self.traces[usize::from(slot)] = Trace::moved(player.id, player.pos, player.dir);
            }
        }
    }
}

#[cfg(test)]
mod tests;
