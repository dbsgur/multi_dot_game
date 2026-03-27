//! 맵의 구역. 어디가 안전한지, 쓰러지면 어디에서 깨어나는지.

use std::sync::LazyLock;

use serde::Deserialize;

use super::{distance, read};
use crate::map::{Coord, Pos, index, tiles};

/// 부활하면 안전지대 한가운데에서 이만큼(칸) 안에 깨어난다.
const WAKE_RADIUS: u8 = 8;

/// `[왼쪽, 위, 오른쪽, 아래]`. 양 끝을 포함한다.
type Rect = [i32; 4];

/// `zones.json`의 한 줄. 앞에 있는 것이 이긴다.
#[derive(Debug, Deserialize)]
pub struct Zone {
    pub id: u8,
    pub key: String,
    /// 몬스터가 들어오지 못하고 싸울 수 없다.
    pub safe: bool,
    /// 바깥 땅에 권하는 환생 횟수와 거기서 나오는 장비의 단계.
    pub rebirths: Option<u16>,
    pub tier: Option<u8>,
    /// 여기서 쓰러지면 깨어나는 구역. 없으면 가장 가까운 안전지대다.
    home: Option<u8>,
    rects: Vec<Rect>,
}

struct Zones {
    list: Vec<Zone>,
    /// 칸마다 `list`에서 몇 번째인지. 보이는 것이 움직일 때마다 묻는 값이라 한 번만 칠해 둔다.
    tiles: Vec<u8>,
    /// 몬스터를 놓지 않는 길과 안전지대 둘레.
    quiet: Vec<Rect>,
}

static ZONES: LazyLock<Zones> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct File {
        zones: Vec<Zone>,
        quiet: Vec<Rect>,
    }
    let text = include_str!("../../../../shared/data/zones.json");
    let File { zones: list, quiet } = read(text, "zones").expect("zones.json is valid");
    let first = |at| list.iter().position(|zone| zone.covers(at));
    let tiles = tiles().map(|at| first(at).expect("every tile is in a zone") as u8);
    Zones {
        tiles: tiles.collect(),
        list,
        quiet,
    }
});

/// `at`에서 네모까지 가로와 세로로 떨어진 칸의 합. 안이면 0이다.
fn away(&[left, top, right, bottom]: &Rect, (x, y): Pos) -> i32 {
    let past = |at: i32, from: i32, to: i32| (from - at).max(at - to).max(0);
    past(x.into(), left, right) + past(y.into(), top, bottom)
}

impl Zone {
    fn away(&self, at: Pos) -> i32 {
        let each = self.rects.iter().map(|rect| away(rect, at));
        each.min().unwrap_or(i32::MAX)
    }

    fn covers(&self, at: Pos) -> bool {
        self.away(at) == 0
    }

    /// 부활하거나 건너온 사람이 나타날 수 있는 칸인지.
    pub fn wakes(&self, at: Pos) -> bool {
        let [left, top, right, bottom] = self.rects[0];
        let middle = |from: i32, to: i32| (from + to + 1).div_euclid(2) as Coord;
        let center = (middle(left, right), middle(top, bottom));
        self.covers(at) && distance(center, at) <= WAKE_RADIUS
    }
}

pub fn zones() -> &'static [Zone] {
    &ZONES.list
}

/// 모두가 시작하고, 환생하면 돌아가는 마을.
pub fn first_town() -> &'static Zone {
    &ZONES.list[0]
}

/// 맵 밖이면 `None`.
pub fn zone_at(at: Pos) -> Option<&'static Zone> {
    index(at).map(|index| &ZONES.list[usize::from(ZONES.tiles[index])])
}

/// 안전지대 안인지.
pub fn in_town(at: Pos) -> bool {
    zone_at(at).is_some_and(|zone| zone.safe)
}

/// `at`에서 쓰러지면 깨어나는 안전지대.
pub fn home_of(at: Pos) -> &'static Zone {
    let home = zone_at(at).and_then(|zone| zone.home);
    let mut named = zones().iter().filter(|zone| Some(zone.id) == home);
    let nearest = || {
        let safe = zones().iter().filter(|zone| zone.safe);
        safe.min_by_key(|zone| zone.away(at))
    };
    named.next().or_else(nearest).expect("there is a safe zone")
}

/// 몬스터를 놓지 않는 칸인지. 안전지대와 다르게 쫓아온 몬스터는 들어올 수 있다.
pub fn is_quiet(at: Pos) -> bool {
    ZONES.quiet.iter().any(|rect| away(rect, at) == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(places: &[Pos], key: impl Fn(Pos) -> &'static Zone) -> Vec<&'static str> {
        places.iter().map(|&at| key(at).key.as_str()).collect()
    }

    #[test]
    fn zones_follow_the_table_on_both_sides_of_zero() {
        let named = |places: &[Pos]| keys(places, |at| zone_at(at).unwrap());
        let center = [(104, 151), (103, 128), (72, 128), (128, 220)];
        assert_eq!(named(&center), ["town", "beginner", "middle", "advanced"]);
        let edges = [(-1, 0), (0, -1), (0, 256), (256, 0)];
        assert_eq!(named(&edges), ["west_1", "heaven", "hell_west", "east_1"]);
        let corners = [(-112, 81), (-113, 81), (-448, -352), (703, 607)];
        assert_eq!(
            named(&corners),
            ["west_town", "west_3", "space_3", "space_3"]
        );
        assert!(zone_at((704, 0)).is_none() && !in_town((0, -353)));
        assert_eq!(zones().iter().filter(|zone| zone.safe).count(), 5);
    }

    #[test]
    fn the_fallen_wake_at_the_home_of_their_zone_or_at_the_nearest_town() {
        let home = |places: &[Pos]| keys(places, home_of);
        let center = [(10, 10), (128, 220), (128, 128)];
        assert_eq!(home(&center), ["town"; 3]);
        let outside = [(260, 0), (-120, -100), (10, -80), (10, 390), (330, 100)];
        let homes = [
            "east_town",
            "west_town",
            "heaven_town",
            "hell_town",
            "east_town",
        ];
        assert_eq!(home(&outside), homes);
        // 우주에는 정해진 곳이 없다. (430, -150)은 동쪽까지 63 + 231칸, 북쪽까지 272 + 60칸이다.
        let space = [(430, -150), (-430, 600), (123, -300), (135, 500)];
        let homes = ["east_town", "west_town", "heaven_town", "hell_town"];
        assert_eq!(home(&space), homes);
    }

    #[test]
    fn people_wake_within_eight_tiles_of_the_middle() {
        let wakes = |key: &str, at| {
            let zone = zones().iter().find(|zone| zone.key == key).unwrap();
            zone.wakes(at)
        };
        assert!(wakes("town", (120, 136)) && !wakes("town", (119, 128)));
        assert!(!wakes("east_town", (128, 128)));
        // 짝수 칸의 한가운데는 언제나 오른쪽 아래의 것이다. 0보다 작은 쪽에서도 같다.
        assert!(wakes("heaven_town", (123, -76)) && !wakes("heaven_town", (123, -77)));
        assert!(wakes("heaven_town", (123, -60)) && !wakes("heaven_town", (123, -59)));
        assert!(wakes("west_town", (-88, 111)) && !wakes("west_town", (-71, 119)));
    }

    #[test]
    fn the_roads_and_the_edges_of_towns_are_quiet() {
        assert!(is_quiet((256, 107)) && is_quiet((-1, 147)) && is_quiet((296, 73)));
        assert!(!is_quiet((256, 100)) && !is_quiet((128, 60)) && !is_quiet((295, 73)));
    }
}
