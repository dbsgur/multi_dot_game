use protocol::{reject, slot};

use crate::combat::Refusal;
use crate::player::Player;
use crate::world::World;

impl Player {
    /// `now`에 싸우는 중인지. 때린 것뿐 아니라 맞은 것도 싸운 것이다.
    fn is_fighting(&self, now: u32) -> bool {
        now < self.cooldowns.calm_at.max(self.regen.hp_from)
    }
}

impl World {
    /// 살아 있을 때만 되는 요청을 바로 처리하고, 받아들이지 못하면 이유를 알린다.
    pub(crate) fn answer(
        &mut self,
        slot: u16,
        request: impl FnOnce(&mut Self) -> Result<(), Refusal>,
    ) {
        if !self.player(slot).is_dead()
            && let Err(code) = request(self)
        {
            self.refuse(slot, code);
        }
    }

    /// 장비를 `to` 칸에 낀다. 그 칸에 있던 것과 자리를 바꾸므로 가방이 가득 차 있어도 된다.
    pub(crate) fn equip(&mut self, slot: u16, uid: u32, to: u8) -> Result<(), Refusal> {
        let now = self.tick + 1;
        let player = self.player(slot);
        let stack = player.bag.get(uid).ok_or(reject::NOT_FOUND)?;
        let gear = self.data.item(stack.item).ok_or(reject::NOT_FOUND)?;
        if !gear.fits(to) || !player.boons.opens(to) {
            return Err(reject::NOT_FOUND);
        }
        if stack.slot == to {
            return Ok(());
        }
        // 이미 낀 무기는 손과 다른 칸 사이에서만 옮기고, 그 칸을 골라 바꾸는 것과 같다.
        match (stack.slot, to) {
            (slot::BAG, _) => {}
            (slot::MAIN, other) | (other, slot::MAIN) => {
                self.swap(slot, other);
                return Ok(());
            }
            _ => return Err(reject::NOT_FOUND),
        }
        if !player.boons.lets_wear(player.level, gear.level) {
            return Err(reject::LEVEL_TOO_LOW);
        }
        if player.is_fighting(now) {
            return Err(reject::IN_COMBAT);
        }
        let player = self.player_mut(slot);
        player.bag.put(uid, to);
        if to == slot::MAIN {
            // 옛 무기로 하려던 요청이다.
            player.cooldowns.cancel();
        }
        self.gear_changed(slot);
        Ok(())
    }

    /// 낀 장비를 가방에 넣는다. 손에 든 무기는 다른 무기와 바꿀 수만 있다.
    pub(crate) fn unequip(&mut self, slot: u16, uid: u32) -> Result<(), Refusal> {
        let now = self.tick + 1;
        let player = self.player_mut(slot);
        let stack = player.bag.get(uid).ok_or(reject::NOT_FOUND)?;
        if matches!(stack.slot, slot::BAG | slot::MAIN) {
            return Err(reject::NOT_FOUND);
        }
        if player.is_fighting(now) {
            return Err(reject::IN_COMBAT);
        }
        if player.bag.is_full() {
            return Err(reject::INVENTORY_FULL);
        }
        player.bag.put(uid, slot::BAG);
        self.gear_changed(slot);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
