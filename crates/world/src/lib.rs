//! 게임 규칙. 시계, 네트워크, DB, 전역 난수를 쓰지 않아 같은 입력이면 항상 같은 결과가 나온다.
//!
//! 쓰는 쪽은 [`World::join`], [`World::handle`], [`World::leave`]로 일을 전하고
//! 0.1초마다 [`World::tick`]을 불러 사람마다 보낼 바이트를 받는다.

mod chat;
mod combat;
mod data;
mod events;
mod grid;
mod growth;
mod ids;
mod map;
mod monster;
mod movement;
mod output;
mod path;
mod player;
mod rng;
mod skill;
mod spawn;
mod view;
mod vitals;
mod words;
mod world;

pub use map::{MAP_SIZE, Map, MapError, Pos, Zone, fnv1a, zone_at};
pub use output::Output;
pub use player::CharacterSave;
pub use words::WordFilter;
pub use world::{Config, World};

pub const TICK_MS: u64 = 100;
pub const TICKS_PER_SEC: u32 = 1000 / TICK_MS as u32;
