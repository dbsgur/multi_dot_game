//! 구역. 어디까지인지와 무엇이 다른지는 `shared/data/zones.json`에 있다.

use std::sync::LazyLock;

use serde::{Deserialize, Deserializer};

use crate::map::{MAP_SIZE, Pos, index_of};

const ZONES_JSON: &str = include_str!("../../../shared/data/zones.json");

/// `zones.json`의 번호. 표에 있는 번호만 만들어진다.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Zone(u8);

#[derive(Deserialize)]
struct Def {
    id: u8,
    key: String,
    /// 어려운 순서.
    rank: u8,
    /// 몬스터가 들어오지 못하고 싸울 수 없다.
    safe: bool,
    /// `[왼쪽, 위, 오른쪽, 아래]`. 양 끝을 포함한다.
    rects: Vec<[i16; 4]>,
}

struct Zones {
    defs: Vec<Def>,
    /// 칸마다 구역 번호. 몬스터마다 묻는 값이라 한 번만 칠해 둔다.
    tiles: Vec<u8>,
}

static ZONES: LazyLock<Zones> = LazyLock::new(|| {
    Zones::parse(ZONES_JSON).unwrap_or_else(|why| panic!("shared/data: zones: {why}"))
});

pub fn zone_at(pos: Pos) -> Zone {
    Zone(ZONES.tiles[index_of(pos)])
}

impl Zone {
    /// 처음 시작하는 안전지대.
    pub const HOME: Zone = Zone(0);

    pub fn named(key: &str) -> Option<Zone> {
        let mut defs = ZONES.defs.iter();
        defs.find(|def| def.key == key).map(|def| Zone(def.id))
    }

    pub fn is_safe(self) -> bool {
        self.def().safe
    }

    pub fn rank(self) -> u8 {
        self.def().rank
    }

    fn def(self) -> &'static Def {
        &ZONES.defs[usize::from(self.0)]
    }
}

impl std::fmt::Debug for Zone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.def().key)
    }
}

impl<'de> Deserialize<'de> for Zone {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let id = u8::deserialize(from)?;
        match ZONES.defs.get(usize::from(id)) {
            Some(_) => Ok(Zone(id)),
            None => Err(serde::de::Error::custom(format!("there is no zone {id}"))),
        }
    }
}

impl Zones {
    fn parse(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct File {
            zones: Vec<Def>,
        }
        let File { zones: defs } = serde_json::from_str(text).map_err(|why| why.to_string())?;
        for (index, def) in defs.iter().enumerate() {
            if usize::from(def.id) != index {
                return Err(format!("{}: ids must count up from 0", def.key));
            }
            if defs[..index].iter().any(|other| other.key == def.key) {
                return Err(format!("{}: key is used twice", def.key));
            }
        }
        if !defs.first().is_some_and(|home| home.safe) {
            return Err("the first zone must be safe to start in".to_owned());
        }

        // 앞에 있는 구역이 이기므로 뒤에서부터 칠한다.
        let mut tiles = vec![u8::MAX; MAP_SIZE * MAP_SIZE];
        for def in defs.iter().rev() {
            for &[left, top, right, bottom] in &def.rects {
                let on_map = |at: i16| usize::try_from(at).is_ok_and(|at| at < MAP_SIZE);
                if ![left, top, right, bottom].into_iter().all(on_map)
                    || left > right
                    || top > bottom
                {
                    return Err(format!("{}: a rect is not on the map", def.key));
                }
                for y in top..=bottom {
                    let row = y as usize * MAP_SIZE;
                    tiles[row + left as usize..=row + right as usize].fill(def.id);
                }
            }
        }
        if tiles.contains(&u8::MAX) {
            return Err("some tiles belong to no zone".to_owned());
        }
        Ok(Self { defs, tiles })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_follow_the_table_in_game_rules() {
        let cases = [
            (128, 128, "town"),
            (104, 151, "town"),
            (103, 128, "beginner"),
            (152, 152, "beginner"),
            (182, 73, "beginner"),
            (183, 73, "middle"),
            (219, 36, "middle"),
            (220, 128, "advanced"),
            (0, 0, "advanced"),
            (228, 236, "advanced"),
        ];
        for (x, y, key) in cases {
            let zone = zone_at(Pos::new(x, y));
            assert_eq!(Some(zone), Zone::named(key), "({x}, {y})");
        }
        assert_eq!(Zone::named("town"), Some(Zone::HOME));
        assert_eq!(Zone::named("nowhere"), None);
    }

    #[test]
    fn a_broken_table_is_rejected() {
        let zone = |id: u8, key: &str, safe: bool, rects: &str| {
            format!(
                r#"{{"id": {id}, "key": "{key}", "rank": 0, "safe": {safe}, "rects": {rects}}}"#
            )
        };
        let all = "[[0, 0, 255, 255]]";
        let cases = [
            (vec![zone(1, "a", true, all)], "count up"),
            (
                vec![zone(0, "a", true, all), zone(1, "a", false, all)],
                "used twice",
            ),
            (vec![zone(0, "a", false, all)], "safe"),
            (vec![], "safe"),
            (vec![zone(0, "a", true, "[[0, 0, 256, 255]]")], "on the map"),
            (
                vec![zone(0, "a", true, "[[-1, 0, 255, 255]]")],
                "on the map",
            ),
            (vec![zone(0, "a", true, "[[9, 0, 8, 255]]")], "on the map"),
            (vec![zone(0, "a", true, "[[0, 0, 255, 254]]")], "no zone"),
        ];
        for (zones, why) in cases {
            let text = format!(r#"{{"zones": [{}]}}"#, zones.join(","));
            let error = Zones::parse(&text).err().unwrap_or_default();
            assert!(error.contains(why), "{text}: {error}");
        }
    }
}
