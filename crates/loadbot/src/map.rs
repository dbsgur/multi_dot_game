//! 봇이 벽을 피해 걷도록 `shared/map.bin`에서 길을 찾는다.

mod route;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::{Result, ensure};
use protocol::dir;
use serde::Deserialize;

pub use route::Place;
use route::Table;

/// 맵의 왼쪽 위 칸과 가로, 세로 칸 수.
const LEFT: i32 = -448;
const TOP: i32 = -352;
const WIDTH: i32 = 1152;
const HEIGHT: i32 = 960;
const TILES: usize = (WIDTH * HEIGHT) as usize;

/// 칸의 가로나 세로 번호.
pub type Coord = i16;
pub type Pos = (Coord, Coord);

pub struct Map {
    walkable: Vec<bool>,
    pub hash: u32,
    /// 처음 가려는 봇이 만들고 모두가 나눠 쓴다.
    tables: Mutex<HashMap<Place, Arc<Table>>>,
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
            cells.len() == TILES,
            "map.bin 크기가 {}바이트다",
            cells.len()
        );
        let TileFile { tiles } = serde_json::from_str(tiles)?;
        let mut open = [false; 256];
        for tile in tiles {
            open[usize::from(tile.id)] = tile.walkable;
        }
        Ok(Self {
            walkable: cells.iter().map(|&cell| open[usize::from(cell)]).collect(),
            hash: fnv1a(cells),
            tables: Mutex::default(),
        })
    }

    /// 맵 밖은 걸을 수 없다.
    pub fn is_walkable(&self, at: Pos) -> bool {
        index(at).is_some_and(|index| self.walkable[index])
    }

    /// 이동 스킬로 `from`에서 곧게 `far`칸까지 가려던 사람이 `to`에 서는 것이 맞는지.
    /// 지나온 칸은 모두 걸을 수 있고, 다 가지 못했으면 바로 다음 칸이 막혀 있어야 한다.
    pub fn stops_at(&self, from: Pos, to: Pos, far: u8) -> bool {
        let path: Vec<Pos> = between(from, to).collect();
        let (dx, dy) = offset(from, to);
        let beyond = shifted(to, dx.signum(), dy.signum());
        let blocked = beyond.is_none_or(|at| !self.is_walkable(at));
        let gone = path.len();
        (1..=usize::from(far)).contains(&gone)
            && path.iter().all(|&at| self.is_walkable(at))
            && (gone == usize::from(far) || blocked)
    }
}

/// `from`에서 `to`까지 곧게 갈 때 디디는 칸들. `from`은 빼고 `to`까지다. 가로나 세로로
/// 나란하지 않거나 같은 칸이면 비어 있다.
pub fn between(from: Pos, to: Pos) -> impl Iterator<Item = Pos> {
    let (dx, dy) = offset(from, to);
    let steps = match (dx, dy) {
        (0, far) | (far, 0) => far.abs(),
        _ => 0,
    };
    (1..=steps).filter_map(move |n| shifted(from, dx.signum() * n, dy.signum() * n))
}

/// 배열에서의 번호. 맵 밖이면 `None`.
pub fn index((x, y): Pos) -> Option<usize> {
    let (column, row) = (i32::from(x) - LEFT, i32::from(y) - TOP);
    let on_map = (0..WIDTH).contains(&column) && (0..HEIGHT).contains(&row);
    on_map.then_some((row * WIDTH + column) as usize)
}

/// 맵의 모든 칸. `index`의 차례와 같다.
pub fn tiles() -> impl Iterator<Item = Pos> {
    let row = |y| (LEFT..LEFT + WIDTH).map(move |x| (x as Coord, y as Coord));
    (TOP..TOP + HEIGHT).flat_map(row)
}

/// `at`에서 오른쪽으로 `dx`, 아래로 `dy`칸 떨어진 칸. 맵 밖이면 `None`.
fn shifted((x, y): Pos, dx: i32, dy: i32) -> Option<Pos> {
    let x = Coord::try_from(i32::from(x) + dx).ok()?;
    let y = Coord::try_from(i32::from(y) + dy).ok()?;
    index((x, y)).map(|_| (x, y))
}

/// `from`에서 `to`가 오른쪽으로 몇 칸, 아래로 몇 칸인지.
pub fn offset(from: Pos, to: Pos) -> (i32, i32) {
    (
        i32::from(to.0) - i32::from(from.0),
        i32::from(to.1) - i32::from(from.1),
    )
}

