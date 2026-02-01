use serde::Deserialize;

/// 한 변의 칸 수.
pub const MAP_SIZE: usize = 256;

const TILES_JSON: &str = include_str!("../../../shared/data/tiles.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pos {
    pub x: u8,
    pub y: u8,
}

impl Pos {
    pub fn new(x: u8, y: u8) -> Self {
        Self { x, y }
    }

    /// 가로·세로 차이 중 큰 값.
    pub fn distance(self, other: Pos) -> u8 {
        self.x.abs_diff(other.x).max(self.y.abs_diff(other.y))
    }

    /// `dir` 쪽 옆 칸. 맵 밖이거나 모르는 방향이면 `None`.
    pub(crate) fn step(self, dir: u8) -> Option<Pos> {
        let Pos { x, y } = self;
        match dir {
            protocol::dir::DOWN => Some(Pos::new(x, y.checked_add(1)?)),
            protocol::dir::UP => Some(Pos::new(x, y.checked_sub(1)?)),
            protocol::dir::LEFT => Some(Pos::new(x.checked_sub(1)?, y)),
            protocol::dir::RIGHT => Some(Pos::new(x.checked_add(1)?, y)),
            _ => None,
        }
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
        let right = i16::from(to.x) - i16::from(self.x);
        let down = i16::from(to.y) - i16::from(self.y);
        match dir {
            protocol::dir::UP => (-down, right),
            protocol::dir::LEFT => (-right, down),
            protocol::dir::RIGHT => (right, down),
            _ => (down, right),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Town = 0,
    Beginner = 1,
    Middle = 2,
    Advanced = 3,
}

pub fn zone_at(pos: Pos) -> Zone {
    let inside = |min: u8, max: u8| (min..=max).contains(&pos.x) && (min..=max).contains(&pos.y);
    if inside(104, 151) {
        Zone::Town
    } else if inside(73, 182) {
        Zone::Beginner
    } else if inside(36, 219) {
        Zone::Middle
    } else {
        Zone::Advanced
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum MapError {
    Size(usize),
    UnknownTile {
        pos: Pos,
        tile: u8,
    },
    /// 마을에 설 수 있는 칸이 없다.
    NoSpawn,
}

impl std::fmt::Display for MapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Size(len) => write!(f, "map must be {} bytes, got {len}", MAP_SIZE * MAP_SIZE),
            Self::UnknownTile { pos, tile } => {
                write!(f, "unknown tile {tile} at ({}, {})", pos.x, pos.y)
            }
            Self::NoSpawn => write!(f, "town has no walkable tile"),
        }
    }
}

impl std::error::Error for MapError {}

pub struct Map {
    tiles: Vec<u8>,
    walkable: [bool; 256],
    hash: u32,
    spawns: Vec<Pos>,
}

/// 부활하거나 처음 들어올 때 서는 자리. 마을 한가운데에서 이 거리 안.
const SPAWN_RADIUS: u8 = 8;
const TOWN_CENTER: Pos = Pos { x: 128, y: 128 };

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

        if bytes.len() != MAP_SIZE * MAP_SIZE {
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

        let open_town: Vec<Pos> = (0..bytes.len())
            .filter(|&i| walkable[usize::from(bytes[i])])
            .map(pos_of)
            .filter(|&pos| zone_at(pos) == Zone::Town)
            .collect();
        let mut spawns: Vec<Pos> = open_town
            .iter()
            .copied()
            .filter(|pos| pos.distance(TOWN_CENTER) <= SPAWN_RADIUS)
            .collect();
        if spawns.is_empty() {
            spawns = open_town;
        }
        if spawns.is_empty() {
            return Err(MapError::NoSpawn);
        }

        Ok(Self {
            tiles: bytes.to_vec(),
            walkable,
            hash: fnv1a(bytes),
            spawns,
        })
    }

    pub fn is_walkable(&self, pos: Pos) -> bool {
        let tile = self.tiles[index_of(pos)];
        self.walkable[usize::from(tile)]
    }

    pub fn hash(&self) -> u32 {
        self.hash
    }

    pub(crate) fn spawns(&self) -> &[Pos] {
        &self.spawns
    }

    /// 마을에서 걸어서 갈 수 있는 모든 칸.
    pub(crate) fn reachable(&self) -> Vec<Pos> {
        let mut seen = vec![false; MAP_SIZE * MAP_SIZE];
        let mut found = self.spawns.clone();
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

pub(crate) fn index_of(pos: Pos) -> usize {
    usize::from(pos.y) * MAP_SIZE + usize::from(pos.x)
}

fn pos_of(index: usize) -> Pos {
    Pos::new((index % MAP_SIZE) as u8, (index / MAP_SIZE) as u8)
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
    fn zones_follow_the_table_in_game_rules() {
        let cases = [
            (128, 128, Zone::Town),
            (104, 151, Zone::Town),
            (103, 128, Zone::Beginner),
            (152, 152, Zone::Beginner),
            (182, 73, Zone::Beginner),
            (183, 73, Zone::Middle),
            (219, 36, Zone::Middle),
            (220, 128, Zone::Advanced),
            (0, 0, Zone::Advanced),
            (228, 236, Zone::Advanced),
        ];
        for (x, y, zone) in cases {
            assert_eq!(zone_at(Pos::new(x, y)), zone, "({x}, {y})");
        }
    }

    #[test]
    fn walkability_comes_from_tiles_json() {
        let mut bytes = vec![GRASS; MAP_SIZE * MAP_SIZE];
        bytes[2 * MAP_SIZE + 5] = WATER;
        let map = Map::load(&bytes).unwrap();
        assert!(!map.is_walkable(Pos::new(5, 2)));
        assert!(map.is_walkable(Pos::new(2, 5)));
        assert_eq!(map.hash(), fnv1a(&bytes));
    }

    #[test]
    fn bad_maps_are_rejected() {
        assert_eq!(Map::load(&[0; 10]).err(), Some(MapError::Size(10)));

        let mut bytes = vec![GRASS; MAP_SIZE * MAP_SIZE];
        bytes[MAP_SIZE + 3] = 200;
        assert_eq!(
            Map::load(&bytes).err(),
            Some(MapError::UnknownTile {
                pos: Pos::new(3, 1),
                tile: 200
            })
        );

        let bytes = vec![WATER; MAP_SIZE * MAP_SIZE];
        assert_eq!(Map::load(&bytes).err(), Some(MapError::NoSpawn));
    }

    #[test]
    fn stepping_off_the_map_is_not_a_tile() {
        assert_eq!(Pos::new(0, 0).step(protocol::dir::LEFT), None);
        assert_eq!(Pos::new(0, 0).step(protocol::dir::UP), None);
        assert_eq!(Pos::new(255, 255).step(protocol::dir::RIGHT), None);
        assert_eq!(Pos::new(255, 255).step(protocol::dir::DOWN), None);
        assert_eq!(Pos::new(9, 9).step(4), None);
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
        let mut bytes = vec![GRASS; MAP_SIZE * MAP_SIZE];
        for i in 0..=4 {
            for (x, y) in [(i, 0), (i, 4), (0, i), (4, i)] {
                bytes[(20 + y) * MAP_SIZE + 20 + x] = WATER;
            }
        }
        let found = Map::load(&bytes).unwrap().reachable();
        assert_eq!(found.len(), MAP_SIZE * MAP_SIZE - 25);
        assert!(!found.contains(&Pos::new(22, 22)));
    }
}
