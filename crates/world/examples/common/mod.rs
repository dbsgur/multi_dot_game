//! 예제들이 함께 쓰는 봇의 눈. 서버가 보낸 바이트와 `shared/data`만 본다.

// 예제마다 쓰는 것이 다르다.
#![allow(dead_code)]

use std::collections::BTreeMap;

use protocol::{ServerMsg, decode_frame};
use serde::Deserialize;
use world::Pos;

pub const MAP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/map.bin");

#[derive(Deserialize)]
pub struct Kind {
    pub id: u8,
    pub name: String,
    pub level: u8,
    pub zone: u8,
    pub hp: u16,
    pub atk: u16,
    pub def: u16,
    pub aggro_range: u8,
    pub attack_ticks: u32,
    pub group: u32,
}

#[derive(Deserialize)]
pub struct Job {
    pub id: u8,
    pub name: String,
    pub range: u8,
    pub attack_ticks: u32,
}

#[derive(Deserialize)]
pub struct Skill {
    pub job: u8,
    pub slot: u8,
    pub level: u8,
    pub mp: u16,
    pub cooldown_ms: u32,
    pub power: f64,
}

pub struct Rules {
    pub jobs: Vec<Job>,
    pub skills: Vec<Skill>,
    /// 약한 것부터.
    pub monsters: Vec<Kind>,
}

impl Rules {
    pub fn load() -> Self {
        #[derive(Deserialize)]
        struct Jobs {
            jobs: Vec<Job>,
        }
        #[derive(Deserialize)]
        struct Skills {
            skills: Vec<Skill>,
        }
        #[derive(Deserialize)]
        struct Monsters {
            monsters: Vec<Kind>,
        }
        let jobs: Jobs =
            serde_json::from_str(include_str!("../../../../shared/data/jobs.json")).unwrap();
        let skills: Skills =
            serde_json::from_str(include_str!("../../../../shared/data/skills.json")).unwrap();
        let mut monsters: Monsters =
            serde_json::from_str(include_str!("../../../../shared/data/monsters.json")).unwrap();
        monsters.monsters.sort_by_key(|kind| kind.level);
        Self {
            jobs: jobs.jobs,
            skills: skills.skills,
            monsters: monsters.monsters,
        }
    }

    pub fn kind(&self, id: u8) -> &Kind {
        let found = self.monsters.iter().find(|kind| kind.id == id);
        found.expect("server sends known kinds")
    }
}

#[derive(Clone, Copy, Default)]
pub struct Stats {
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub atk: u16,
    pub def: u16,
}

pub struct Monster {
    pub kind: u8,
    pub at: Pos,
    pub hp_pct: u8,
}

/// 봇 하나가 아는 것.
pub struct Screen {
    pub id: u16,
    pub at: Pos,
    pub dead: bool,
    pub stats: Stats,
    pub monsters: BTreeMap<u16, Monster>,
}

impl Screen {
    pub fn new(id: u16) -> Self {
        Self {
            id,
            at: Pos::new(0, 0),
            dead: false,
            stats: Stats::default(),
            monsters: BTreeMap::new(),
        }
    }

    /// 프레임을 읽고, 화면을 고친 뒤 메시지를 돌려준다.
    pub fn read(&mut self, frame: &[u8]) -> Vec<ServerMsg> {
        let (_, msgs) = decode_frame(frame).expect("server sends valid frames");
        for msg in &msgs {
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
                    atk,
                    def,
                    ..
                } => {
                    self.stats = Stats {
                        level,
                        hp,
                        max_hp,
                        mp,
                        atk,
                        def,
                    };
                }
                ServerMsg::EnterMonster {
                    id,
                    kind,
                    x,
                    y,
                    hp_pct,
                    ..
                } => {
                    let at = Pos::new(x, y);
                    self.monsters.insert(id, Monster { kind, at, hp_pct });
                }
                ServerMsg::Leave { ref ids } => {
                    self.monsters.retain(|id, _| !ids.contains(id));
                }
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
                ServerMsg::Death { id } => {
                    self.monsters.remove(&id);
                    self.dead |= id == self.id;
                }
                _ => {}
            }
        }
        msgs
    }

    /// 가장 가까운, `wanted`인 몬스터의 번호와 거리.
    pub fn nearest(&self, wanted: impl Fn(u16, &Monster) -> bool) -> Option<(u16, u8)> {
        let wanted = self.monsters.iter().filter(|&(&id, m)| wanted(id, m));
        wanted
            .map(|(&id, m)| (id, m.at.distance(self.at)))
            .min_by_key(|&(id, distance)| (distance, id))
    }
}
