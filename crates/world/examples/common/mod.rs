//! 예제들이 함께 쓰는 봇의 눈. 서버가 보낸 바이트와 `shared/data`만 본다.

// 예제마다 쓰는 것이 다르다.
#![allow(dead_code)]

pub mod rules;

use std::collections::BTreeMap;

use protocol::{ItemStack, ServerMsg, boss_state, decode_frame};
use world::Pos;

pub const MAP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/map.bin");

#[derive(Clone, Copy, Default)]
pub struct Stats {
    pub level: u8,
    pub hp: u32,
    pub max_hp: u32,
    pub mp: u16,
    pub max_mp: u16,
    pub atk: u16,
    pub def: u16,
    pub gold: u32,
    pub potions: [u8; 2],
}

/// 효과의 번호마다 끝나는 때.
pub type Effects = BTreeMap<u8, u32>;

pub struct Monster {
    pub kind: u8,
    pub at: Pos,
    pub hp_pct: u8,
    pub effects: Effects,
}

/// 보스가 내려칠 자리.
#[derive(Clone, Copy)]
pub struct Slam {
    pub at: Pos,
    pub radius: u8,
    pub told_at: u32,
    pub lands_at: u32,
}

/// 봇 하나가 아는 것.
pub struct Screen {
    pub id: u16,
    /// 마지막으로 받은 프레임의 틱.
    pub now: u32,
    pub at: Pos,
    pub dead: bool,
    pub stats: Stats,
    pub effects: Effects,
    pub items: Vec<ItemStack>,
    pub focus: Vec<u8>,
    pub monsters: BTreeMap<u16, Monster>,
    /// 살아 있는 보스의 번호.
    pub boss: Option<u16>,
    pub slam: Option<Slam>,
}

impl Screen {
    pub fn new(id: u16) -> Self {
        Self {
            id,
            now: 0,
            at: Pos::new(0, 0),
            dead: false,
            stats: Stats::default(),
            effects: Effects::new(),
            items: Vec::new(),
            focus: vec![0; 9],
            monsters: BTreeMap::new(),
            boss: None,
            slam: None,
        }
    }

    /// 프레임을 읽고, 화면을 고친 뒤 메시지를 돌려준다.
    pub fn read(&mut self, frame: &[u8]) -> Vec<ServerMsg> {
        let (tick, msgs) = decode_frame(frame).expect("server sends valid frames");
        self.now = tick;
        for msg in &msgs {
            self.see(msg);
        }
        msgs
    }

    fn see(&mut self, msg: &ServerMsg) {
        match *msg {
            ServerMsg::Welcome { x, y, .. } | ServerMsg::StepAck { x, y, .. } => {
                self.at = Pos::new(x, y);
            }
            ServerMsg::Teleport { id, x, y } if id == self.id => {
                self.at = Pos::new(x, y);
                self.dead = false;
            }
            ServerMsg::Stats {
                level,
                hp,
                max_hp,
                mp,
                max_mp,
                atk,
                def,
                gold,
                hp_potion,
                mp_potion,
                ..
            } => {
                self.stats = Stats {
                    level,
                    hp,
                    max_hp,
                    mp,
                    max_mp,
                    atk,
                    def,
                    gold,
                    potions: [hp_potion, mp_potion],
                };
            }
            ServerMsg::Inventory { ref items } => self.items.clone_from(items),
            ServerMsg::Focus { ref counts, .. } => self.focus.clone_from(counts),
            ServerMsg::EnterMonster {
                id,
                kind,
                x,
                y,
                hp_pct,
                ..
            } => {
                let monster = Monster {
                    kind,
                    at: Pos::new(x, y),
                    hp_pct,
                    effects: Effects::new(),
                };
                self.monsters.insert(id, monster);
            }
            ServerMsg::Leave { ref ids } => self.monsters.retain(|id, _| !ids.contains(id)),
            ServerMsg::Moves { ref moves } => {
                for m in moves {
                    if let Some(monster) = self.monsters.get_mut(&m.id) {
                        monster.at = Pos::new(m.x, m.y);
                    }
                }
            }
            ServerMsg::Hit { dst, hp_pct, .. } => {
                if let Some(monster) = self.monsters.get_mut(&dst) {
                    monster.hp_pct = hp_pct;
                }
            }
            ServerMsg::Status { id, status, ms, .. } => {
                let ends_at = self.now + u32::from(ms) / 100;
                if id == self.id {
                    self.effects.insert(status, ends_at);
                } else if let Some(monster) = self.monsters.get_mut(&id) {
                    monster.effects.insert(status, ends_at);
                }
            }
            ServerMsg::Death { id } => {
                self.monsters.remove(&id);
                if id == self.id {
                    self.dead = true;
                    self.effects.clear();
                }
            }
            ServerMsg::Boss { state, id, .. } => {
                self.boss = (state == boss_state::ALIVE).then_some(id);
            }
            ServerMsg::Slam { x, y, radius, ms } => {
                self.slam = Some(Slam {
                    at: Pos::new(x, y),
                    radius,
                    told_at: self.now,
                    lands_at: self.now + u32::from(ms) / 100,
                });
            }
            _ => {}
        }
    }

    /// 가장 가까운, `wanted`인 몬스터의 번호와 거리.
    pub fn nearest(&self, wanted: impl Fn(u16, &Monster) -> bool) -> Option<(u16, u8)> {
        let wanted = self.monsters.iter().filter(|&(&id, m)| wanted(id, m));
        wanted
            .map(|(&id, m)| (id, m.at.distance(self.at)))
            .min_by_key(|&(id, distance)| (distance, id))
    }
}
