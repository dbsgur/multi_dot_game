//! 구역. 어디까지인지와 무엇이 다른지는 `shared/data/zones.json`에 있다.

use std::sync::LazyLock;

use serde::{Deserialize, Deserializer};

use crate::map::{Pos, TILES, index_of};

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
    /// 여기서 쓰러지면 깨어나는 안전지대. 없으면 가장 가까운 곳이다.
    home: Option<u8>,
    rects: Vec<Rect>,
    /// 혼자 갈 때 권하는 환생 횟수. 바깥 사냥터에만 `tier`와 함께 적혀 있다.
    rebirths: Option<u16>,
    /// 나오는 장비의 단계.
    tier: Option<u8>,
}

/// 환생한 사람이 가는 바깥 사냥터.
pub(crate) struct Outer {
    pub tier: u8,
}

/// `[왼쪽, 위, 오른쪽, 아래]`. 양 끝을 포함한다.
type Rect = [i16; 4];

struct Zones {
    defs: Vec<Def>,
    /// 칸마다 구역 번호. 몬스터마다 묻는 값이라 한 번만 칠해 둔다.
    tiles: Vec<u8>,
    /// 칸마다, 몬스터가 스스로 들어서지 않는 곳인지.
    quiet: Vec<bool>,
}

static ZONES: LazyLock<Zones> = LazyLock::new(|| {
    Zones::parse(ZONES_JSON).unwrap_or_else(|why| panic!("shared/data: zones: {why}"))
});

pub fn zone_at(pos: Pos) -> Zone {
    Zone(ZONES.tiles[index_of(pos)])
}

/// 몬스터가 나오거나 어슬렁거리지 않는 곳인지. 문과 안전지대를 잇는 길이다. 쫓아올 수는 있다.
pub(crate) fn is_quiet(pos: Pos) -> bool {
    ZONES.quiet[index_of(pos)]
}

/// `pos`에서 쓰러지면 깨어나는 안전지대.
pub(crate) fn home_of(pos: Pos) -> Zone {
    ZONES.home_of(zone_at(pos), pos)
}

impl Zone {
    /// 처음 시작하는 안전지대.
    pub const HOME: Zone = Zone(0);

    pub(crate) fn numbered(id: u8) -> Option<Zone> {
        ZONES.defs.get(usize::from(id)).map(|def| Zone(def.id))
    }

    pub fn named(key: &str) -> Option<Zone> {
        let mut defs = ZONES.defs.iter();
        defs.find(|def| def.key == key).map(|def| Zone(def.id))
    }

    /// 표에 적힌 차례대로의 안전지대들.
    pub(crate) fn safe_ones() -> impl Iterator<Item = Zone> {
        let defs = ZONES.defs.iter().filter(|def| def.safe);
        defs.map(|def| Zone(def.id))
    }

    /// 안전지대의 한가운데. 가운데 칸이 둘이면 오른쪽과 아래의 것이다. `/ 2`는 0보다 작은
    /// 자리에서 반대쪽 것을 고른다.
    pub(crate) fn center(self) -> Pos {
        let [left, top, right, bottom] = self.def().rects[0];
        Pos::new((left + right + 1) >> 1, (top + bottom + 1) >> 1)
    }

    pub fn is_safe(self) -> bool {
        self.def().safe
    }

    pub fn rank(self) -> u8 {
        self.def().rank
    }

    /// 가운데 땅과 안전지대면 `None`.
    pub(crate) fn outer(self) -> Option<Outer> {
        // 권하는 환생 횟수는 화면이 알려 줄 뿐, 서버의 셈에는 쓰이지 않는다.
        self.def().tier.map(|tier| Outer { tier })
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
            quiet: Vec<Rect>,
        }
        let File { zones: defs, quiet } =
            serde_json::from_str(text).map_err(|why| why.to_string())?;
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
        // 가 본 곳을 한 바이트에 기억한다.
        if defs.iter().filter(|def| def.safe).count() > 8 {
            return Err("more than 8 safe zones".to_owned());
        }
        for def in &defs {
            let is_home = |home: u8| defs.get(usize::from(home)).is_some_and(|home| home.safe);
            if def.safe && def.home != Some(def.id) || !def.home.is_none_or(is_home) {
                return Err(format!("{}: its home is not a safe zone", def.key));
            }
            if def.rebirths.is_some() != def.tier.is_some() || def.safe && def.tier.is_some() {
                return Err(format!(
                    "{}: rebirths and tier go together, outside safe zones",
                    def.key
                ));
            }
            if def.safe && def.rects.len() != 1 {
                return Err(format!("{}: a safe zone is one rect", def.key));
            }
        }

        // 앞에 있는 구역이 이기므로 뒤에서부터 칠한다.
        let mut tiles = vec![u8::MAX; TILES];
        for def in defs.iter().rev() {
            for &rect in &def.rects {
                paint(&mut tiles, rect, def.id).map_err(|why| format!("{}: {why}", def.key))?;
            }
        }
        if tiles.contains(&u8::MAX) {
            return Err("some tiles belong to no zone".to_owned());
        }
        let mut still = vec![false; TILES];
        for rect in quiet {
            paint(&mut still, rect, true).map_err(|why| format!("quiet: {why}"))?;
        }
        Ok(Self {
            defs,
            tiles,
            quiet: still,
        })
    }

    fn home_of(&self, zone: Zone, pos: Pos) -> Zone {
        let away = |def: &Def| {
            let [left, top, right, bottom] = def.rects[0];
            let off = |at: i16, from: i16, to: i16| at.abs_diff(at.clamp(from, to));
            off(pos.x, left, right) + off(pos.y, top, bottom)
        };
        let nearest = || {
            let safe = self.defs.iter().filter(|def| def.safe);
            safe.min_by_key(|def| away(def))
                .expect("the first is safe")
                .id
        };
        Zone(self.defs[usize::from(zone.0)].home.unwrap_or_else(nearest))
    }
}

