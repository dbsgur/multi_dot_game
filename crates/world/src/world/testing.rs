//! 테스트용 클라이언트. 서버가 보낸 바이트만 보고 화면 상태를 만든다.

use std::collections::{HashMap, HashSet};

use protocol::{ClientMsg, ServerMsg, decode_frame, player_flag};

use super::*;
use crate::map::{MAP_SIZE, index_of};
use crate::monster::Monster;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub pos: Pos,
    pub dir: u8,
    pub hp_pct: u8,
    /// 쓰러져 있는 플레이어.
    pub dead: bool,
    /// 플레이어면 `None`.
    pub monster: Option<u8>,
    /// 마지막으로 위치를 적용한 틱.
    tick: u32,
}

#[derive(Default)]
pub struct Client {
    id: u16,
    pub pos: Option<Pos>,
    pub dead: bool,
    /// (레벨, 경험치, 체력, 마력)
    pub stats: Option<(u8, u32, u16, u16)>,
    pub others: HashMap<u16, Seen>,
    last_stream_tick: u32,
}

impl Client {
    /// 순서대로 도착하는 통로(WebSocket, 스트림).
    pub fn receive_frame(&mut self, frame: &[u8]) -> Vec<ServerMsg> {
        let (tick, msgs) = decode_frame(frame).unwrap();
        assert!(tick > self.last_stream_tick, "틱은 항상 커져야 한다");
        self.last_stream_tick = tick;
        check_order(&msgs);
        for msg in &msgs {
            self.receive(tick, msg);
        }
        msgs
    }

    fn receive(&mut self, tick: u32, msg: &ServerMsg) {
        match *msg {
            ServerMsg::Welcome { self_id, x, y, .. } => {
                self.id = self_id;
                self.pos = Some(Pos::new(x, y));
            }
            ServerMsg::StepAck { x, y, .. } => self.pos = Some(Pos::new(x, y)),
            ServerMsg::Stats {
                level, exp, hp, mp, ..
            } => {
                let stats = Some((level, exp, hp, mp));
                self.stats = stats;
            }
            ServerMsg::EnterPlayer {
                id,
                x,
                y,
                dir,
                hp_pct,
                flags,
                ..
            } => {
                let dead = flags & player_flag::DEAD != 0;
                assert_eq!(dead, hp_pct == 0);
                self.enter(id, tick, Pos::new(x, y), dir, hp_pct, None);
            }
            ServerMsg::EnterMonster {
                id,
                kind,
                x,
                y,
                dir,
                hp_pct,
            } => {
                assert!(hp_pct > 0);
                self.enter(id, tick, Pos::new(x, y), dir, hp_pct, Some(kind));
            }
            ServerMsg::Leave { ref ids } => {
                for id in ids {
                    assert!(self.others.remove(id).is_some(), "모르는 {id} 나감");
                }
            }
            ServerMsg::Moves { ref moves } => {
                let ids: HashSet<u16> = moves.iter().map(|m| m.id).collect();
                assert_eq!(ids.len(), moves.len(), "한 틱에 한 번만 움직인다");
                for m in moves {
                    assert!(self.others.contains_key(&m.id), "안 보이는 {} 이동", m.id);
                    self.apply(tick, m);
                }
            }
            ServerMsg::Hit {
                src, dst, hp_pct, ..
            } => {
                let known = |id| id == self.id || self.others.contains_key(&id);
                assert!(known(src) || known(dst), "나와 상관없는 {msg:?}");
                if let Some(seen) = self.others.get_mut(&dst) {
                    assert!(!seen.dead, "쓰러진 사람이 맞음");
                    seen.hp_pct = hp_pct;
                }
            }
            ServerMsg::Death { id } if id == self.id => {
                assert!(!self.dead);
                self.dead = true;
            }
            ServerMsg::Death { id } => {
                let seen = self.others.get_mut(&id).expect("모르는 번호가 죽음");
                assert_eq!(seen.hp_pct, 0, "체력이 남았는데 죽음");
                if seen.monster.is_some() {
                    self.others.remove(&id);
                } else {
                    seen.dead = true;
                }
            }
            ServerMsg::Teleport { id, x, y } if id == self.id => {
                assert!(self.dead);
                self.dead = false;
                self.pos = Some(Pos::new(x, y));
            }
            ServerMsg::Teleport { id, x, y } => {
                let seen = self.others.get_mut(&id).expect("모르는 번호가 부활");
                assert!(seen.dead);
                seen.dead = false;
                seen.hp_pct = 100;
                seen.pos = Pos::new(x, y);
                seen.tick = tick;
            }
            _ => {}
        }
    }

