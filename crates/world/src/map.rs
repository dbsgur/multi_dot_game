use serde::Deserialize;

use crate::zone::{Zone, zone_at};

/// 왼쪽 위 칸의 좌표.
pub const LEFT: i16 = -448;
pub const TOP: i16 = -352;
pub const WIDTH: usize = 1152;
pub const HEIGHT: usize = 960;
pub(crate) const TILES: usize = WIDTH * HEIGHT;

const TILES_JSON: &str = include_str!("../../../shared/data/tiles.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pos {
    pub x: i16,
    pub y: i16,
}

impl Pos {
    pub fn new(x: i16, y: i16) -> Self {
        Self { x, y }
    }

    pub fn is_on_map(self) -> bool {
        let inside = |at: i16, from: i16, len: usize| {
            usize::try_from(i32::from(at) - i32::from(from)).is_ok_and(|at| at < len)
        };
        inside(self.x, LEFT, WIDTH) && inside(self.y, TOP, HEIGHT)
    }

    /// 가로·세로 차이 중 큰 값. 이보다 먼 거리를 가르는 규칙은 없어 255에서 멈춘다.
    pub fn distance(self, other: Pos) -> u8 {
        let far = self.x.abs_diff(other.x).max(self.y.abs_diff(other.y));
        u8::try_from(far).unwrap_or(u8::MAX)
    }

    /// `dir` 쪽 옆 칸. 맵 밖이거나 모르는 방향이면 `None`.
    pub(crate) fn step(self, dir: u8) -> Option<Pos> {
        let Pos { x, y } = self;
        let to = match dir {
            protocol::dir::DOWN => Pos::new(x, y + 1),
            protocol::dir::UP => Pos::new(x, y - 1),
            protocol::dir::LEFT => Pos::new(x - 1, y),
            protocol::dir::RIGHT => Pos::new(x + 1, y),
            _ => return None,
        };
        to.is_on_map().then_some(to)
    }

    /// `to` 쪽을 보는 방향. 가로와 세로 차이가 같으면 가로로 본다. 같은 칸이면 `None`.
    pub(crate) fn toward(self, to: Pos) -> Option<u8> {
        if self == to {
            return None;
        }
        let across = self.x.abs_diff(to.x) >= self.y.abs_diff(to.y);
        Some(match across {
            true if to.x < self.x => protocol::dir::LEFT,
            true => protocol::dir::RIGHT,
            false if to.y < self.y => protocol::dir::UP,
            false => protocol::dir::DOWN,
        })
    }

    /// 여기서 `dir`을 볼 때 `to`가 앞으로 몇 칸, 옆으로 몇 칸인지. 뒤쪽이면 앞이 음수다.
    pub(crate) fn seen_from(self, dir: u8, to: Pos) -> (i16, i16) {
        let (right, down) = (to.x - self.x, to.y - self.y);
        match dir {
            protocol::dir::UP => (-down, right),
            protocol::dir::LEFT => (-right, down),
            protocol::dir::RIGHT => (right, down),
            _ => (down, right),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum MapError {
    Size(usize),
    UnknownTile {
        pos: Pos,
        tile: u8,
    },
    /// 안전지대에 설 수 있는 칸이 없다.
    NoSpawn(Zone),
}

impl std::fmt::Display for MapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Size(len) => write!(f, "map must be {TILES} bytes, got {len}"),
            Self::UnknownTile { pos, tile } => {
                write!(f, "unknown tile {tile} at ({}, {})", pos.x, pos.y)
            }
            Self::NoSpawn(zone) => write!(f, "{zone:?} has no walkable tile"),
        }
    }
}

impl std::error::Error for MapError {}

pub struct Map {
    tiles: Vec<u8>,
    walkable: [bool; 256],
    hash: u32,
    /// 안전지대마다, 나타날 수 있는 칸들.
    spawns: Vec<(Zone, Vec<Pos>)>,
}

/// 부활하거나 처음 들어올 때 서는 자리. 안전지대 한가운데에서 이 거리 안.
const SPAWN_RADIUS: u8 = 8;

