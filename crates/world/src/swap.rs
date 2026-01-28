use protocol::{ServerMsg, reject, slot};

use crate::combat::SWAP;
use crate::data::ticks;
use crate::world::World;

impl World {
    /// 손에 든 무기와 예비 무기를 바꾼다. 남은 재사용 대기는 그대로 이어지고,
    /// 옛 무기로 하려던 요청은 버린다.
    pub(crate) fn swap(&mut self, slot: u16) {
        let now = self.tick + 1;
        let ms = self.data.weapons.swap_ms;
        let player = self.player_mut(slot);
        if player.is_dead() {
            return;
        }
        let code = if player.bag.in_slot(slot::SPARE).is_none() {
            reject::NO_SPARE
        } else if !player.cooldowns.is_ready(SWAP, now) {
            reject::COOLDOWN
        } else {
            player.cooldowns.cancel();
            player.cooldowns.start(SWAP, now, now + ticks(ms));
            player.bag.swap_hands();
            player.send(&ServerMsg::Cooldown { skill: SWAP, ms });
            return self.gear_changed(slot);
        };
        player.send(&ServerMsg::Reject { code });
    }
}

#[cfg(test)]
mod tests;
