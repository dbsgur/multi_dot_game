use std::collections::HashMap;

use protocol::{ClientMsg, PROTOCOL_VERSION, ServerMsg, Wire, player_flag};

use crate::TICKS_PER_SEC;
use crate::chat::ChatLimiter;
use crate::grid::Grid;
use crate::ids::IdPool;
use crate::map::{Map, Pos};
use crate::movement::{Step, StepQueue};
use crate::output::{Output, Trace, new_frame, reset, stamp};
use crate::rng::Rng;
use crate::view::{VIEW_CAP, VIEW_PERIOD, Views};
use crate::words::WordFilter;

pub struct Config {
    /// 동시에 들어올 수 있는 인원. 시야 표가 이 값의 제곱에 비례하는 메모리를 쓴다.
    pub max_players: u16,
    pub seed: u64,
}

/// 저장되는 캐릭터 상태.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterSave {
    pub name: String,
    pub job: u8,
    pub level: u8,
    /// 지금 레벨에서 쌓은 경험치.
    pub exp: u32,
    /// 최대치보다 크면 들어올 때 최대치로 맞춘다.
    pub hp: u16,
    pub mp: u16,
    pub guest: bool,
    pub admin: bool,
    /// 아직 한 번도 들어온 적이 없으면 `None`이고, 마을에서 시작한다.
    pub pos: Option<Pos>,
    pub dir: u8,
}

impl CharacterSave {
    pub fn new_guest(name: String, job: u8) -> Self {
        Self {
            name,
            job,
            level: 1,
            exp: 0,
            hp: u16::MAX,
            mp: u16::MAX,
            guest: true,
            admin: false,
            pos: None,
            dir: protocol::dir::DOWN,
        }
    }
}

pub(crate) struct Player {
    pub id: u16,
    pub name: String,
    pub job: u8,
    pub level: u8,
    pub exp: u32,
    pub hp: u16,
    pub mp: u16,
    pub guest: bool,
    pub admin: bool,
    pub pos: Pos,
    pub dir: u8,
    pub steps: StepQueue,
    /// 이 틱까지 그대로 서 있으면 마지막 위치를 한 번 더 알린다.
    pub settle_at: Option<u32>,
    pub chat: ChatLimiter,
    /// 다음 틱에 보낼 프레임.
    pub out: Vec<u8>,
}

impl Player {
    pub fn send(&mut self, msg: &ServerMsg) {
        msg.put(&mut self.out);
    }

    fn enter_msg(&self) -> ServerMsg {
        ServerMsg::EnterPlayer {
            id: self.id,
            x: self.pos.x,
            y: self.pos.y,
            dir: self.dir,
            job: self.job,
            level: self.level,
            hp_pct: 100,
            weapon: 0,
            flags: if self.admin { player_flag::ADMIN } else { 0 },
            name: self.name.clone(),
        }
    }

    fn save(&self) -> CharacterSave {
        CharacterSave {
            name: self.name.clone(),
            job: self.job,
            level: self.level,
            exp: self.exp,
            hp: self.hp,
            mp: self.mp,
            guest: self.guest,
            admin: self.admin,
            pos: Some(self.pos),
            dir: self.dir,
        }
    }
}

const NO_SLOT: u16 = u16::MAX;
/// 나간 사람의 [`Limits`]를 기억하는 시간. 가장 긴 제한보다 짧으면 안 된다.
const REMEMBER_TICKS: u32 = 10 * TICKS_PER_SEC;

/// 너무 자주 하지 못하게 막는 상태. 나갔다 바로 들어와도 이어진다.
#[derive(Default)]
struct Limits {
    chat: ChatLimiter,
    /// [`StepQueue::ready_at`]
    step_ready_at: u32,
}

