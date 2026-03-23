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
}
