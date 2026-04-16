use protocol::{ServerMsg, reject};

use crate::TICKS_PER_SEC;
use crate::combat::Refusal;
use crate::events::{Audience, Who};
use crate::player::Player;
use crate::world::World;
use crate::zone::{Zone, zone_at};

/// 한 번 건너간 뒤 다시 건너갈 수 있을 때까지.
const TRAVEL_TICKS: u32 = 3 * TICKS_PER_SEC;

/// 가 본 안전지대. `zones.json`에 나오는 차례대로 비트 하나씩이고, 첫 비트는 처음 마을이라 언제나 켜져 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Visited(u8);

impl Visited {
    /// 저장된 상태. 없는 곳의 비트는 버리고, 들어선 곳 `here`는 가 본 곳으로 친다.
    pub fn restore(saved: u8, here: Zone) -> Self {
        let all = Zone::safe_ones().fold(0, |all, zone| all | bit(zone));
        Self(saved & all | bit(Zone::HOME) | bit(here))
    }

    pub fn saved(self) -> u8 {
        self.0
    }

    fn has(self, zone: Zone) -> bool {
        self.0 & bit(zone) != 0
    }

    pub fn msg(self) -> ServerMsg {
        ServerMsg::Visited { zones: self.0 }
    }
}

/// 안전지대가 아니면 0이다.
fn bit(zone: Zone) -> u8 {
    let place = Zone::safe_ones().position(|safe| safe == zone);
    place.map_or(0, |place| 1 << place)
}

impl Player {
    /// `zone`에 들어섰다. 처음 온 안전지대면 기억하고 알린다.
    pub(crate) fn visit(&mut self, zone: Zone) {
        if zone.is_safe() && !self.visited.has(zone) {
            self.visited.0 |= bit(zone);
            self.send(&self.visited.msg());
        }
    }
}

impl World {
    /// 안전지대에서, 가 본 다른 안전지대로 바로 간다.
    pub(crate) fn travel(&mut self, slot: u16, zone: u8) -> Result<(), Refusal> {
        self.check_in_town(slot)?;
        let player = self.player(slot);
        let to = Zone::numbered(zone).filter(|&to| player.visited.has(to));
        let to = to.ok_or(reject::NOT_FOUND)?;
        if to == zone_at(player.pos) {
            return Err(reject::OUT_OF_RANGE);
        }
        let now = self.tick;
        if player
            .travelled_at
            .is_some_and(|at| now < at + TRAVEL_TICKS)
        {
            return Err(reject::COOLDOWN);
        }
        self.player_mut(slot).travelled_at = Some(now);
        self.send_to(slot, to, now + 1);
        Ok(())
    }

    /// 안전지대 `zone`으로 옮긴다. 걷던 걸음은 거절한다.
    pub(crate) fn send_to(&mut self, slot: u16, zone: Zone, told_at: u32) {
        let to = self.spawn_in(zone);
        let player = self.player_mut(slot);
        player.refuse_steps();
        // 옮겼다고 알리는 틱에 걷기까지 하면 남들이 보는 자리가 한 칸 어긋난다.
        player.steps.hold_until(told_at + 1);
        let from = std::mem::replace(&mut player.pos, to);
        player.settle_at = Some(told_at + 1);
        player.visit(zone);
        let msg = ServerMsg::Teleport {
            id: player.id,
            x: to.x,
            y: to.y,
        };
        self.grid.relocate(slot, from, to);
        self.refresh_now.push(slot);
        // 방금 뛰어들어 아직 알리지 않은 방향이 이 소식과 같은 틱에 가면 버려진다.
        if told_at > self.tick
            && let Some(at) = self.leapt.iter().position(|&leapt| leapt == slot)
        {
            self.leapt_away.push(self.leapt.swap_remove(at));
        }
        self.events.push(Audience::seeing(Who::Player(slot)), msg);
    }
}

#[cfg(test)]
mod tests;