    fn enter(&mut self, id: u16, tick: u32, pos: Pos, dir: u8, hp_pct: u8, monster: Option<u8>) {
        let seen = Seen {
            pos,
            dir,
            hp_pct,
            dead: hp_pct == 0,
            monster,
            tick,
        };
        assert!(self.others.insert(id, seen).is_none(), "{id} 두 번 들어옴");
    }

    /// 사라지거나 순서가 바뀔 수 있는 통로.
    pub fn receive_datagram(&mut self, datagram: &[u8]) {
        let (tick, msgs) = decode_frame(datagram).unwrap();
        let [ServerMsg::Moves { moves }] = &msgs[..] else {
            panic!("데이터그램에는 Moves 하나만 들어 있어야 한다: {msgs:?}");
        };
        for m in moves {
            self.apply(tick, m);
        }
    }

    /// 브라우저(`remote-motion.ts`)와 같은 규칙이다.
    fn apply(&mut self, tick: u32, m: &protocol::Move) {
        if let Some(seen) = self.others.get_mut(&m.id)
            && tick > seen.tick
        {
            seen.pos = Pos::new(m.x, m.y);
            seen.dir = m.dir;
            seen.tick = tick;
        }
    }
}

/// `docs/combat.md`의 순서대로 왔는지. 접속하면서 받는 첫 `Stats`는 뺀다.
fn check_order(msgs: &[ServerMsg]) {
    let joined = matches!(
        msgs,
        [ServerMsg::Welcome { .. }, ServerMsg::Stats { .. }, ..]
    );
    let ranks: Vec<u8> = msgs
        .iter()
        .skip(if joined { 2 } else { 0 })
        .filter_map(|msg| match msg {
            ServerMsg::SkillFx { .. } => Some(0),
            ServerMsg::Hit { .. } => Some(1),
            ServerMsg::Status { .. } => Some(2),
            ServerMsg::Death { .. } => Some(3),
            ServerMsg::Reward { .. } => Some(4),
            ServerMsg::LevelUp { .. } => Some(5),
            ServerMsg::Stats { .. } => Some(6),
            _ => None,
        })
        .collect();
    assert!(ranks.is_sorted(), "{msgs:?}");
    let stats = ranks.iter().filter(|&&rank| rank == 6).count();
    assert!(stats <= 1, "한 틱에 한 번만: {msgs:?}");
}

/// 풀밭만 있는 맵과 WebSocket 클라이언트들.
pub struct Sim {
    pub world: World,
    pub clients: HashMap<u16, Client>,
    tiles: Vec<u8>,
    last: HashMap<u16, Vec<ServerMsg>>,
}

impl Sim {
    /// 몬스터가 없는 맵.
    pub fn new() -> Self {
        Self::with_monsters(&[])
    }

    /// 몬스터마다 (종류의 `id`, x, y). 따로 노는 몬스터들이고, 가만히 두면 돌아다닌다.
    pub fn with_monsters(monsters: &[(u8, u8, u8)]) -> Self {
        let kinds = GameData::load().monsters;
        let homes = monsters.iter().zip(0..).map(|(&(id, x, y), slot)| Home {
            kind: kinds.iter().position(|kind| kind.id == id).unwrap(),
            pos: Pos::new(x, y),
            pack: slot..slot + 1,
        });
        Self::with_homes(homes.collect())
    }

    pub fn with_homes(homes: Vec<Home>) -> Self {
        let tiles = vec![0; MAP_SIZE * MAP_SIZE];
        let map = Map::load(&tiles).unwrap();
        let mut world =
            World::with_monsters(300, map, GameData::load(), homes.clone(), Rng::new(1));
        // 자기 자리 근처가 아니라 바로 그 칸에서 시작한다.
        for (slot, home) in homes.iter().enumerate() {
            let id = world.ids.take().unwrap();
            let kind = &world.data.monsters[home.kind];
            world.monsters.appear(slot as u16, id, home.pos, kind, 0);
        }
        Self {
            world,
            clients: HashMap::new(),
            tiles,
            last: HashMap::new(),
        }
    }

