//! 처음부터 있던 256×256. 넓은 맵의 한가운데에 그대로 붙는다.

use crate::canvas::Canvas;
use crate::finish;
use crate::layout::CENTER;
use crate::places::{BOSS_ALTAR, LANDMARKS, TOWN};
use crate::wild::{self, Wild};

pub fn paint() -> Canvas {
    let mut map = Canvas::new(CENTER, wild::soil);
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
    finish::fill_narrow_gaps(&mut map, CENTER.center(), finish::old_blocker);
    finish::settle_rocks(&mut map);
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{SIZE, cells, tile};
    use crate::data::{ZONES, is_walkable, zone_at};
    use crate::layout::Rect;
    use crate::{finish, frame, wild};
    use serde_json::Value;
    use world::fnv1a;

    const TOWN_MIN: i32 = 104;
    const TOWN_MAX: i32 = 151;

    fn open(map: &Canvas, x: i32, y: i32) -> bool {
        is_walkable(map.tile(x, y))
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
    fn the_first_map_never_changes() {
        assert_eq!(fnv1a(&paint().into_tiles()), 0xbbae_4bab);
    }

    #[test]
    fn committed_map_is_current() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/map.bin");
        let saved = std::fs::read(path).expect("run `cargo run -p world --bin genmap`");
        let made = frame::paint().map.into_tiles();
        assert!(saved == made, "shared/map.bin이 생성 결과와 다르다");
    }

    /// 두 칸 폭으로 다 갈 수 있으면, 한 칸씩 걸어서도 갇힌 곳이 없다.
    #[test]
    fn every_open_tile_is_reached_from_town_two_tiles_wide() {
        let map = paint();
        let reached = finish::two_wide_reach(&map, CENTER.center());
        for ((x, y), reached) in cells().zip(reached) {
            assert_eq!(open(&map, x, y), reached, "({x}, {y})");
        }
    }

    #[test]
    fn hunting_zones_have_room_to_fight() {
        let map = paint();
        for key in ["beginner", "middle", "advanced"] {
            let zone = ZONES.zones.iter().position(|zone| zone.key == key);
            let tiles: Vec<_> = cells().filter(|&(x, y)| zone_at(x, y) == zone).collect();
            let open = tiles.iter().filter(|&&(x, y)| open(&map, x, y)).count();
            let percent = open * 100 / tiles.len();
            assert!((78..90).contains(&percent), "{key}: {percent}%");
        }
    }

    /// 사방 어디로 가든 다음 구역으로 가는 길이 둘 이상이다.
    #[test]
    fn neighbouring_zones_meet_at_several_places_on_each_side() {
        let map = paint();
        for (min, max) in [(73, 182), (36, 219)] {
            for side in sides(min, max) {
                let ways = side
                    .iter()
                    .map(|ends| ends.iter().all(|&(x, y)| open(&map, x, y)));
                assert!(runs(ways, 3) >= 2, "{:?}", side[0]);
            }
        }
    }

    #[test]
    fn town_wall_has_one_wide_gate_in_the_middle_of_each_side() {
        let map = paint();
        for side in sides(TOWN_MIN, TOWN_MAX) {
            let gate: Vec<usize> = (0..side.len())
                .filter(|&i| open(&map, side[i][0].0, side[i][0].1))
                .collect();
            assert_eq!(gate, (21..=26).collect::<Vec<_>>(), "{:?}", side[0]);
            for i in gate {
                let (x, y) = side[i][1];
                assert!(open(&map, x, y), "blocked outside the gate: ({x}, {y})");
            }
        }
    }

    #[test]
    fn spawn_area_is_open() {
        let map = paint();
        for (x, y) in Rect::around(128, 128, 8).cells() {
            assert!(open(&map, x, y), "({x}, {y})");
        }
    }

    #[test]
    fn each_npc_stands_once_in_town_facing_open_ground() {
        let map = paint();
        for npc in [tile::SHOP_NPC, tile::SMITH_NPC] {
            let found: Vec<_> = cells().filter(|&(x, y)| map.tile(x, y) == npc).collect();
            let [(x, y)] = found[..] else {
                panic!("tile {npc} at {found:?}");
            };
            assert_eq!(zone_at(x, y), Some(0));
            for (x, y) in Rect::new(x - 1, y + 1, x + 1, y + 3).cells() {
                assert!(open(&map, x, y), "({x}, {y})");
            }
        }
    }

    #[test]
    fn boss_has_an_open_altar() {
        let json: Value =
            serde_json::from_str(include_str!("../../../../../shared/data/monsters.json")).unwrap();
        let at = |key: &str| json["boss"][key].as_i64().unwrap() as i32;
        let (x, y) = (at("x"), at("y"));
        let map = paint();
        assert_eq!(map.tile(x, y), tile::ALTAR);
        for (x, y) in Rect::around(x, y, 8).cells() {
            assert!(open(&map, x, y), "({x}, {y})");
        }
    }

    #[test]
    fn bridges_join_both_banks() {
        let map = paint();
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
                assert!(open(&map, x, y), "({x}, {y})");
            }
        }
    }

    #[test]
    fn map_edge_is_closed() {
        let map = paint();
        let edge = SIZE - 1;
        for (x, y) in cells().filter(|&(x, y)| x == 0 || y == 0 || x == edge || y == edge) {
            assert!(!open(&map, x, y), "({x}, {y})");
        }
    }
}