/// `d` 쪽 옆 칸. 맵 밖이거나 모르는 방향이면 `None`.
pub fn step(at: Pos, d: u8) -> Option<Pos> {
    match d {
        dir::DOWN => shifted(at, 0, 1),
        dir::UP => shifted(at, 0, -1),
        dir::LEFT => shifted(at, -1, 0),
        dir::RIGHT => shifted(at, 1, 0),
        _ => None,
    }
}

/// `center`에서 `radius`칸 안의 모든 칸. 맵 밖이면 `None`이다.
pub fn square(center: Pos, radius: u8) -> impl Iterator<Item = Option<Pos>> {
    let span = -i32::from(radius)..=i32::from(radius);
    let column = move |dx| span.clone().map(move |dy| shifted(center, dx, dy));
    (-i32::from(radius)..=i32::from(radius)).flat_map(column)
}

/// `center`에서 `radius`칸 안의 걸을 수 있는 칸.
pub fn around(map: &Map, center: Pos, radius: u8) -> impl Iterator<Item = Pos> {
    let on_map = square(center, radius).flatten();
    on_map.filter(|&at| map.is_walkable(at))
}

fn fnv1a(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |hash, b| {
        (hash ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// 위에서 아래로 벽이 하나 있고 (100, 200)에만 틈이 있는 맵.
    pub fn split_map() -> Map {
        let is_wall = |&(x, y): &Pos| x == 100 && y != 200;
        let cells: Vec<_> = tiles().map(|at| u8::from(is_wall(&at))).collect();
        let tiles = r#"{"tiles":[{"id":0,"walkable":true},{"id":1,"walkable":false}]}"#;
        Map::parse(&cells, tiles).unwrap()
    }

    #[test]
    fn hash_matches_the_published_fnv1a_vectors() {
        assert_eq!(fnv1a(b""), 0x811c_9dc5);
        assert_eq!(fnv1a(b"foobar"), 0xbf9c_f968);
    }

    #[test]
    fn every_tile_has_its_own_number_and_nothing_lies_past_the_edge() {
        assert!(tiles().map(index).eq((0..TILES).map(Some)));
        let first = tiles().next().unwrap();
        let last = tiles().last().unwrap();
        assert_eq!([dir::UP, dir::LEFT].map(|d| step(first, d)), [None; 2]);
        assert_eq!([dir::DOWN, dir::RIGHT].map(|d| step(last, d)), [None; 2]);
        assert_eq!(offset(first, last), (WIDTH - 1, HEIGHT - 1));
        assert_eq!(shifted(first, WIDTH - 1, HEIGHT - 1), Some(last));
        let map = split_map();
        assert_eq!(around(&map, first, 1).count(), 4);
        assert_eq!(around(&map, (100, 200), 1).count(), 7);
    }

    #[test]
    fn a_straight_way_is_trodden_tile_by_tile() {
        let trod = |from, to| between(from, to).collect::<Vec<_>>();
        assert_eq!(trod((5, 5), (8, 5)), [(6, 5), (7, 5), (8, 5)]);
        assert_eq!(trod((5, 5), (5, 3)), [(5, 4), (5, 3)]);
        assert_eq!(trod((5, 5), (5, 5)), []);
        assert_eq!(trod((5, 5), (6, 6)), [], "비스듬히는 가지 않는다");
    }

    #[test]
    fn a_stride_ends_at_its_length_or_right_before_a_wall() {
        // 벽은 x 100이고 (100, 200)만 뚫려 있다.
        let map = split_map();
        assert!(
            map.stops_at((90, 50), (94, 50), 4),
            "막힌 것이 없으면 끝까지"
        );
        assert!(!map.stops_at((90, 50), (93, 50), 4), "까닭 없이 덜 갔다");
        assert!(!map.stops_at((90, 50), (95, 50), 4), "더 갔다");
        assert!(!map.stops_at((90, 50), (90, 50), 4), "제자리");
        assert!(!map.stops_at((90, 50), (92, 52), 4), "비스듬히");
        assert!(map.stops_at((97, 50), (99, 50), 4), "벽 앞에서 멈춘다");
        assert!(!map.stops_at((97, 50), (98, 50), 4));
        assert!(!map.stops_at((97, 50), (101, 50), 4), "벽을 건너뛰었다");
        assert!(map.stops_at((98, 200), (102, 200), 4), "틈으로는 지나간다");
        assert!(map.stops_at((103, 50), (101, 50), 6), "뒤로 가도 같다");
        let first = tiles().next().unwrap();
        assert!(map.stops_at((first.0 + 2, first.1), first, 5), "맵의 끝");
    }
}
