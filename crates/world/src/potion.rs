use protocol::{ServerMsg, reject};

use crate::combat::Refusal;
use crate::data::{floor, ticks};
use crate::world::World;

/// `Cooldown.skill`에서 물약을 뜻하는 번호.
const HP_POTION: u8 = 254;
const MP_POTION: u8 = 255;

impl World {
    /// 물약을 마신다. `kind`는 0이면 체력, 1이면 마력. 두 물약의 재사용 대기는 따로 센다.
    pub(crate) fn use_potion(&mut self, slot: u16, kind: u8) -> Result<(), Refusal> {
        let now = self.tick + 1;
        let rules = &self.data.shop.potion;
        let player = self.player_mut(slot);
        let before = (player.hp, player.hp_pct());
        let (cooldown, owned, filled, max) = match kind {
            0 => {
                let max = player.stats.max_hp;
                (HP_POTION, &mut player.hp_potion, &mut player.hp, max)
            }
            1 => {
                let max = player.stats.max_mp;
                (MP_POTION, &mut player.mp_potion, &mut player.mp, max)
            }
            _ => return Err(reject::NOT_FOUND),
        };
        if *owned == 0 {
            return Err(reject::NO_POTION);
        }
        if *filled >= max {
            return Err(reject::ALREADY_FULL);
        }
        if !player.cooldowns.is_ready(cooldown, now) {
            return Err(reject::COOLDOWN);
        }
        *owned -= 1;
        let healed = floor(f64::from(max) * rules.heal_ratio).max(1);
        *filled = (u32::from(*filled) + healed).min(max.into()) as u16;
        let ms = rules.cooldown_ms;
        player.cooldowns.start(cooldown, now, now + ticks(ms));
        player.send(&ServerMsg::Cooldown {
            skill: cooldown,
            ms,
        });
        self.show_recovery(slot, slot, before);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
