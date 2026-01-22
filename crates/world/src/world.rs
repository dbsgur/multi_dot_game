use std::collections::HashMap;

use protocol::{ClientMsg, PROTOCOL_VERSION, ServerMsg, Wire};

use crate::TICKS_PER_SEC;
use crate::chat::ChatLimiter;
use crate::combat::{ATTACK, Cooldowns, skill_action};
use crate::data::GameData;
use crate::events::Events;
use crate::grid::Grid;
use crate::growth::{MAX_LEVEL, exp_need};
use crate::ids::IdPool;
use crate::map::{Map, Pos};
use crate::monster::Monsters;
use crate::movement::{Step, StepQueue};
use crate::output::{Output, Trace, new_frame, reset, stamp};
use crate::path::PathFinder;
use crate::player::{CharacterSave, Player};
use crate::rng::Rng;
use crate::spawn::{self, Home};
use crate::view::{VIEW_CAP, VIEW_PERIOD, Views};
use crate::vitals::Regen;
use crate::words::WordFilter;

pub struct Config {
    /// 동시에 들어올 수 있는 인원. 시야 표가 이 값의 제곱에 비례하는 메모리를 쓴다.
    pub max_players: u16,
    pub seed: u64,
}

pub(crate) const NO_SLOT: u16 = u16::MAX;
/// 나간 사람의 [`Limits`]를 기억하는 시간. 가장 긴 제한보다 짧으면 안 된다.
pub(crate) const REMEMBER_TICKS: u32 = 30 * TICKS_PER_SEC;

/// 너무 자주 하지 못하게 막는 상태. 나갔다 바로 들어와도 이어진다.
#[derive(Default)]
struct Limits {
    chat: ChatLimiter,
    /// [`StepQueue::ready_at`]
    step_ready_at: u32,
    cooldowns: Cooldowns,
    /// [`Regen::hp_from`]
    regen_hp_from: u32,
}

/// 맵 하나의 모든 상태.
///
/// 플레이어와 몬스터는 각자 "자리 번호"(slot)로 빽빽하게 저장한다. 자리는 바로 다시 쓰지만,
/// 밖으로 나가는 번호(id)는 `IdPool`이 따로 관리하고 둘이 나눠 쓴다.
pub struct World {
    pub(crate) tick: u32,
    pub(crate) map: Map,
    pub(crate) data: GameData,
    pub(crate) players: Vec<Option<Player>>,
    pub(crate) grid: Grid,
    pub(crate) views: Views,
    /// 자리 번호별로 이번 틱의 이동.
    pub(crate) traces: Vec<Trace>,
    pub(crate) monsters: Monsters,
    pub(crate) events: Events,
    pub(crate) paths: PathFinder,
    pub(crate) words: WordFilter,
    /// 방금 들어오거나 부활해서, 차례를 기다리지 않고 이번 틱에 보이는 목록을 계산할 자리.
    pub(crate) refresh_now: Vec<u16>,
    /// 방금 나간 사람의 이름별로, 나간 틱과 제한 상태.
    departed: HashMap<String, (u32, Limits)>,
    pub(crate) rng: Rng,
    pub(crate) ids: IdPool,
    slot_of: Vec<u16>,
    free_slots: Vec<u16>,
    moves: Vec<u8>,
    settled: Vec<u8>,
}

impl World {
    pub fn new(config: Config, map: Map) -> Self {
        let data = GameData::load();
        let mut rng = Rng::new(config.seed);
        let homes = spawn::place(&map, &data.monsters, &mut rng);
        Self::with_monsters(config.max_players, map, data, homes, rng)
    }

