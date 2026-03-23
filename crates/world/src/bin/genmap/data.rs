//! 맵과 함께 쓰는 자료. 어디까지가 어느 구역인지, 어떤 타일을 걸을 수 있는지.

use std::path::PathBuf;
use std::sync::LazyLock;

use serde::Deserialize;
use serde::de::DeserializeOwned;

const SHARED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared");

pub fn map_file() -> PathBuf {
    PathBuf::from(SHARED).join("map.bin")
}

fn read<T: DeserializeOwned>(name: &str) -> T {
    let path = PathBuf::from(SHARED).join("data").join(name);
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|why| panic!("{}: {why}", path.display()))
}

#[derive(Deserialize)]
pub struct Tile {
    pub id: u8,
    pub walkable: bool,
    /// 돌이 놓이면 돌 밑에 깔리는 땅.
    #[serde(default)]
    pub barren: bool,
    #[cfg(test)]
    pub name: String,
    #[cfg(test)]
    pub ground: Option<String>,
}

pub static TILES: LazyLock<Vec<Tile>> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct File {
        tiles: Vec<Tile>,
    }
    let File { tiles } = read("tiles.json");
    for (index, tile) in tiles.iter().enumerate() {
        assert_eq!(usize::from(tile.id), index, "tiles.json: ids must count up");
    }
    tiles
});

pub fn is_walkable(tile: u8) -> bool {
    TILES[usize::from(tile)].walkable
}

pub fn is_barren(tile: u8) -> bool {
    TILES[usize::from(tile)].barren
}

#[derive(Deserialize)]
pub struct Zone {
    pub name: String,
    pub rects: Vec<[i32; 4]>,
    #[cfg(test)]
    pub id: usize,
    #[cfg(test)]
    pub key: String,
    #[cfg(test)]
    pub realm: String,
    #[cfg(test)]
    pub rank: u8,
    #[cfg(test)]
    pub safe: bool,
    #[cfg(test)]
    pub home: Option<usize>,
}

/// 문 앞의 팻말. 화면이 그 위에 글을 띄운다.
#[derive(Deserialize)]
pub struct Sign {
    pub x: i32,
    pub y: i32,
    #[cfg(test)]
    pub zone: usize,
    #[cfg(test)]
    pub arrow: String,
}

#[derive(Deserialize)]
pub struct Zones {
    pub zones: Vec<Zone>,
    pub signs: Vec<Sign>,
    /// 몬스터를 놓지 않는 네모.
    #[cfg(test)]
    pub quiet: Vec<[i32; 4]>,
}

pub static ZONES: LazyLock<Zones> = LazyLock::new(|| read("zones.json"));

/// 앞에 있는 구역이 이긴다.
pub fn zone_at(x: i32, y: i32) -> Option<usize> {
    ZONES.zones.iter().position(|zone| {
        zone.rects
            .iter()
            .any(|&[left, top, right, bottom]| left <= x && x <= right && top <= y && y <= bottom)
    })
}
