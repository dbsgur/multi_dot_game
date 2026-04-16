//! 게임 규칙. 시계, 네트워크, DB, 전역 난수를 쓰지 않아 같은 입력이면 항상 같은 결과가 나온다.
//!
//! 쓰는 쪽은 [`World::join`], [`World::handle`], [`World::leave`]로 일을 전하고
//! 0.1초마다 [`World::tick`]을 불러 사람마다 보낼 바이트를 받는다.

mod bag;
mod boss;
mod chat;
mod combat;
mod data;
mod effect;
mod entry;
mod events;
mod focus;
mod gear;
mod grid;
mod growth;
mod help;
mod ids;
mod look;
mod loot;
mod map;
mod monster;
mod movement;
mod output;
mod path;
mod player;
mod potion;
mod rebirth;
mod reward;
mod rng;
mod shop;
mod skill;
mod spawn;
mod stats;
mod status;
mod swap;
mod travel;
mod view;
mod vitals;
mod words;
mod world;
mod zone;

pub use focus::Focus;
pub use look::Look;
pub use map::{HEIGHT, LEFT, Map, MapError, Pos, TOP, WIDTH, fnv1a};
pub use output::Output;
pub use player::{CharacterSave, WEAPON_KINDS};
pub use rebirth::Boons;
pub use words::WordFilter;
pub use world::{Config, World};
pub use zone::{Zone, zone_at};

pub const TICK_MS: u64 = 100;
pub const TICKS_PER_SEC: u32 = 1000 / TICK_MS as u32;