impl Map {
    /// `bytes`는 `shared/map.bin`의 내용.
    pub fn load(bytes: &[u8]) -> Result<Self, MapError> {
        #[derive(Deserialize)]
        struct Tile {
            id: u8,
            walkable: bool,
        }
        #[derive(Deserialize)]
        struct Tiles {
            tiles: Vec<Tile>,
        }

        if bytes.len() != TILES {
            return Err(MapError::Size(bytes.len()));
        }
        let defs: Tiles = serde_json::from_str(TILES_JSON).expect("tiles.json is valid");
        let mut known = [false; 256];
        let mut walkable = [false; 256];
        for tile in defs.tiles {
            known[usize::from(tile.id)] = true;
            walkable[usize::from(tile.id)] = tile.walkable;
        }
        if let Some(i) = bytes.iter().position(|&t| !known[usize::from(t)]) {
            return Err(MapError::UnknownTile {
                pos: pos_of(i),
                tile: bytes[i],
            });
        }

        let mut map = Self {
            tiles: bytes.to_vec(),
            walkable,
            hash: fnv1a(bytes),
            spawns: Vec::new(),
        };
        for zone in Zone::safe_ones() {
            let spawns: Vec<Pos> = square(zone.center(), SPAWN_RADIUS)
                .filter(|&pos| zone_at(pos) == zone && map.is_walkable(pos))
                .collect();
            if spawns.is_empty() {
                return Err(MapError::NoSpawn(zone));
            }
            map.spawns.push((zone, spawns));
        }
        Ok(map)
    }

    /// 맵 밖은 걸을 수 없다.
    pub fn is_walkable(&self, pos: Pos) -> bool {
        pos.is_on_map() && self.walkable[usize::from(self.tiles[index_of(pos)])]
    }

    pub fn hash(&self) -> u32 {
        self.hash
    }

    /// 안전지대 `zone`에서 나타날 수 있는 칸들.
    pub(crate) fn spawns(&self, zone: Zone) -> &[Pos] {
        let mut spawns = self.spawns.iter();
        let (_, spawns) = spawns
            .find(|(safe, _)| *safe == zone)
            .expect("zone is safe");
        spawns
    }

    /// 마을에서 걸어서 갈 수 있는 모든 칸.
    pub(crate) fn reachable(&self) -> Vec<Pos> {
        let mut seen = vec![false; TILES];
        let mut found = self.spawns(Zone::HOME).to_vec();
        for &pos in &found {
            seen[index_of(pos)] = true;
        }
        let mut next = 0;
        while let Some(&at) = found.get(next) {
            next += 1;
            for dir in protocol::dir::DOWN..=protocol::dir::RIGHT {
                if let Some(pos) = at.step(dir)
                    && self.is_walkable(pos)
                    && !std::mem::replace(&mut seen[index_of(pos)], true)
                {
                    found.push(pos);
                }
            }
        }
        found
    }
}

/// `center`에서 `radius` 안의 칸들. 맵 밖은 뺀다.
pub(crate) fn square(center: Pos, radius: u8) -> impl Iterator<Item = Pos> {
    let span = move |at: i16| at - i16::from(radius)..=at + i16::from(radius);
    span(center.y)
        .flat_map(move |y| span(center.x).map(move |x| Pos::new(x, y)))
        .filter(|pos| pos.is_on_map())
}

/// 맵 안의 칸이 `map.bin`에서 몇 번째인지.
pub(crate) fn index_of(pos: Pos) -> usize {
    debug_assert!(pos.is_on_map(), "{pos:?}");
    (pos.y - TOP) as usize * WIDTH + (pos.x - LEFT) as usize
}

fn pos_of(index: usize) -> Pos {
    Pos::new(LEFT + (index % WIDTH) as i16, TOP + (index / WIDTH) as i16)
}

