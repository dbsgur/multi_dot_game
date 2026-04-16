use protocol::{ClientMsg, ServerMsg, Wire};

use crate::boss::BossFight;
use crate::chat::TalkLogs;
use crate::data::GameData;
use crate::entry::{Names, REMEMBER_TICKS};
use crate::events::Events;
use crate::grid::Grid;
use crate::ids::IdPool;
use crate::map::{Map, Pos};
use crate::monster::Monsters;
use crate::movement::Step;
use crate::output::{Output, Trace, reset, stamp};
use crate::path::PathFinder;
use crate::player::Player;
use crate::rng::Rng;
use crate::spawn::{self, Home};
use crate::view::{VIEW_CAP, Views, view_period};
use crate::words::WordFilter;
use crate::zone::Zone;

pub struct Config {
    /// 동시에 들어올 수 있는 인원. 시야 표가 이 값의 제곱에 비례하는 메모리를 쓴다.
    pub max_players: u16,
    pub seed: u64,
    /// 보스가 처음 나타날 때까지의 틱 수. 없으면 정해진 간격(30분)을 따른다.
    pub boss_first_ticks: Option<u32>,
}

pub(crate) const NO_SLOT: u16 = u16::MAX;

/// 맵 하나의 모든 상태.
///
/// 플레이어와 몬스터는 각자 "자리 번호"(slot)로 빽빽하게 저장한다. 자리는 바로 다시 쓰지만,
/// 밖으로 나가는 번호(id)는 `IdPool`이 따로 관리하고 둘이 나눠 쓴다.
pub struct World {
    pub(crate) tick: u32,
    pub(crate) map: Map,
    pub(crate) data: &'static GameData,
    pub(crate) players: Vec<Option<Player>>,
    pub(crate) grid: Grid,
    pub(crate) views: Views,
    /// 자리 번호별로 이번 틱의 이동.
    pub(crate) traces: Vec<Trace>,
    pub(crate) monsters: Monsters,
    pub(crate) boss: BossFight,
    pub(crate) events: Events,
    pub(crate) paths: PathFinder,
    pub(crate) words: WordFilter,
    /// 방금 들어오거나 부활해서, 차례를 기다리지 않고 이번 틱에 보이는 목록을 계산할 자리.
    pub(crate) refresh_now: Vec<u16>,
    /// 이번 틱에 뛰어든 자리.
    pub(crate) leapt: Vec<u16>,
    /// 뛰어든 바로 뒤에 다른 곳으로 옮겨져, 보는 쪽을 한 틱 더 있다가 알릴 자리.
    pub(crate) leapt_away: Vec<u16>,
    pub(crate) names: Names,
    pub(crate) talks: TalkLogs,
    pub(crate) rng: Rng,
    pub(crate) ids: IdPool,
    pub(crate) slot_of: Vec<u16>,
    pub(crate) free_slots: Vec<u16>,
    moves: Vec<u8>,
    settled: Vec<u8>,
}

impl World {
    pub fn new(config: Config, map: Map) -> Self {
        let mut rng = Rng::new(config.seed);
        let data = GameData::load();
        let homes = spawn::place(&map, data, &mut rng);
        let mut world = Self::with_monsters(config.max_players, map, data, homes, rng);
        if let Some(ticks) = config.boss_first_ticks {
            world.boss.comes_after(ticks);
        }
        world
    }

