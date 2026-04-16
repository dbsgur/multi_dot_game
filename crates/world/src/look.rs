use protocol::{ServerMsg, reject};

use crate::TICKS_PER_SEC;
use crate::combat::Refusal;
use crate::data::GameData;
use crate::events::{Audience, Who};
use crate::world::World;

/// 겉모습을 바꾼 뒤 다시 바꿀 수 있을 때까지.
const CHANGE_TICKS: u32 = TICKS_PER_SEC;

/// 사람의 겉모습. 인종, 성별, 머리, 머리 색, 옷, 옷 색을 `protocol::look`의 비트로 담는다.
/// `shared/data/looks.json`에서 고를 수 있는 것만 만들어진다. 기본값은 모든 목록의 첫 번째다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look(u32);

impl Look {
    /// 고를 수 있는 겉모습이 아니면 `None`.
    pub fn parse(bits: u32) -> Option<Self> {
        GameData::load().looks.allows(bits).then_some(Self(bits))
    }

    pub fn bits(self) -> u32 {
        self.0
    }
}

impl World {
    /// 겉모습을 바꾼다. 어디서나 되고 값은 들지 않는다. 지금과 같으면 아무 일도 없다.
    pub(crate) fn change_look(&mut self, slot: u16, bits: u32) -> Result<(), Refusal> {
        let now = self.tick;
        let look = Look::parse(bits).ok_or(reject::NOT_FOUND)?;
        let player = self.player_mut(slot);
        if player.look == look {
            return Ok(());
        }
        if player.looked_at.is_some_and(|at| now < at + CHANGE_TICKS) {
            return Err(reject::COOLDOWN);
        }
        player.look = look;
        player.looked_at = Some(now);
        let msg = ServerMsg::Look {
            id: player.id,
            look: bits,
        };
        self.events.push(Audience::seeing(Who::Player(slot)), msg);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
