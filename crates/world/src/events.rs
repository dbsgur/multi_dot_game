use protocol::{ServerMsg, Wire};

use crate::view::bits;
use crate::world::World;

/// 플레이어나 몬스터의 자리 번호.
#[derive(Clone, Copy)]
pub(crate) enum Who {
    Player(u16),
    Monster(u16),
}

pub(crate) enum Audience {
    /// 본인만.
    Only(u16),
    /// 둘 중 하나라도 보이는 사람과 당사자.
    Seeing(Who, Who),
}

impl Audience {
    pub fn seeing(who: Who) -> Self {
        Self::Seeing(who, who)
    }
}

/// 이번 틱의 전투에서 생긴 일. 여러 명이 동시에 싸워도 순서가 섞이지 않게
/// 틱이 끝날 때까지 모았다가 종류별로 보낸다.
#[derive(Default)]
pub(crate) struct Events {
    pending: Vec<(Audience, ServerMsg)>,
    bytes: Vec<u8>,
    /// 받을 사람의 자리 번호를 비트로 적은 것.
    receivers: Vec<u64>,
}

impl Events {
    pub fn push(&mut self, audience: Audience, msg: ServerMsg) {
        self.pending.push((audience, msg));
    }
}

/// 한 틱 안에서 보내는 순서. `docs/combat.md`에 있다.
fn order(msg: &ServerMsg) -> u8 {
    match msg {
        ServerMsg::SkillFx { .. } => 0,
        ServerMsg::Hit { .. } => 1,
        ServerMsg::Status { .. } => 2,
        ServerMsg::Death { .. } => 3,
        ServerMsg::Reward { .. } => 4,
        ServerMsg::LevelUp { .. } => 5,
        ServerMsg::Teleport { .. } => 6,
        other => unreachable!("not a combat event: {other:?}"),
    }
}

impl World {
    /// 모아 둔 일을 순서대로 보내고, 마지막에 값이 바뀐 사람의 `Stats`를 보낸다.
    pub(crate) fn announce(&mut self) {
        let mut events = std::mem::take(&mut self.events);
        events.pending.sort_by_key(|(_, msg)| order(msg));
        for (audience, msg) in events.pending.drain(..) {
            events.bytes.clear();
            msg.put(&mut events.bytes);
            match audience {
                Audience::Only(slot) => {
                    self.player_mut(slot).out.extend_from_slice(&events.bytes);
                }
                Audience::Seeing(a, b) => {
                    self.collect_receivers(&mut events.receivers, a, b);
                    for slot in bits(&events.receivers) {
                        self.player_mut(slot).out.extend_from_slice(&events.bytes);
                    }
                }
            }
        }
        self.events = events;
        self.monsters.forget_dead();

        for player in self.players.iter_mut().flatten() {
            player.send_stats_if_changed();
        }
    }

    fn collect_receivers(&self, receivers: &mut Vec<u64>, a: Who, b: Who) {
        receivers.clear();
        receivers.resize(self.players.len().div_ceil(64), 0);
        for who in [a, b] {
            let viewers = match who {
                Who::Player(slot) => {
                    receivers[usize::from(slot / 64)] |= 1 << (slot % 64);
                    self.views.viewer_bits(slot)
                }
                Who::Monster(slot) => self.monsters.views.viewer_bits(slot),
            };
            for (all, some) in receivers.iter_mut().zip(viewers) {
                *all |= some;
            }
        }
    }
}
