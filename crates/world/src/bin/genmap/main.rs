//! `shared/map.bin`을 만든다. `cargo run -p world --bin genmap`

mod canvas;
mod curve;
mod finish;
mod noise;
mod places;
mod wild;

use canvas::Canvas;
use places::{BOSS_ALTAR, LANDMARKS, TOWN};
use wild::Wild;
use world::{Map, fnv1a};

const MAP_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/map.bin");

fn main() -> std::io::Result<()> {
    let bytes = generate();
    Map::load(&bytes).expect("generated map is valid");
    std::fs::write(MAP_FILE, &bytes)?;
    println!(
        "{MAP_FILE}: {} bytes, hash {:08x}",
        bytes.len(),
        fnv1a(&bytes)
    );
    Ok(())
}

fn generate() -> Vec<u8> {
    let mut map = Canvas::new(wild::soil);
    let wild = Wild::new();
    wild.flood(&mut map);
    wild.pave(&mut map);
    wild.plant(&mut map);
    for place in LANDMARKS {
        map.stamp(place);
    }
    wild.rampart(&mut map);
    wild.enclose(&mut map);
    map.stamp(&TOWN);
    map.stamp(&BOSS_ALTAR);
    finish::fill_narrow_gaps(&mut map);
    finish::settle_rocks(&mut map);
    map.into_tiles()
}

#[cfg(test)]
mod tests {
    use super::*;
    use canvas::{SIZE, cells, tile};
    use serde_json::Value;
    use world::{Pos, Zone, zone_at};

    const TOWN_MIN: i32 = 104;
    const TOWN_MAX: i32 = 151;

    /// 저장된 맵. 생성 결과와 같은지는 `committed_map_is_current`가 본다.
    struct Saved {
        bytes: Vec<u8>,
        map: Map,
    }

    impl Saved {
        fn load() -> Self {
            let bytes = std::fs::read(MAP_FILE).expect("run `cargo run -p world --bin genmap`");
            let map = Map::load(&bytes).unwrap();
            Self { bytes, map }
        }

        fn tile(&self, x: i32, y: i32) -> u8 {
            self.bytes[(y * SIZE + x) as usize]
        }

        fn open(&self, x: i32, y: i32) -> bool {
            self.map.is_walkable(pos(x, y))
        }
    }

    fn pos(x: i32, y: i32) -> Pos {
        Pos::new(x as i16, y as i16)
    }

    /// 이어진 `true`가 `min`개 이상인 구간의 수.
    fn runs(line: impl Iterator<Item = bool>, min: usize) -> usize {
        let line: Vec<bool> = line.collect();
        line.split(|open| !open)
            .filter(|run| run.len() >= min)
            .count()
    }

    /// 한가운데를 도는 정사각형 고리의 네 변. 변마다 `(안쪽 칸, 바깥쪽 칸)`을 차례로 준다.
    fn sides(min: i32, max: i32) -> [Vec<[(i32, i32); 2]>; 4] {
        [
            (min..=max).map(|x| [(x, min), (x, min - 1)]).collect(),
            (min..=max).map(|x| [(x, max), (x, max + 1)]).collect(),
            (min..=max).map(|y| [(min, y), (min - 1, y)]).collect(),
            (min..=max).map(|y| [(max, y), (max + 1, y)]).collect(),
        ]
    }

    #[test]
    fn committed_map_is_current() {
        assert!(
            Saved::load().bytes == generate(),
            "shared/map.bin이 생성 결과와 다르다"
        );
    }

