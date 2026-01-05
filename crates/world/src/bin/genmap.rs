//! `shared/map.bin`을 만든다. `cargo run -p world --bin genmap`

use world::{MAP_SIZE, Map, Pos, Zone, fnv1a, zone_at};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/map.bin");

const GRASS: u8 = 0;
const PLAZA: u8 = 3;
const WALL: u8 = 7;

fn main() -> std::io::Result<()> {
    let bytes = generate();
    Map::load(&bytes).expect("generated map is valid");
    std::fs::write(PATH, &bytes)?;
    println!("{PATH}: {} bytes, hash {:08x}", bytes.len(), fnv1a(&bytes));
    Ok(())
}

/// 빈 맵: 풀밭, 가장자리 벽, 마을 자리의 광장.
fn generate() -> Vec<u8> {
    let last = (MAP_SIZE - 1) as u8;
    let mut tiles = Vec::with_capacity(MAP_SIZE * MAP_SIZE);
    for y in 0..=last {
        for x in 0..=last {
            let at_edge = x == 0 || y == 0 || x == last || y == last;
            tiles.push(match zone_at(Pos::new(x, y)) {
                _ if at_edge => WALL,
                Zone::Town => PLAZA,
                _ => GRASS,
            });
        }
    }
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn committed_map_is_current() {
        let saved = std::fs::read(PATH).expect("run `cargo run -p world --bin genmap` first");
        assert!(saved == generate(), "shared/map.bin이 생성 결과와 다르다");
    }
}