/// 맵 하나의 모든 상태.
///
/// 플레이어는 "자리 번호"(slot)로 빽빽하게 저장한다. 자리는 빈 것부터 바로 다시 쓰지만,
/// 밖으로 나가는 번호(id)는 `IdPool`이 따로 관리한다.
pub struct World {
    pub(crate) tick: u32,
    pub(crate) map: Map,
    pub(crate) players: Vec<Option<Player>>,
    pub(crate) grid: Grid,
    pub(crate) views: Views,
    /// 자리 번호별로 이번 틱의 이동.
    pub(crate) traces: Vec<Trace>,
    pub(crate) words: WordFilter,
    /// 지난 틱 뒤에 들어와 아직 보이는 목록이 없는 자리.
    joined: Vec<u16>,
    /// 방금 나간 사람의 이름별로, 나간 틱과 제한 상태.
    departed: HashMap<String, (u32, Limits)>,
    rng: Rng,
    ids: IdPool,
    slot_of: Vec<u16>,
    free_slots: Vec<u16>,
    moves: Vec<u8>,
    settled: Vec<u8>,
}

impl World {
    pub fn new(config: Config, map: Map) -> Self {
        let capacity = usize::from(config.max_players);
        Self {
            tick: 0,
            map,
            players: (0..capacity).map(|_| None).collect(),
            grid: Grid::new(capacity),
            views: Views::new(capacity, capacity, VIEW_CAP),
            traces: vec![Trace::Still; capacity],
            words: WordFilter::default(),
            joined: Vec::new(),
            departed: HashMap::new(),
            rng: Rng::new(config.seed),
            ids: IdPool::new(),
            slot_of: vec![NO_SLOT; usize::from(u16::MAX) + 1],
            free_slots: (0..config.max_players).rev().collect(),
            moves: Vec::new(),
            settled: Vec::new(),
        }
    }

    pub fn online(&self) -> usize {
        self.players.len() - self.free_slots.len()
    }

    /// 마지막으로 끝난 틱.
    pub fn current_tick(&self) -> u32 {
        self.tick
    }

    /// 캐릭터를 맵에 넣고 번호를 돌려준다. 자리가 없으면 `None`.
    pub fn join(&mut self, save: CharacterSave) -> Option<u16> {
        let slot = self.free_slots.pop()?;
        let id = self.ids.take().expect("more ids than slots");
        let pos = save
            .pos
            .filter(|&pos| self.map.is_walkable(pos))
            .unwrap_or_else(|| {
                let spawns = self.map.spawns();
                spawns[self.rng.below(spawns.len())]
            });

        let limits = self
            .departed
            .remove(&save.name)
            .map_or_else(Limits::default, |(_, limits)| limits);

        let mut player = Player {
            id,
            name: save.name,
            job: save.job,
            level: save.level,
            exp: save.exp,
            hp: save.hp,
            mp: save.mp,
            guest: save.guest,
            admin: save.admin,
            pos,
            dir: save.dir,
            steps: StepQueue::new(limits.step_ready_at),
            settle_at: None,
            chat: limits.chat,
            out: new_frame(),
        };
        player.send(&ServerMsg::Welcome {
            version: PROTOCOL_VERSION,
            self_id: id,
            map_hash: self.map.hash(),
            x: pos.x,
            y: pos.y,
            dir: player.dir,
            job: player.job,
            guest: player.guest,
            admin: player.admin,
            name: player.name.clone(),
        });

        self.players[usize::from(slot)] = Some(player);
        self.slot_of[usize::from(id)] = slot;
        self.grid.insert(slot, pos);
        self.joined.push(slot);
        Some(id)
    }

    /// 캐릭터를 맵에서 빼고 저장할 상태를 돌려준다.
    pub fn leave(&mut self, id: u16) -> Option<CharacterSave> {
        let slot = self.slot(id)?;
        let player = self.players[usize::from(slot)].take()?;
        self.grid.remove(slot, player.pos);
        self.views.remove_viewer(slot);
        self.views.remove_target(slot, |viewer| {
            if let Some(viewer) = &mut self.players[usize::from(viewer)] {
                viewer.send(&ServerMsg::Leave { ids: vec![id] });
            }
        });
        self.slot_of[usize::from(id)] = NO_SLOT;
        self.free_slots.push(slot);
        self.ids.give_back(id);
        let save = player.save();
        let limits = Limits {
            step_ready_at: player.steps.ready_at(),
            chat: player.chat,
        };
        self.departed.insert(player.name, (self.tick, limits));
        Some(save)
    }