    #[test]
    fn tile_numbers_match_tiles_json() {
        let json: Value =
            serde_json::from_str(include_str!("../../../../../shared/data/tiles.json")).unwrap();
        let ids: Vec<(u64, &str)> = json["tiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (t["id"].as_u64().unwrap(), t["name"].as_str().unwrap()))
            .collect();
        let expected = [
            (tile::GRASS, "grass"),
            (tile::FLOWERS, "flowers"),
            (tile::PATH, "path"),
            (tile::PLAZA, "plaza"),
            (tile::WATER, "water"),
            (tile::TREE, "tree"),
            (tile::ROCK, "rock"),
            (tile::WALL, "wall"),
            (tile::HOUSE, "house"),
            (tile::DRY_GRASS, "dry_grass"),
            (tile::DIRT, "dirt"),
            (tile::DEAD_TREE, "dead_tree"),
            (tile::ASH, "ash"),
            (tile::CRACKED, "cracked"),
            (tile::DARK_TREE, "dark_tree"),
            (tile::ALTAR, "altar"),
            (tile::BRIDGE, "bridge"),
            (tile::SHOP_NPC, "shop_npc"),
            (tile::SMITH_NPC, "smith_npc"),
            (tile::FENCE, "fence"),
        ];
        assert_eq!(ids, expected.map(|(id, name)| (u64::from(id), name)));
    }

    /// 두 칸 폭으로 다 갈 수 있으면, 한 칸씩 걸어서도 갇힌 곳이 없다.
    #[test]
    fn every_open_tile_is_reached_from_town_two_tiles_wide() {
        let saved = Saved::load();
        let reached = finish::two_wide_reach(&saved.map);
        for ((x, y), reached) in cells().zip(reached) {
            assert_eq!(saved.open(x, y), reached, "({x}, {y})");
        }
    }

    #[test]
    fn hunting_zones_have_room_to_fight() {
        let saved = Saved::load();
        for zone in ["beginner", "middle", "advanced"].map(|key| Zone::named(key).unwrap()) {
            let tiles: Vec<_> = cells()
                .filter(|&(x, y)| zone_at(pos(x, y)) == zone)
                .collect();
            let open = tiles.iter().filter(|&&(x, y)| saved.open(x, y)).count();
            let percent = open * 100 / tiles.len();
            assert!((78..90).contains(&percent), "{zone:?}: {percent}%");
        }
    }

    /// 사방 어디로 가든 다음 구역으로 가는 길이 둘 이상이다.
    #[test]
    fn neighbouring_zones_meet_at_several_places_on_each_side() {
        let saved = Saved::load();
        for (min, max) in [(73, 182), (36, 219)] {
            for side in sides(min, max) {
                let ways = side
                    .iter()
                    .map(|ends| ends.iter().all(|&(x, y)| saved.open(x, y)));
                assert!(runs(ways, 3) >= 2, "{:?}", side[0]);
            }
        }
    }

    #[test]
    fn town_wall_has_one_wide_gate_in_the_middle_of_each_side() {
        let saved = Saved::load();
        for side in sides(TOWN_MIN, TOWN_MAX) {
            let gate: Vec<usize> = (0..side.len())
                .filter(|&i| saved.open(side[i][0].0, side[i][0].1))
                .collect();
            assert_eq!(gate, (21..=26).collect::<Vec<_>>(), "{:?}", side[0]);
            for i in gate {
                let (x, y) = side[i][1];
                assert!(saved.open(x, y), "blocked outside the gate: ({x}, {y})");
            }
        }
    }

    #[test]
    fn spawn_area_is_open() {
        let saved = Saved::load();
        for (x, y) in cells().filter(|&(x, y)| pos(x, y).distance(Pos::new(128, 128)) <= 8) {
            assert!(saved.open(x, y), "({x}, {y})");
        }
    }

    #[test]
    fn each_npc_stands_once_in_town_facing_open_ground() {
        let saved = Saved::load();
        for npc in [tile::SHOP_NPC, tile::SMITH_NPC] {
            let found: Vec<_> = cells().filter(|&(x, y)| saved.tile(x, y) == npc).collect();
            let [(x, y)] = found[..] else {
                panic!("tile {npc} at {found:?}");
            };
            assert!(zone_at(pos(x, y)).is_safe());
            for (x, y) in
                cells().filter(|c| (x - 1..=x + 1).contains(&c.0) && (y + 1..=y + 3).contains(&c.1))
            {
                assert!(saved.open(x, y), "({x}, {y})");
            }
        }
    }

    #[test]
    fn boss_has_an_open_altar() {
        let json: Value =
            serde_json::from_str(include_str!("../../../../../shared/data/monsters.json")).unwrap();
        let at = |key: &str| json["boss"][key].as_i64().unwrap() as i16;
        let boss = Pos::new(at("x"), at("y"));
        let saved = Saved::load();
        assert_eq!(saved.tile(boss.x.into(), boss.y.into()), tile::ALTAR);
        for (x, y) in cells().filter(|&(x, y)| pos(x, y).distance(boss) <= 8) {
            assert!(saved.open(x, y), "({x}, {y})");
        }
    }

    #[test]
    fn bridges_join_both_banks() {
        let saved = Saved::load();
        for &(left, top, right, bottom) in wild::BRIDGES {
            let banks: Vec<_> = if right - left > bottom - top {
                (top..=bottom)
                    .flat_map(|y| [(left - 1, y), (right + 1, y)])
                    .collect()
            } else {
                (left..=right)
                    .flat_map(|x| [(x, top - 1), (x, bottom + 1)])
                    .collect()
            };
            for (x, y) in banks {
                assert!(saved.open(x, y), "({x}, {y})");
            }
        }
    }

    #[test]
    fn map_edge_is_closed() {
        let saved = Saved::load();
        let edge = SIZE - 1;
        for (x, y) in cells().filter(|&(x, y)| x == 0 || y == 0 || x == edge || y == edge) {
            assert!(!saved.open(x, y), "({x}, {y})");
        }
    }
}