/// FNV-1a 32비트. 브라우저가 가진 맵이 서버와 같은지 비교할 때 쓴다.
pub fn fnv1a(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |hash, &b| {
        (hash ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRASS: u8 = 0;
    const WATER: u8 = 4;

    #[test]
    fn fnv1a_matches_reference_values() {
        assert_eq!(fnv1a(b""), 0x811c_9dc5);
        assert_eq!(fnv1a(b"a"), 0xe40c_292c);
        assert_eq!(fnv1a(b"foobar"), 0xbf9c_f968);
    }

    #[test]
    fn walkability_comes_from_tiles_json() {
        let mut bytes = vec![GRASS; TILES];
        bytes[index_of(Pos::new(5, 2))] = WATER;
        let map = Map::load(&bytes).unwrap();
        assert!(!map.is_walkable(Pos::new(5, 2)));
        assert!(map.is_walkable(Pos::new(2, 5)));
        assert_eq!(map.hash(), fnv1a(&bytes));
    }

    #[test]
    fn bad_maps_are_rejected() {
        assert_eq!(Map::load(&[0; 10]).err(), Some(MapError::Size(10)));

        let mut bytes = vec![GRASS; TILES];
        bytes[index_of(Pos::new(3, 1))] = 200;
        assert_eq!(
            Map::load(&bytes).err(),
            Some(MapError::UnknownTile {
                pos: Pos::new(3, 1),
                tile: 200
            })
        );

        let bytes = vec![WATER; TILES];
        assert_eq!(Map::load(&bytes).err(), Some(MapError::NoSpawn(Zone::HOME)));
    }

    #[test]
    fn stepping_off_the_map_is_not_a_tile() {
        let (first, last) = (Pos::new(LEFT, TOP), pos_of(TILES - 1));
        assert_eq!(first.step(protocol::dir::LEFT), None);
        assert_eq!(first.step(protocol::dir::UP), None);
        assert_eq!(last.step(protocol::dir::RIGHT), None);
        assert_eq!(last.step(protocol::dir::DOWN), None);
        assert_eq!(Pos::new(9, 9).step(4), None);

        let map = Map::load(&vec![GRASS; TILES]).unwrap();
        assert!(map.is_walkable(first) && map.is_walkable(last));
        for (x, y) in [
            (first.x - 1, first.y),
            (first.x, first.y - 1),
            (last.x + 1, last.y),
            (last.x, last.y + 1),
            (i16::MIN, 0),
            (0, i16::MAX),
        ] {
            assert!(!map.is_walkable(Pos::new(x, y)), "({x}, {y})");
        }
    }

    #[test]
    fn far_away_is_as_far_as_it_gets() {
        let from = |x, y| Pos::new(-100, 40).distance(Pos::new(x, y));
        assert_eq!((from(-100, 40), from(-90, 47), from(154, 0)), (0, 10, 254));
        assert_eq!(
            (from(155, 0), from(156, 0), from(703, 607)),
            (255, 255, 255)
        );
    }

    #[test]
    fn tiles_are_numbered_row_by_row() {
        assert_eq!(index_of(Pos::new(LEFT, TOP)), 0);
        assert_eq!(index_of(Pos::new(LEFT, TOP + 1)), WIDTH);
        for index in [0, 1, WIDTH - 1, WIDTH, TILES - 1] {
            assert_eq!(index_of(pos_of(index)), index);
        }
    }

    #[test]
    fn facing_someone() {
        let me = Pos::new(10, 10);
        for (x, y, dir) in [
            (10, 10, None),
            (12, 11, Some(protocol::dir::RIGHT)),
            (7, 7, Some(protocol::dir::LEFT)),
            (11, 8, Some(protocol::dir::UP)),
            (10, 11, Some(protocol::dir::DOWN)),
        ] {
            assert_eq!(me.toward(Pos::new(x, y)), dir, "({x}, {y})");
        }
    }

    #[test]
    fn an_island_is_not_reachable() {
        let mut bytes = vec![GRASS; TILES];
        for i in 0..=4 {
            for (x, y) in [(i, 0), (i, 4), (0, i), (4, i)] {
                bytes[index_of(Pos::new(20 + x, 20 + y))] = WATER;
            }
        }
        let found = Map::load(&bytes).unwrap().reachable();
        assert_eq!(found.len(), TILES - 25);
        assert!(!found.contains(&Pos::new(22, 22)));
    }
}