    /// 몬스터가 맞기만 하고 아무것도 하지 않게 한다.
    pub fn hold_monsters(&mut self) {
        for monster in &mut self.world.monsters.all {
            monster.frozen_until = u32::MAX;
        }
    }

    pub fn monster(&self, slot: usize) -> &Monster {
        &self.world.monsters.all[slot]
    }

    pub fn player(&mut self, id: u16) -> &mut Player {
        let slot = self.world.slot(id).unwrap();
        self.world.player_mut(slot)
    }

    pub fn wall(&mut self, x: u8, y: u8) {
        self.tiles[index_of(Pos::new(x, y))] = 7;
        self.world.map = Map::load(&self.tiles).unwrap();
    }

    pub fn join(&mut self, save: CharacterSave) -> u16 {
        let id = self.world.join(save).unwrap();
        self.clients.insert(id, Client::default());
        id
    }

    pub fn join_at(&mut self, name: &str, x: u8, y: u8) -> u16 {
        self.join_as(name, 0, 1, x, y)
    }

    pub fn join_as(&mut self, name: &str, job: u8, level: u8, x: u8, y: u8) -> u16 {
        self.join(CharacterSave {
            level,
            pos: Some(Pos::new(x, y)),
            ..CharacterSave::new_guest(name.to_owned(), job)
        })
    }

    pub fn leave(&mut self, id: u16) -> CharacterSave {
        self.clients.remove(&id);
        self.last.remove(&id);
        self.world.leave(id).unwrap()
    }

    pub fn step(&mut self, id: u16, seq: u16, dir: u8) {
        self.world.handle(id, ClientMsg::Step { seq, dir });
    }

    pub fn say(&mut self, id: u16, text: &str) {
        self.world.handle(
            id,
            ClientMsg::Chat {
                text: text.to_owned(),
            },
        );
    }

    pub fn attack(&mut self, id: u16, target: u16) {
        self.world.handle(id, ClientMsg::Attack { target });
    }

    pub fn skill(&mut self, id: u16, slot: u8, target: u16) {
        self.world.handle(id, ClientMsg::Skill { slot, target });
    }

    pub fn advance(&mut self) {
        self.clear();
        self.world.tick(|id, output| {
            if let Some(frame) = output.single_frame() {
                let msgs = self.clients.get_mut(&id).unwrap().receive_frame(&frame);
                self.last.insert(id, msgs);
            }
        });
    }

    pub fn advance_by(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.advance();
        }
    }

    /// 한 틱 진행하고 `id`가 받은 메시지를 돌려준다.
    pub fn tick(&mut self, id: u16) -> Vec<ServerMsg> {
        self.advance();
        self.last(id).to_vec()
    }

    /// 마지막 틱에 받은 메시지.
    pub fn last(&self, id: u16) -> &[ServerMsg] {
        self.last.get(&id).map_or(&[], Vec::as_slice)
    }

    /// 마지막 틱에 받은 이동 (id, x, y, dir).
    pub fn moves(&self, id: u16) -> Vec<(u16, u8, u8, u8)> {
        self.last(id)
            .iter()
            .flat_map(|msg| match msg {
                ServerMsg::Moves { moves } => moves.as_slice(),
                _ => &[],
            })
            .map(|m| (m.id, m.x, m.y, m.dir))
            .collect()
    }

    pub fn clear(&mut self) {
        self.last.clear();
    }

    /// `viewer`의 화면에 보이는 플레이어와 몬스터들.
    pub fn sees(&self, viewer: u16) -> Vec<u16> {
        let mut ids: Vec<u16> = self.clients[&viewer].others.keys().copied().collect();
        ids.sort_unstable();
        ids
    }
}

/// 메시지에 담긴 거절 이유들.
pub fn refusals(msgs: &[ServerMsg]) -> Vec<u8> {
    msgs.iter()
        .filter_map(|msg| match msg {
            ServerMsg::Reject { code } => Some(*code),
            _ => None,
        })
        .collect()
}

/// 메시지에 담긴 `Hit`마다 (src, dst, 양, 종류, 남은 체력 %).
pub fn hits(msgs: &[ServerMsg]) -> Vec<(u16, u16, u16, u8, u8)> {
    msgs.iter()
        .filter_map(|msg| match *msg {
            ServerMsg::Hit {
                src,
                dst,
                amount,
                kind,
                hp_pct,
            } => Some((src, dst, amount, kind, hp_pct)),
            _ => None,
        })
        .collect()
}