fn paint<T: Copy>(tiles: &mut [T], rect: Rect, value: T) -> Result<(), &'static str> {
    let [left, top, right, bottom] = rect;
    let corners = [Pos::new(left, top), Pos::new(right, bottom)];
    if !corners.iter().all(|pos| pos.is_on_map()) || left > right || top > bottom {
        return Err("a rect is not on the map");
    }
    for y in top..=bottom {
        tiles[index_of(Pos::new(left, y))..=index_of(Pos::new(right, y))].fill(value);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{HEIGHT, LEFT, TOP, WIDTH};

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
            let home = if safe {
                format!(r#""home": {id}, "#)
            } else {
                String::new()
            };
            format!(
                r#"{{"id": {id}, "key": "{key}", "rank": 0, "safe": {safe}, {home}"rects": {rects}}}"#
            )
        };
        let (right, bottom) = (LEFT + WIDTH as i16 - 1, TOP + HEIGHT as i16 - 1);
        let rect = |left, top, right, bottom| format!("[[{left}, {top}, {right}, {bottom}]]");
        let all = &rect(LEFT, TOP, right, bottom);
        let town = || zone(0, "a", true, all);
        let cases = [
            (vec![zone(1, "a", true, all)], "count up"),
            (vec![town(), zone(1, "a", false, all)], "used twice"),
            (vec![zone(0, "a", false, all)], "safe"),
            (vec![], "safe"),
            (
                vec![zone(0, "a", true, &rect(LEFT, TOP, right + 1, bottom))],
                "on the map",
            ),
            (
                vec![zone(0, "a", true, &rect(LEFT - 1, TOP, right, bottom))],
                "on the map",
            ),
            (
                vec![zone(0, "a", true, &rect(9, TOP, 8, bottom))],
                "on the map",
            ),
            (
                vec![zone(0, "a", true, &rect(LEFT, TOP, right, bottom - 1))],
                "no zone",
            ),
            (
                vec![zone(0, "a", true, "[[0, 0, 9, 9], [0, 0, 9, 9]]")],
                "one rect",
            ),
            (vec![town().replace(r#""home": 0, "#, "")], "home"),
            (
                (0..9)
                    .map(|id| zone(id, &format!("z{id}"), true, all))
                    .collect(),
                "8 safe",
            ),
            (
                vec![
                    town(),
                    zone(1, "b", false, all).replace("rects", r#"home": 1, "rects"#),
                ],
                "home",
            ),
            (
                vec![
                    town(),
                    zone(1, "b", false, all).replace("rects", r#"home": 2, "rects"#),
                ],
                "home",
            ),
            (
                vec![
                    town(),
                    zone(1, "b", false, all).replace("rects", r#"rebirths": 2, "rects"#),
                ],
                "go together",
            ),
            (
                vec![town().replace("rects", r#"rebirths": 2, "tier": 4, "rects"#)],
                "outside safe zones",
            ),
        ];
        let table = |zones: &[String], quiet: &str| {
            Zones::parse(&format!(
                r#"{{"zones": [{}], "quiet": {quiet}}}"#,
                zones.join(",")
            ))
        };
        for (zones, why) in cases {
            let error = table(&zones, "[]").err().unwrap_or_default();
            assert!(error.contains(why), "{zones:?}: {error}");
        }
        assert!(table(&[town()], "[]").is_ok());
        let error = table(&[town()], &rect(0, TOP - 1, 9, 9)).err().unwrap();
        assert!(error.contains("quiet"), "{error}");
    }

    /// 멀리 갈수록 더 환생해야 하고, 장비는 뒤로 가지 않는다.
    #[test]
    fn the_outer_lands_come_in_order() {
        let mut lands: Vec<_> = (0..).map_while(Zone::numbered).collect();
        lands.retain(|zone| zone.outer().is_some());
        lands.sort_by_key(|zone| zone.rank());
        let outer = lands
            .iter()
            .filter_map(|zone| Some((zone.def().rebirths?, zone.outer()?)));
        let told: Vec<_> = outer
            .map(|(rebirths, outer)| (rebirths, outer.tier))
            .collect();
        assert_eq!(told.len(), 13);
        assert!(told.windows(2).all(|two| two[0].0 < two[1].0), "{told:?}");
        assert!(told.windows(2).all(|two| two[0].1 <= two[1].1), "{told:?}");
        assert_eq!((told[0].1, told[12].1), (4, 8));
        assert!(lands[0].rank() > Zone::named("advanced").unwrap().rank());
    }

    #[test]
    fn everyone_has_a_safe_home() {
        for def in &ZONES.defs {
            for &[left, top, right, bottom] in &def.rects {
                for pos in [Pos::new(left, top), Pos::new(right, bottom)] {
                    assert!(home_of(pos).is_safe(), "{}", def.key);
                }
            }
        }
        assert_eq!(home_of(Pos::new(0, 0)), Zone::HOME);
    }

    #[test]
    fn the_center_of_a_safe_zone_is_in_the_middle() {
        assert_eq!(Zone::HOME.center(), Pos::new(128, 128));
        let heaven = Zone::named("heaven_town").unwrap();
        assert_eq!(heaven.center(), Pos::new(123, -68));
        for zone in Zone::safe_ones() {
            let [left, top, right, bottom] = zone.def().rects[0];
            let Pos { x, y } = zone.center();
            for (before, after) in [(x - left, right - x), (y - top, bottom - y)] {
                assert!(before == after || before == after + 1, "{zone:?}");
            }
        }
    }
}
