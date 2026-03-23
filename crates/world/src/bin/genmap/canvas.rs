use crate::layout::{CENTER, Rect};
use crate::picture::Picture;
use crate::places::Place;

/// 옛 맵의 한 변.
pub const SIZE: i32 = CENTER.width();

/// `tiles.json`의 번호.
pub mod tile {
    macro_rules! tiles {
        ($($name:ident = $id:literal,)*) => {
            $(pub const $name: u8 = $id;)*
            #[cfg(test)]
            pub const ALL: &[(u8, &str)] = &[$(($id, stringify!($name)),)*];
        };
    }

    tiles! {
        GRASS = 0,
        FLOWERS = 1,
        PATH = 2,
        PLAZA = 3,
        WATER = 4,
        TREE = 5,
        ROCK = 6,
        WALL = 7,
        HOUSE = 8,
        DRY_GRASS = 9,
        DIRT = 10,
        DEAD_TREE = 11,
        ASH = 12,
        CRACKED = 13,
        DARK_TREE = 14,
        ALTAR = 15,
        BRIDGE = 16,
        SHOP_NPC = 17,
        SMITH_NPC = 18,
        FENCE = 19,
        MOSS = 20,
        BAMBOO_LITTER = 21,
        TEMPLE_YARD = 22,
        BLUE_CRAG = 23,
        BAMBOO = 24,
        PLUM_TREE = 25,
        MAPLE = 26,
        STONE_LANTERN = 27,
        WHEAT = 28,
        CASTLE_FLOOR = 29,
        CRAG = 30,
        PILLAR = 31,
        BROKEN_PILLAR = 32,
        BANNER = 33,
        CRAG_SPIRE = 34,
        CASTLE_WALL = 35,
        CLOUD = 36,
        MARBLE = 37,
        SKY_HOLE = 38,
        WHITE_PILLAR = 39,
        CLOUD_PUFF = 40,
        GOLD_GATE = 41,
        GOLD_BRICK = 42,
        JADE_GRASS = 43,
        LOTUS_POND = 44,
        BODHI = 45,
        LOTUS_LANTERN = 46,
        BASALT = 47,
        CRACKED_BASALT = 48,
        LAVA = 49,
        CHARRED_TREE = 50,
        THORN_ROCK = 51,
        IRON_FENCE = 52,
        BLOOD_SOIL = 53,
        SPIDER_LILY = 54,
        BLACK_RIVER = 55,
        SWORD_TREE = 56,
        WISP_LANTERN = 57,
        STARDUST = 58,
        WARPED = 59,
        SUNKEN_STONE = 60,
        VOID = 61,
        CRYSTAL = 62,
        TENTACLE = 63,
        RUINED_SPIRE = 64,
        SIGNPOST = 65,
        GIWA_HOUSE = 66,
        GABLE_HOUSE = 67,
        WHITE_TEMPLE = 68,
        DARK_SHRINE = 69,
    }

    /// 물이나 구멍처럼 바닥째 막힌 것. 나머지 막힌 것은 바닥 위에 선다.
    pub fn is_pool(tile: u8) -> bool {
        matches!(
            tile,
            WATER | SKY_HOLE | LOTUS_POND | LAVA | BLACK_RIVER | VOID
        )
    }
}
use tile::*;

/// 바닥과 그 위에 세운 것을 따로 기억하는 맵. 무엇을 세울지가 바닥에 달려 있어서다.
pub struct Canvas {
    area: Rect,
    ground: Vec<u8>,
    tiles: Vec<u8>,
}

impl Canvas {
    pub fn new(area: Rect, ground: impl Fn(i32, i32) -> u8) -> Self {
        let ground: Vec<u8> = area.cells().map(|(x, y)| ground(x, y)).collect();
        Self {
            area,
            tiles: ground.clone(),
            ground,
        }
    }

    pub fn area(&self) -> Rect {
        self.area
    }

    pub fn ground(&self, x: i32, y: i32) -> u8 {
        self.ground[self.index(x, y)]
    }

    pub fn tile(&self, x: i32, y: i32) -> u8 {
        self.tiles[self.index(x, y)]
    }

    /// 바닥을 새로 깐다. 그 위에 있던 것은 없어진다.
    pub fn lay(&mut self, x: i32, y: i32, tile: u8) {
        let at = self.index(x, y);
        self.ground[at] = tile;
        self.tiles[at] = tile;
    }

    /// 바닥 위에 세운다.
    pub fn put(&mut self, x: i32, y: i32, tile: u8) {
        let at = self.index(x, y);
        self.tiles[at] = tile;
    }

    /// 땅과 물은 깔고 나머지는 세운다.
    pub fn set(&mut self, x: i32, y: i32, tile: u8) {
        if crate::data::is_walkable(tile) || is_pool(tile) {
            self.lay(x, y, tile);
        } else {
            self.put(x, y, tile);
        }
    }

    /// 옛 맵의 글자 그림을 찍는다. 빈칸은 원래 있던 것을 남긴다.
    pub fn stamp(&mut self, place: &Place) {
        for (y, row) in (place.top..).zip(place.rows()) {
            for (x, symbol) in (place.left..).zip(row.chars()) {
                if symbol != ' ' {
                    self.set(x, y, tile_of(symbol));
                }
            }
        }
    }

    /// 바깥 땅의 글자 그림을 찍는다. `legend`에 없는 글자는 옛 맵의 뜻을 따른다.
    pub fn draw(&mut self, picture: &Picture, legend: &[(char, u8)]) {
        for (x, y, symbol) in picture.symbols() {
            let own = legend.iter().find(|(key, _)| *key == symbol);
            self.set(x, y, own.map_or_else(|| tile_of(symbol), |(_, tile)| *tile));
        }
    }

    /// 다른 맵을 제자리에 옮겨 붙인다.
    pub fn paste(&mut self, other: &Canvas) {
        for (x, y) in other.area.cells() {
            self.lay(x, y, other.ground(x, y));
            self.put(x, y, other.tile(x, y));
        }
    }

    pub fn into_tiles(self) -> Vec<u8> {
        self.tiles
    }

    pub fn index(&self, x: i32, y: i32) -> usize {
        assert!(self.area.contains(x, y), "({x}, {y})");
        self.area.index(x, y)
    }
}

/// 글자 그림의 글자 뜻. `client/art/scene.mjs`와 같은 글자를 쓴다.
fn tile_of(symbol: char) -> u8 {
    match symbol {
        '.' => GRASS,
        'f' => FLOWERS,
        'p' => PATH,
        'P' => PLAZA,
        'w' => WATER,
        'd' => DRY_GRASS,
        'D' => DIRT,
        'a' => ASH,
        'c' => CRACKED,
        'A' => ALTAR,
        'b' => BRIDGE,
        'T' => TREE,
        'R' => ROCK,
        'W' => WALL,
        'H' => HOUSE,
        'X' => DEAD_TREE,
        'K' => DARK_TREE,
        's' => SHOP_NPC,
        'm' => SMITH_NPC,
        'F' => FENCE,
        _ => panic!("unknown symbol {symbol:?}"),
    }
}

/// 옛 맵의 모든 칸. 왼쪽 위부터 한 줄씩.
pub fn cells() -> impl Iterator<Item = (i32, i32)> {
    CENTER.cells()
}
