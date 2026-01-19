use world::MAP_SIZE;

use crate::places::Place;

pub const SIZE: i32 = MAP_SIZE as i32;

/// `shared/data/tiles.json`의 번호.
pub mod tile {
    pub const GRASS: u8 = 0;
    pub const FLOWERS: u8 = 1;
    pub const PATH: u8 = 2;
    pub const PLAZA: u8 = 3;
    pub const WATER: u8 = 4;
    pub const TREE: u8 = 5;
    pub const ROCK: u8 = 6;
    pub const WALL: u8 = 7;
    pub const HOUSE: u8 = 8;
    pub const DRY_GRASS: u8 = 9;
    pub const DIRT: u8 = 10;
    pub const DEAD_TREE: u8 = 11;
    pub const ASH: u8 = 12;
    pub const CRACKED: u8 = 13;
    pub const DARK_TREE: u8 = 14;
    pub const ALTAR: u8 = 15;
    pub const BRIDGE: u8 = 16;
    pub const SHOP_NPC: u8 = 17;
    pub const SMITH_NPC: u8 = 18;
    pub const FENCE: u8 = 19;
}
use tile::*;

/// 바닥과 그 위에 세운 것을 따로 기억하는 맵. 무엇을 세울지가 바닥에 달려 있어서다.
pub struct Canvas {
    ground: Vec<u8>,
    tiles: Vec<u8>,
}

impl Canvas {
    pub fn new(ground: impl Fn(i32, i32) -> u8) -> Self {
        let ground: Vec<u8> = cells().map(|(x, y)| ground(x, y)).collect();
        Self {
            tiles: ground.clone(),
            ground,
        }
    }

    pub fn ground(&self, x: i32, y: i32) -> u8 {
        self.ground[index(x, y)]
    }

    pub fn tile(&self, x: i32, y: i32) -> u8 {
        self.tiles[index(x, y)]
    }

    /// 바닥을 새로 깐다. 그 위에 있던 것은 없어진다.
    pub fn lay(&mut self, x: i32, y: i32, tile: u8) {
        self.ground[index(x, y)] = tile;
        self.tiles[index(x, y)] = tile;
    }

    /// 바닥 위에 세운다.
    pub fn put(&mut self, x: i32, y: i32, tile: u8) {
        self.tiles[index(x, y)] = tile;
    }

    /// 글자 그림을 찍는다. 빈칸은 원래 있던 것을 남긴다.
    pub fn stamp(&mut self, place: &Place) {
        for (y, row) in (place.top..).zip(place.rows()) {
            for (x, symbol) in (place.left..).zip(row.chars()) {
                if symbol == ' ' {
                    continue;
                }
                let (tile, stands) = tile_of(symbol);
                if stands {
                    self.put(x, y, tile);
                } else {
                    self.lay(x, y, tile);
                }
            }
        }
    }

    pub fn into_tiles(self) -> Vec<u8> {
        self.tiles
    }

    pub fn tiles(&self) -> &[u8] {
        &self.tiles
    }
}

/// 글자 그림의 글자 뜻과, 바닥이 아니라 그 위에 서는 것인지. `client/art/scene.mjs`와 같은 글자를 쓴다.
fn tile_of(symbol: char) -> (u8, bool) {
    match symbol {
        '.' => (GRASS, false),
        'f' => (FLOWERS, false),
        'p' => (PATH, false),
        'P' => (PLAZA, false),
        'w' => (WATER, false),
        'd' => (DRY_GRASS, false),
        'D' => (DIRT, false),
        'a' => (ASH, false),
        'c' => (CRACKED, false),
        'A' => (ALTAR, false),
        'T' => (TREE, true),
        'R' => (ROCK, true),
        'W' => (WALL, true),
        'H' => (HOUSE, true),
        'X' => (DEAD_TREE, true),
        'K' => (DARK_TREE, true),
        's' => (SHOP_NPC, true),
        'm' => (SMITH_NPC, true),
        'F' => (FENCE, true),
        _ => panic!("unknown symbol {symbol:?}"),
    }
}

/// 왼쪽 위부터 한 줄씩, 모든 칸.
pub fn cells() -> impl Iterator<Item = (i32, i32)> {
    (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| (x, y)))
}

fn index(x: i32, y: i32) -> usize {
    assert!(
        (0..SIZE).contains(&x) && (0..SIZE).contains(&y),
        "({x}, {y})"
    );
    (y * SIZE + x) as usize
}
