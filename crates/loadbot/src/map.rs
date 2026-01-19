//! 봇이 벽을 피해 걷도록 `shared/map.bin`에서 길을 찾는다.

use std::collections::VecDeque;

use anyhow::{Result, ensure};
use protocol::dir;
use rand::RngExt;
use rand::rngs::SmallRng;
use rand::seq::SliceRandom;
use serde::Deserialize;

pub const SIZE: usize = 256;

pub type Pos = (u8, u8);

pub struct Map {
    walkable: Vec<bool>,
    pub hash: u32,
}

#[derive(Deserialize)]
struct TileFile {
    tiles: Vec<Tile>,
}

#[derive(Deserialize)]
struct Tile {
    id: u8,
    walkable: bool,
}

impl Map {
    pub fn load() -> Result<Self> {
        Self::parse(
            include_bytes!("../../../shared/map.bin"),
            include_str!("../../../shared/data/tiles.json"),
        )
    }

    fn parse(cells: &[u8], tiles: &str) -> Result<Self> {
        ensure!(
            cells.len() == SIZE * SIZE,
            "map.bin 크기가 {}바이트다",
            cells.len()
        );
        let tiles: TileFile = serde_json::from_str(tiles)?;
        let walkable = cells
            .iter()
            .map(|cell| tiles.tiles.iter().any(|t| t.id == *cell && t.walkable))
            .collect();
        Ok(Self {
            walkable,
            hash: fnv1a(cells),
        })
    }

    pub fn is_walkable(&self, (x, y): Pos) -> bool {
        self.walkable[index((x, y))]
    }

    /// 가장 짧은 길을 앞에서부터 꺼내 쓰도록 거꾸로 담아 준다. 갈 수 없으면 `None`.
    pub fn path(&self, from: Pos, to: Pos, rng: &mut SmallRng) -> Option<Vec<u8>> {
        const UNSEEN: u8 = u8::MAX;
        if !self.is_walkable(to) {
            return None;
        }
        // 도착지에서 출발지로 찾으면 각 칸에 적힌 방향이 곧 걸어갈 방향이다.
        let mut came = vec![UNSEEN; SIZE * SIZE];
        let mut queue = VecDeque::from([to]);
        came[index(to)] = dir::DOWN;
        // 길이가 같은 길이 여럿일 때 봇이 한 줄로 몰리지 않게 한다.
        let mut dirs = [dir::DOWN, dir::UP, dir::LEFT, dir::RIGHT];
        dirs.shuffle(rng);

        while let Some(at) = queue.pop_front() {
            if at == from {
                let mut path = Vec::new();
                let mut at = from;
                while at != to {
                    let d = came[index(at)];
                    path.push(d);
                    at = step(at, d)?;
                }
                path.reverse();
                return Some(path);
            }
            for d in dirs {
                let Some(next) = step(at, opposite(d)) else {
                    continue;
                };
                if came[index(next)] == UNSEEN && self.is_walkable(next) {
                    came[index(next)] = d;
                    queue.push_back(next);
                }
            }
        }
        None
    }

    /// `wanted`인 칸 중에 걸을 수 있는 곳이 있어야 한다.
    pub fn random_walkable(&self, rng: &mut SmallRng, wanted: impl Fn(Pos) -> bool) -> Pos {
        loop {
            let pos = (rng.random_range(0..=u8::MAX), rng.random_range(0..=u8::MAX));
            if wanted(pos) && self.is_walkable(pos) {
                return pos;
            }
        }
    }
}

fn index((x, y): Pos) -> usize {
    usize::from(y) * SIZE + usize::from(x)
}

pub fn step((x, y): Pos, d: u8) -> Option<Pos> {
    match d {
        dir::DOWN => Some((x, y.checked_add(1)?)),
        dir::UP => Some((x, y.checked_sub(1)?)),
        dir::LEFT => Some((x.checked_sub(1)?, y)),
        dir::RIGHT => Some((x.checked_add(1)?, y)),
        _ => None,
    }
}

fn opposite(d: u8) -> u8 {
    match d {
        dir::DOWN => dir::UP,
        dir::UP => dir::DOWN,
        dir::LEFT => dir::RIGHT,
        _ => dir::LEFT,
    }
}

fn fnv1a(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |hash, b| {
        (hash ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use rand::SeedableRng;

    /// 위에서 아래로 벽이 하나 있고 (100, 200)에만 틈이 있는 맵.
    pub fn split_map() -> Map {
        let mut cells = vec![0u8; SIZE * SIZE];
        for y in 0..SIZE {
            if y != 200 {
                cells[y * SIZE + 100] = 1;
            }
        }
        let tiles = r#"{"tiles":[{"id":0,"walkable":true},{"id":1,"walkable":false}]}"#;
        Map::parse(&cells, tiles).unwrap()
    }

    #[test]
    fn hash_matches_the_published_fnv1a_vectors() {
        assert_eq!(fnv1a(b""), 0x811c_9dc5);
        assert_eq!(fnv1a(b"foobar"), 0xbf9c_f968);
    }

    #[test]
    fn path_goes_through_the_gap_without_touching_walls() {
        let map = split_map();
        let mut rng = SmallRng::seed_from_u64(1);
        let (from, to) = ((90, 10), (110, 10));
        let mut path = map.path(from, to, &mut rng).unwrap();
        assert_eq!(path.len(), 20 + 190 * 2);
        let mut at = from;
        while let Some(d) = path.pop() {
            at = step(at, d).unwrap();
            assert!(map.is_walkable(at));
        }
        assert_eq!(at, to);
    }

    #[test]
    fn unreachable_target_has_no_path() {
        let map = split_map();
        let mut rng = SmallRng::seed_from_u64(1);
        assert_eq!(map.path((0, 0), (100, 0), &mut rng).map(|p| p.len()), None);
    }
}
