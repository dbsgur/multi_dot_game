//! 테스트용 클라이언트. 서버가 보낸 바이트만 보고 화면 상태를 만든다.

use std::collections::{HashMap, HashSet};

use protocol::{ClientMsg, ServerMsg, decode_frame};

use super::*;
use crate::map::MAP_SIZE;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub pos: Pos,
    pub dir: u8,
    /// 마지막으로 위치를 적용한 틱.
    tick: u32,
}

#[derive(Default)]
pub struct Client {
    pub pos: Option<Pos>,
    pub others: HashMap<u16, Seen>,
    last_stream_tick: u32,
}

impl Client {
    /// 순서대로 도착하는 통로(WebSocket, 스트림).
    pub fn receive_frame(&mut self, frame: &[u8]) -> Vec<ServerMsg> {
        let (tick, msgs) = decode_frame(frame).unwrap();
        assert!(tick > self.last_stream_tick, "틱은 항상 커져야 한다");
        self.last_stream_tick = tick;
        for msg in &msgs {
            match msg {
                ServerMsg::Welcome { x, y, .. } | ServerMsg::StepAck { x, y, .. } => {
                    self.pos = Some(Pos::new(*x, *y));
                }
                ServerMsg::EnterPlayer { id, x, y, dir, .. } => {
                    let seen = Seen {
                        pos: Pos::new(*x, *y),
                        dir: *dir,
                        tick,
                    };
                    assert!(self.others.insert(*id, seen).is_none(), "{id} 두 번 들어옴");
                }
                ServerMsg::Leave { ids } => {
                    for id in ids {
                        assert!(self.others.remove(id).is_some(), "모르는 {id} 나감");
                    }
                }
                ServerMsg::Moves { moves } => {
                    let ids: HashSet<u16> = moves.iter().map(|m| m.id).collect();
                    assert_eq!(ids.len(), moves.len(), "한 틱에 한 번만 움직인다");
                    for m in moves {
                        assert!(self.others.contains_key(&m.id), "안 보이는 {} 이동", m.id);
                        self.apply(tick, m);
                    }
                }
                _ => {}
            }
        }
        msgs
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
            *seen = Seen {
                pos: Pos::new(m.x, m.y),
                dir: m.dir,
                tick,
            };
        }
    }
}

/// 풀밭만 있는 맵과 WebSocket 클라이언트들.
pub struct Sim {
    pub world: World,
    pub clients: HashMap<u16, Client>,
    tiles: Vec<u8>,
    last: HashMap<u16, Vec<ServerMsg>>,
}

impl Sim {
    pub fn new() -> Self {
        let tiles = vec![0; MAP_SIZE * MAP_SIZE];
        let config = Config {
            max_players: 300,
            seed: 1,
        };
        Self {
            world: World::new(config, Map::load(&tiles).unwrap()),
            clients: HashMap::new(),
            tiles,
            last: HashMap::new(),
        }
    }

    pub fn wall(&mut self, x: u8, y: u8) {
        self.tiles[usize::from(y) * MAP_SIZE + usize::from(x)] = 7;
        self.world.map = Map::load(&self.tiles).unwrap();
    }

    pub fn join_at(&mut self, name: &str, x: u8, y: u8) -> u16 {
        let mut save = CharacterSave::new_guest(name.to_owned(), 0);
        save.pos = Some(Pos::new(x, y));
        let id = self.world.join(save).unwrap();
        self.clients.insert(id, Client::default());
        id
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

    pub fn advance(&mut self) {
        self.clear();
        self.world.tick(|id, output| {
            if let Some(frame) = output.single_frame() {
                let msgs = self.clients.get_mut(&id).unwrap().receive_frame(&frame);
                self.last.insert(id, msgs);
            }
        });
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

    /// `viewer`의 화면에 보이는 사람들.
    pub fn sees(&self, viewer: u16) -> Vec<u16> {
        let mut ids: Vec<u16> = self.clients[&viewer].others.keys().copied().collect();
        ids.sort_unstable();
        ids
    }
}