    fn with_monsters(
        max_players: u16,
        map: Map,
        data: GameData,
        homes: Vec<Home>,
        rng: Rng,
    ) -> Self {
        let capacity = usize::from(max_players);
        assert!(
            capacity + homes.len() <= usize::from(u16::MAX),
            "not enough ids for everyone"
        );
        Self {
            tick: 0,
            map,
            data,
            players: (0..capacity).map(|_| None).collect(),
            grid: Grid::new(capacity),
            views: Views::new(capacity, capacity, VIEW_CAP),
            traces: vec![Trace::Still; capacity],
            monsters: Monsters::new(capacity, homes),
            events: Events::default(),
            paths: PathFinder::new(),
            words: WordFilter::default(),
            refresh_now: Vec::new(),
            departed: HashMap::new(),
            rng,
            ids: IdPool::new(),
            slot_of: vec![NO_SLOT; usize::from(u16::MAX) + 1],
            free_slots: (0..max_players).rev().collect(),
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

    /// 캐릭터를 맵에 넣고 번호를 돌려준다. 자리가 없거나 없는 직업이면 `None`.
    pub fn join(&mut self, save: CharacterSave) -> Option<u16> {
        let level = save.level.clamp(1, MAX_LEVEL);
        let stats = self.data.jobs.get(usize::from(save.job))?.stats(level);
        let slot = self.free_slots.pop()?;
        let id = self.ids.take().expect("more ids than slots");
        let died = save.hp == 0;
        let pos = save
            .pos
            .filter(|&pos| self.map.is_walkable(pos) && !died)
            .unwrap_or_else(|| self.town_spawn());

        let limits = self
            .departed
            .remove(&save.name)
            .map_or_else(Limits::default, |(_, limits)| limits);

        let mut player = Player {
            id,
            name: save.name,
            job: save.job,
            level,
            exp: match level {
                MAX_LEVEL => 0,
                _ => save.exp.min(exp_need(level) - 1),
            },
            stats,
            hp: save.hp.min(stats.max_hp),
            mp: save.mp.min(stats.max_mp),
            guest: save.guest,
            admin: save.admin,
            pos,
            dir: save.dir,
            steps: StepQueue::new(limits.step_ready_at),
            settle_at: None,
            chat: limits.chat,
            cooldowns: limits.cooldowns,
            regen: Regen::new(self.tick, limits.regen_hp_from),
            guard: None,
            revive_at: None,
            sent_stats: None,
            out: new_frame(),
        };
        if died {
            player.fill();
        }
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
        player.send_stats_if_changed();

        self.players[usize::from(slot)] = Some(player);
        self.slot_of[usize::from(id)] = slot;
        self.grid.insert(slot, pos);
        self.refresh_now.push(slot);
        Some(id)
    }

    /// 캐릭터를 맵에서 빼고 저장할 상태를 돌려준다.
    pub fn leave(&mut self, id: u16) -> Option<CharacterSave> {
        let slot = self.slot(id)?;
        let player = self.players[usize::from(slot)].take()?;
        self.grid.remove(slot, player.pos);
        self.views.remove_viewer(slot);
        self.monsters.views.remove_viewer(slot);
        self.monsters.forget_player(id);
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
            cooldowns: player.cooldowns.carried_over(),
            regen_hp_from: player.regen.hp_from,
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
            ClientMsg::Attack { target } => self.ask_action(slot, ATTACK, target),
            ClientMsg::Skill {
                slot: index,
                target,
            } => self.ask_action(slot, skill_action(index.into()), target),
            _ => {}
        }
    }

    /// 0.1초를 진행하고, 맵에 있는 사람마다 `sink`를 한 번씩 부른다.
    pub fn tick(&mut self, mut sink: impl FnMut(u16, Output<'_>)) {
        self.tick += 1;
        self.advance_steps();
        self.update_vitals();
        self.run_actions();
        self.run_monsters();
        self.announce();
        // 이동 뒤에 계산해야 `Enter*`의 좌표가 이 프레임의 틱과 맞는다.
        for slot in 0..self.players.len() as u16 {
            if (self.tick + u32::from(slot)).is_multiple_of(VIEW_PERIOD) {
                self.refresh_view(slot);
            }
        }
        for slot in std::mem::take(&mut self.refresh_now) {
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
            let slot = slot as u16;
            for (views, traces) in [
                (&self.views, &self.traces),
                (&self.monsters.views, &self.monsters.traces),
            ] {
                for &target in views.visible(slot) {
                    match &traces[usize::from(target)] {
                        Trace::Still => {}
                        Trace::Moved(record) => self.moves.extend_from_slice(record),
                        Trace::Settled(record) => self.settled.extend_from_slice(record),
                    }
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
        self.monsters.traces.fill(Trace::Still);
    }

    /// 처음 들어오거나 부활할 때 설 자리.
    pub(crate) fn town_spawn(&mut self) -> Pos {
        let spawns = self.map.spawns();
        spawns[self.rng.below(spawns.len())]
    }

    pub(crate) fn player(&self, slot: u16) -> &Player {
        self.players[usize::from(slot)]
            .as_ref()
            .expect("slot is occupied")
    }

    pub(crate) fn player_mut(&mut self, slot: u16) -> &mut Player {
        self.players[usize::from(slot)]
            .as_mut()
            .expect("slot is occupied")
    }

    /// 접속해 있는 플레이어의 자리 번호.
    pub(crate) fn slot(&self, id: u16) -> Option<u16> {
        Some(self.slot_of[usize::from(id)]).filter(|&slot| slot != NO_SLOT)
    }

    /// 보이는 목록을 다시 계산하고 달라진 것을 본인에게 알린다. 빈자리면 아무 일도 없다.
    fn refresh_view(&mut self, slot: u16) {
        let Some(player) = &self.players[usize::from(slot)] else {
            return;
        };
        let at = player.pos;
        self.views.refresh(&self.grid, slot, at, Some(slot));
        self.monsters
            .views
            .refresh(&self.monsters.grid, slot, at, None);

        let mut out = std::mem::take(&mut self.player_mut(slot).out);
        let monster = |slot: u16| &self.monsters.all[usize::from(slot)];
        let seen = &self.monsters.views;

        let gone_players = self.views.left.iter().map(|&slot| self.player(slot).id);
        let gone_monsters = seen.left.iter().map(|&slot| monster(slot).id);
        let ids: Vec<u16> = gone_players.chain(gone_monsters).collect();
        if !ids.is_empty() {
            ServerMsg::Leave { ids }.put(&mut out);
        }
        for &slot in &self.views.entered {
            self.player(slot).enter_msg().put(&mut out);
        }
        for &slot in &seen.entered {
            let monster = monster(slot);
            let kind = &self.data.monsters[monster.kind];
            monster.enter_msg(kind).put(&mut out);
        }
        self.player_mut(slot).out = out;
    }
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
