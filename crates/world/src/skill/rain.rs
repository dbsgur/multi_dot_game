use protocol::hit_kind;

use crate::combat::Blow;
use crate::data::skill::EffectKind::Rain;
use crate::data::ticks;
use crate::events::Who;
use crate::status::Lasting;
use crate::world::World;

impl World {
    /// 비를 부른다. 첫 번째는 스킬이 그 자리에서 때리고, 뒤따르는 것도 부른 순간의 힘으로 때린다.
    pub(super) fn call_rain(&mut self, slot: u16, blow: Blow, ms: u32) {
        let now = self.tick;
        let player = self.player_mut(slot);
        let rain = Lasting {
            weapon: blow.weapon,
            ..Lasting::new(Rain, 0.0, blow.power, player.id, now, ticks(ms))
        };
        let news = player.statuses.put(rain, player.id, now);
        self.tell_status(Who::Player(slot), news);
    }

    /// 비가 지금 서 있는 자리의 화면 전체를 때린다.
    pub(crate) fn pour(&mut self, slot: u16, rain: Lasting) {
        let blow = Blow {
            weapon: rain.weapon,
            power: rain.amount,
            kind: hit_kind::SKILL,
        };
        for foe in self.monsters.hittable_on_screen(self.player(slot).pos) {
            self.hurt_monster(slot, foe, blow);
        }
    }
}

#[cfg(test)]
mod tests;