    fn with_monsters(
        max_players: u16,
        map: Map,
        data: &'static GameData,
        mut homes: Vec<Home>,
        rng: Rng,
    ) -> Self {
        let capacity = usize::from(max_players);
        let boss = BossFight::new(homes.len() as u16, data);
        homes.push(boss.home(data));
        assert!(
            capacity + homes.len() <= usize::from(u16::MAX),
            "not enough ids for everyone"
        );
        let mut monsters = Monsters::new(capacity, homes);
        monsters.views.always = Some(boss.slot);
        Self {
            tick: 0,
            map,
            data,
            players: (0..capacity).map(|_| None).collect(),
            grid: Grid::new(capacity),
            views: Views::new(capacity, capacity, VIEW_CAP),
            traces: vec![Trace::Still; capacity],
            monsters,
            boss,
            events: Events::default(),
            paths: PathFinder::new(),
            words: WordFilter::default(),
            refresh_now: Vec::new(),
            leapt: Vec::new(),
            leapt_away: Vec::new(),
            names: Names::default(),
            talks: TalkLogs::default(),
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

    /// 클라이언트의 요청. 맵에 없는 번호는 무시한다. 접속과 신고, 운영자의 명령은
    /// 서버가 먼저 처리하므로 여기까지 오지 않는다.
    pub fn handle(&mut self, id: u16, msg: ClientMsg) {
        let Some(slot) = self.slot(id) else {
            return;
        };
        match msg {
            ClientMsg::Step { seq, dir } => self.queue_step(slot, Step { seq, dir }),
            ClientMsg::Chat { text } => self.say(slot, &text),
            ClientMsg::Attack { target } => self.ask_attack(slot, target),
            ClientMsg::Skill { skill, target } => self.ask_skill(slot, skill, target),
            ClientMsg::Swap { slot: from } => self.swap(slot, from),
            ClientMsg::Block { name, on } => self.block(slot, &name, on),
            ClientMsg::Equip { uid, slot: to } => self.answer(slot, |w| w.equip(slot, uid, to)),
            ClientMsg::Unequip { uid } => self.answer(slot, |w| w.unequip(slot, uid)),
            ClientMsg::Buy { entry, count } => self.answer(slot, |w| w.buy(slot, entry, count)),
            ClientMsg::Sell { uid } => self.answer(slot, |w| w.sell(slot, uid)),
            ClientMsg::Enhance { uid } => self.answer(slot, |w| w.enhance(slot, uid)),
            ClientMsg::UsePotion { kind } => self.answer(slot, |w| w.use_potion(slot, kind)),
            ClientMsg::Travel { zone } => self.answer(slot, |w| w.travel(slot, zone)),
            ClientMsg::Look { look } => self.answer(slot, |w| w.change_look(slot, look)),
            ClientMsg::Rebirth { boon, weapon } => {
                self.answer(slot, |w| w.rebirth(slot, boon, weapon));
            }
            // 나머지를 `_`로 받으면 새 요청을 빠뜨려도 컴파일된다.
            ClientMsg::Hello { .. } | ClientMsg::Ping { .. } | ClientMsg::Report { .. } => {}
        }
    }

    /// 0.1초를 진행하고, 맵에 있는 사람마다 `sink`를 한 번씩 부른다.
    pub fn tick(&mut self, mut sink: impl FnMut(u16, Output<'_>)) {
        self.tick += 1;
        self.show_landings();
        self.advance_steps();
        // 끝난 약화가 비에 한 번 더 듣지 않게 몬스터의 효과부터 지운다.
        self.update_ailments();
        self.update_vitals();
        self.run_actions();
        self.run_monsters();
        self.run_boss();
        self.announce();
        // 이동 뒤에 계산해야 `Enter*`의 좌표가 이 프레임의 틱과 맞는다.
        for slot in 0..self.players.len() as u16 {
            if self.views_again(slot) {
                self.refresh_view(slot);
            }
        }
        for slot in std::mem::take(&mut self.refresh_now) {
            self.refresh_view(slot);
        }
        if self.tick.is_multiple_of(REMEMBER_TICKS) {
            self.names.forget_old(self.tick);
            self.talks.forget_old(self.tick);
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

    /// 안전지대 `zone`에 나타날 자리.
    pub(crate) fn spawn_in(&mut self, zone: Zone) -> Pos {
        let spawns = self.map.spawns(zone);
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

    /// `center`에서 `radius` 안에 있는 사람들. 쓰러진 사람도 들어 있다.
    pub(crate) fn anyone_within(&self, center: Pos, radius: u8) -> impl Iterator<Item = u16> {
        let near = self.grid.around(center);
        near.filter(move |entry| entry.pos.distance(center) <= radius)
            .map(|entry| entry.slot)
    }

    /// `center`에서 `radius` 안에 살아 있는 사람들.
    pub(crate) fn people_within(&self, center: Pos, radius: u8) -> Vec<u16> {
        let near = self.anyone_within(center, radius);
        near.filter(|&slot| !self.player(slot).is_dead()).collect()
    }

    /// 접속해 있는 플레이어의 자리 번호.
    pub(crate) fn slot(&self, id: u16) -> Option<u16> {
        Some(self.slot_of[usize::from(id)]).filter(|&slot| slot != NO_SLOT)
    }

    /// 보이는 목록을 다시 계산하고 달라진 것을 본인에게 알린다. 빈자리면 아무 일도 없다.
    /// 이번 틱이 `slot`의 보이는 목록을 다시 계산할 차례인지. 사람마다 틱을 엇갈려 한꺼번에 몰리지 않는다.
    pub(crate) fn views_again(&self, slot: u16) -> bool {
        self.players[usize::from(slot)]
            .as_ref()
            .is_some_and(|player| {
                let period = view_period(player.boons.step_ms());
                (self.tick + u32::from(slot)).is_multiple_of(period)
            })
    }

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
            let player = self.player(slot);
            player.enter_msg().put(&mut out);
            for msg in player.statuses.msgs(player.id, self.tick) {
                msg.put(&mut out);
            }
        }
        for &slot in &seen.entered {
            let monster = monster(slot);
            let kind = &self.data.monsters[monster.kind];
            monster.enter_msg(kind).put(&mut out);
            for msg in monster.statuses.msgs(monster.id, self.tick) {
                msg.put(&mut out);
            }
        }
        self.player_mut(slot).out = out;
    }
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