    /// 지금 저장할 상태.
    pub fn save(&self, id: u16) -> Option<CharacterSave> {
        let slot = self.slot(id)?;
        self.players[usize::from(slot)].as_ref().map(Player::save)
    }

    /// 클라이언트의 요청. 맵에 없는 번호와 아직 지원하지 않는 요청은 무시한다.
    pub fn handle(&mut self, id: u16, msg: ClientMsg) {
        let Some(slot) = self.slot(id) else {
            return;
        };
        match msg {
            ClientMsg::Step { seq, dir } => self.queue_step(slot, Step { seq, dir }),
            ClientMsg::Chat { text } => self.say(slot, &text),
            _ => {}
        }
    }

    /// 0.1초를 진행하고, 맵에 있는 사람마다 `sink`를 한 번씩 부른다.
    pub fn tick(&mut self, mut sink: impl FnMut(u16, Output<'_>)) {
        self.tick += 1;
        self.advance_steps();
        // 이동 뒤에 계산해야 `Enter*`의 좌표가 이 프레임의 틱과 맞는다.
        for slot in 0..self.players.len() as u16 {
            if (self.tick + u32::from(slot)).is_multiple_of(VIEW_PERIOD) {
                self.refresh_view(slot);
            }
        }
        for slot in std::mem::take(&mut self.joined) {
            self.refresh_view(slot);
        }
        if self.tick.is_multiple_of(REMEMBER_TICKS) {
            let now = self.tick;
            self.departed
                .retain(|_, (at, _)| now - *at < REMEMBER_TICKS);
        }

        for (slot, player) in self.players.iter_mut().enumerate() {
            let Some(player) = player else {
                continue;
            };
            self.moves.clear();
            self.settled.clear();
            for &target in self.views.visible(slot as u16) {
                match &self.traces[usize::from(target)] {
                    Trace::Still => {}
                    Trace::Moved(record) => self.moves.extend_from_slice(record),
                    Trace::Settled(record) => self.settled.extend_from_slice(record),
                }
            }
            stamp(&mut player.out, self.tick);
            sink(
                player.id,
                Output {
                    reliable: &player.out,
                    moves: &self.moves,
                    settled: &self.settled,
                },
            );
            reset(&mut player.out);
        }
        self.traces.fill(Trace::Still);
    }

    pub(crate) fn player_mut(&mut self, slot: u16) -> &mut Player {
        self.players[usize::from(slot)]
            .as_mut()
            .expect("slot is occupied")
    }

    fn slot(&self, id: u16) -> Option<u16> {
        Some(self.slot_of[usize::from(id)]).filter(|&slot| slot != NO_SLOT)
    }

    /// 보이는 목록을 다시 계산하고 달라진 것을 본인에게 알린다. 빈자리면 아무 일도 없다.
    fn refresh_view(&mut self, slot: u16) {
        let Some(player) = &self.players[usize::from(slot)] else {
            return;
        };
        self.views.refresh(&self.grid, slot, player.pos, Some(slot));
        if self.views.entered.is_empty() && self.views.left.is_empty() {
            return;
        }

        let mut out = std::mem::take(&mut self.player_mut(slot).out);
        let seen = |slot: &u16| {
            self.players[usize::from(*slot)]
                .as_ref()
                .expect("only present players are visible")
        };
        if !self.views.left.is_empty() {
            let ids = self.views.left.iter().map(|slot| seen(slot).id).collect();
            ServerMsg::Leave { ids }.put(&mut out);
        }
        for slot in &self.views.entered {
            seen(slot).enter_msg().put(&mut out);
        }
        self.player_mut(slot).out = out;
    }
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
