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
    /// 맵에 있는 모두.
    Everyone,
    /// 둘 중 하나라도 보이는 사람과 당사자.
    Seeing(Who, Who),
}

impl Audience {
    pub fn seeing(who: Who) -> Self {
        Self::Seeing(who, who)
    }
}

/// 이번 틱에 생긴 일. 여러 명이 동시에 싸워도 순서가 섞이지 않게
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

    /// 나간 사람에게 갈 것을 버린다. 자리는 다음 사람이 바로 물려받는다.
    /// 요청을 처리하다 생긴 일은 틱이 끝나기 전에 받을 사람이 나갈 수 있다.
    pub fn forget_player(&mut self, slot: u16) {
        let gone = |who: &Who| matches!(who, Who::Player(own) if *own == slot);
        self.pending.retain_mut(|(audience, _)| match audience {
            Audience::Only(own) => *own != slot,
            Audience::Everyone => true,
            Audience::Seeing(a, b) => {
                match (gone(a), gone(b)) {
                    (true, true) => return false,
                    (true, false) => *a = *b,
                    (false, true) => *b = *a,
                    (false, false) => {}
                }
                true
            }
        });
    }
}

/// 한 틱 안에서 보내는 순서. `docs/combat.md`에 있다.
fn order(msg: &ServerMsg) -> u8 {
    match msg {
        // 뒤따르는 것은 모두 새 삶의 것으로 읽으면 되도록 맨 앞에 보낸다.
        ServerMsg::Reborn { .. } => 0,
        // 바꾼 무기로 때리는 것이 바뀌기 전의 모습으로 보이지 않게 때리는 것보다 먼저 보낸다.
        // 겉모습과 낀 장비도 같다. 새 모습으로 때린다.
        ServerMsg::Weapon { .. } | ServerMsg::Look { .. } | ServerMsg::Gear { .. } => 1,
        // 뛰어든 뒤에 때리므로 `Teleport`는 `SkillFx` 바로 뒤다. `Death` 뒤에 오면 부활로 보인다.
        ServerMsg::SkillFx { .. } | ServerMsg::Slam { .. } | ServerMsg::Teleport { .. } => 2,
        ServerMsg::Hit { .. } => 3,
        ServerMsg::Status { .. } => 4,
        ServerMsg::Death { .. } => 5,
        ServerMsg::Reward { .. } => 6,
        ServerMsg::LevelUp { .. } => 7,
        ServerMsg::Inventory { .. } => 8,
        ServerMsg::Loot { .. } | ServerMsg::AutoSold { .. } | ServerMsg::Enhanced { .. } => 9,
        ServerMsg::Focus { .. } => 10,
        ServerMsg::Boons { .. } | ServerMsg::Boss { .. } | ServerMsg::BossPoints { .. } => 11,
        other => unreachable!("not an event: {other:?}"),
    }
}

impl World {
    /// 모아 둔 일을 순서대로 보내고, 마지막에 값이 바뀐 사람의 `Stats`를 보낸다.
    pub(crate) fn announce(&mut self) {
        let mut events = std::mem::take(&mut self.events);
        for (slot, player) in (0..).zip(&mut self.players) {
            if let Some(player) = player {
                let news = [player.bag.take_news(), player.focus.take_news()];
                for msg in news.into_iter().flatten() {
                    events.push(Audience::Only(slot), msg);
                }
            }
        }
        events.pending.sort_by_key(|(_, msg)| order(msg));
        for (audience, msg) in events.pending.drain(..) {
            events.bytes.clear();
            msg.put(&mut events.bytes);
            match audience {
                Audience::Only(slot) => {
                    self.player_mut(slot).out.extend_from_slice(&events.bytes);
                }
                Audience::Everyone => {
                    for player in self.players.iter_mut().flatten() {
                        player.out.extend_from_slice(&events.bytes);
                    }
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
