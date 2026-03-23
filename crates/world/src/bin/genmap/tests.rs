//! 넓은 맵이 지킬 것. 땅마다의 것은 `cargo test -p world --bin genmap east`처럼 하나만 돌릴 수 있다.

use std::sync::LazyLock;

use crate::canvas::{Canvas, tile};
use crate::data::{TILES, ZONES, is_walkable, zone_at};
use crate::frame::{Lands, World, fixed_places, paint};
use crate::layout::{
    ALTAR_REACH, CENTER, INNER, REALMS, ROADS, Realm, Rect, WAKE_RADIUS, WORLD, Yard,
};
use crate::{center, finish};

static WIDE: LazyLock<World> = LazyLock::new(paint);

fn open(x: i32, y: i32) -> bool {
    WORLD.contains(x, y) && is_walkable(WIDE.map.tile(x, y))
}

fn closed(rect: Rect) -> Option<(i32, i32)> {
    rect.cells().find(|&(x, y)| !open(x, y))
}

fn rect([left, top, right, bottom]: [i32; 4]) -> Rect {
    Rect::new(left, top, right, bottom)
}

/// `zones.json`의 `realm`이 어느 땅에 드는지.
fn realm_named(name: &str) -> Realm {
    match name {
        "초보자" => Realm::Center,
        "동양" => Realm::East,
        "서양" => Realm::West,
        "천국" | "극락" | "천국과 극락" => Realm::Sky,
        "서양지옥" | "동양지옥" | "두 지옥" => Realm::Hell,
        "우주" => Realm::Space,
        _ => panic!("unknown realm {name}"),
    }
}

/// 이 땅의 사냥터 번호.
fn hunting_zones(realm: Realm) -> impl Iterator<Item = usize> {
    let zones = ZONES.zones.iter().enumerate();
    zones
        .filter(move |(_, zone)| !zone.safe && realm_named(&zone.realm) == realm)
        .map(|(index, _)| index)
}

/// 띠와 메운 곳을 빼고 센다. 띠는 폭이 정해져 있어 좁은 구역일수록 비율을 크게 깎는다.
fn has_room_to_fight(realm: Realm) {
    let fits = match realm {
        Realm::Space => 65.0..=85.0,
        _ => 78.0..=90.0,
    };
    for zone in hunting_zones(realm) {
        let (mut all, mut walkable) = (0, 0);
        for ((x, y), rim) in WORLD.cells().zip(&WIDE.rim) {
            if !rim && realm.area().contains(x, y) && zone_at(x, y) == Some(zone) {
                all += 1;
                walkable += usize::from(open(x, y));
            }
        }
        let percent = 100.0 * walkable as f64 / all as f64;
        let name = &ZONES.zones[zone].name;
        assert!(fits.contains(&percent), "{name}: {percent:.1}%");
    }
}

fn haven_is_ready(realm: Realm) {
    let yard = Yard::of(realm).unwrap();
    let is_gate = |x, y| yard.gates.iter().any(|gate| gate.contains(x, y));
    for (x, y) in yard.rect.cells() {
        if yard.rect.depth(x, y) == 1 {
            assert_eq!(open(x, y), is_gate(x, y), "the wall at ({x}, {y})");
        }
    }
    for gate in yard.gates {
        assert_eq!(closed(gate), None, "the gate {gate:?}");
        assert_eq!(gate.width().max(gate.height()), 6);
    }
    for apron in yard.aprons() {
        assert_eq!(closed(apron), None, "outside a gate {apron:?}");
    }

    let (cx, cy) = yard.rect.center();
    let wake = Rect::around(cx, cy, WAKE_RADIUS);
    assert_eq!(closed(wake), None, "where people wake");
    for npc in [tile::SHOP_NPC, tile::SMITH_NPC] {
        let stands = |&(x, y): &(i32, i32)| WIDE.map.tile(x, y) == npc;
        let found: Vec<_> = realm.area().cells().filter(stands).collect();
        let [(x, y)] = found[..] else {
            panic!("tile {npc} at {found:?}");
        };
        assert!(yard.rect.contains(x, y), "npc outside at ({x}, {y})");
        assert!(wake.distance(x, y) <= 4, "npc is too far at ({x}, {y})");
        let front = Rect::new(x - 1, y + 1, x + 1, y + 3);
        assert_eq!(closed(front), None, "in front of the npc at ({x}, {y})");
    }
}

/// 볼거리의 글자 하나라도 다른 땅이나 틀이 놓는 것, 다른 볼거리에 걸리면 잘려 나간다.
fn sights_stand_clear(realm: Realm) {
    let fixed = fixed_places();
    let lands = Lands::new();
    let sights = lands.of(realm).sights();
    for (index, sight) in sights.iter().enumerate() {
        for (x, y, _) in sight.symbols() {
            let place = format!("the sight at {:?} reaches ({x}, {y})", sight.rect);
            assert_eq!(Realm::at(x, y), realm, "{place}: another land");
            assert!(!WIDE.rim[WIDE.map.index(x, y)], "{place}: the rim");
            assert!(!fixed.iter().any(|rect| rect.contains(x, y)), "{place}");
            let shared = |other: &crate::picture::Picture| other.rect.contains(x, y);
            assert!(
                !sights[..index].iter().any(shared),
                "{place}: another sight"
            );
        }
    }
}

fn has_sights_to_see(realm: Realm, least: usize) {
    let found = Lands::new().of(realm).sights().len();
    assert!(found >= least, "{realm:?} has {found} sights");
}

/// 크게 어울려 싸울 자리. 사방 여섯 칸이 모두 트인 네모를 겹치지 않게 센다.
fn has_clearings(realm: Realm) {
    const REACH: i32 = 6;
    // 왼쪽 위로 이어진 가장 큰 트인 네모의 한 변.
    let mut side = vec![0; WIDE.rim.len()];
    let mut found = vec![Vec::<(i32, i32)>::new(); ZONES.zones.len()];
    let area = realm.area();
    for (x, y) in area.cells().filter(|&(x, y)| open(x, y)) {
        let before = [(x - 1, y), (x, y - 1), (x - 1, y - 1)];
        let sides = before.map(|(x, y)| {
            let inside = area.contains(x, y);
            if inside {
                side[WIDE.map.index(x, y)]
            } else {
                0
            }
        });
        let here = 1 + sides.into_iter().min().unwrap();
        side[WIDE.map.index(x, y)] = here;
        if here <= 2 * REACH {
            continue;
        }
        let (x, y) = (x - REACH, y - REACH);
        let clearings = &mut found[zone_at(x, y).unwrap()];
        let apart = |&(ox, oy): &(i32, i32)| (x - ox).abs().max((y - oy).abs()) > 2 * REACH;
        if clearings.iter().all(apart) {
            clearings.push((x, y));
        }
    }
    for zone in hunting_zones(realm) {
        let name = &ZONES.zones[zone].name;
        assert!(found[zone].len() >= 9, "{name}: {:?}", found[zone]);
    }
}

macro_rules! land {
    ($name:ident, $realm:ident, $sights:literal $(, $haven:ident)?) => {
        mod $name {
            use super::*;

            #[test]
            fn has_room_to_fight() {
                super::has_room_to_fight(Realm::$realm);
            }

            #[test]
            fn has_clearings() {
                super::has_clearings(Realm::$realm);
            }

            #[test]
            fn sights_stand_clear() {
                super::sights_stand_clear(Realm::$realm);
            }

            #[test]
            fn has_sights_to_see() {
                super::has_sights_to_see(Realm::$realm, $sights);
            }

            $(
                #[test]
                fn $haven() {
                    haven_is_ready(Realm::$realm);
                }
            )?
        }
    };
}

land!(east, East, 3, haven_is_ready_for_people);
land!(west, West, 3, haven_is_ready_for_people);
land!(sky, Sky, 3, haven_is_ready_for_people);
land!(hell, Hell, 3, haven_is_ready_for_people);
land!(space, Space, 11);

/// 문을 되돌리면 옛 맵과 한 칸도 다르지 않다.
#[test]
fn center_changes_only_at_the_gates() {
    let old = center::paint();
    let mut inside = Canvas::new(CENTER, |x, y| WIDE.map.tile(x, y));
    let changed = CENTER
        .cells()
        .filter(|&(x, y)| inside.tile(x, y) != old.tile(x, y));
    let changed: Vec<_> = changed.collect();
    for &(x, y) in &changed {
        let gate = ROADS.iter().any(|road| road.gate.contains(x, y));
        assert!(gate, "({x}, {y}) is not in a gate");
        assert!(!is_walkable(old.tile(x, y)), "({x}, {y}) was already open");
        inside.put(x, y, old.tile(x, y));
    }
    assert_eq!(changed.len(), 101);
    assert!(inside.into_tiles() == old.into_tiles());
}

#[test]
fn the_same_map_comes_out_every_time() {
    assert!(
        paint().map.into_tiles()
            == WORLD
                .cells()
                .map(|(x, y)| WIDE.map.tile(x, y))
                .collect::<Vec<_>>()
    );
}

#[test]
fn tile_numbers_match_tiles_json() {
    let named: Vec<_> = TILES
        .iter()
        .map(|tile| (tile.id, tile.name.to_uppercase()))
        .collect();
    let expected = tile::ALL.iter().map(|&(id, name)| (id, name.to_owned()));
    assert_eq!(named, expected.collect::<Vec<_>>());
}

/// 선 것의 바닥은 걸을 수 있는 땅의 이름이거나, 옆 칸을 따라가는 `near`다.
#[test]
fn standing_tiles_name_a_ground() {
    for tile in TILES.iter() {
        let Some(ground) = &tile.ground else {
            continue;
        };
        let named = TILES.iter().any(|t| t.walkable && t.name == *ground);
        assert!(
            !tile.walkable && (named || ground == "near"),
            "{}",
            tile.name
        );
    }
}

#[test]
fn every_tile_is_in_the_table() {
    for (x, y) in WORLD.cells() {
        let tile = usize::from(WIDE.map.tile(x, y));
        assert!(tile < TILES.len(), "tile {tile} at ({x}, {y})");
    }
}

#[test]
fn every_tile_belongs_to_a_zone_of_its_land() {
    let realms: Vec<_> = ZONES.zones.iter().map(|z| realm_named(&z.realm)).collect();
    for (x, y) in WORLD.cells() {
        let zone = zone_at(x, y).unwrap_or_else(|| panic!("({x}, {y}) belongs to no zone"));
        assert_eq!(realms[zone], Realm::at(x, y), "({x}, {y})");
    }
}

#[test]
fn zones_follow_the_layout() {
    for (index, zone) in ZONES.zones.iter().enumerate() {
        assert_eq!(zone.id, index);
        let realm = realm_named(&zone.realm);
        let safe_home = zone.home.map(|home| &ZONES.zones[home]);
        match realm {
            Realm::Space => assert!(safe_home.is_none(), "{}", zone.key),
            _ => {
                let home = safe_home.unwrap();
                assert!(home.safe && realm_named(&home.realm) == realm);
            }
        }
        if zone.safe && realm != Realm::Center {
            assert_eq!(Some(rect(zone.rects[0])), realm.haven(), "{}", zone.key);
        }
        // 뒤로 갈수록 어렵다.
        let before = ZONES.zones[..index].iter().filter(|other| !other.safe);
        assert!(zone.safe || before.map(|other| other.rank).max() < Some(zone.rank));
    }
}

#[test]
fn every_open_tile_is_reached_from_town_two_tiles_wide() {
    let reached = finish::two_wide_reach(&WIDE.map, CENTER.center());
    for ((x, y), reached) in WORLD.cells().zip(reached) {
        assert_eq!(open(x, y), reached, "({x}, {y})");
    }
}

/// 문 밖에서는 이웃한 두 땅의 걸을 수 있는 칸 사이가 여덟 칸 넘게 막혀 있다.
#[test]
fn lands_are_closed_to_each_other_but_for_the_gates() {
    const TOO_NEAR: i32 = 9;
    let passages: Vec<Rect> = ROADS
        .iter()
        .flat_map(|road| [road.gate, road.lane.grown(1), road.porch.grown(1)])
        .collect();
    let stands = |x, y| open(x, y) && !passages.iter().any(|rect| rect.contains(x, y));
    let near = Rect::around(0, 0, TOO_NEAR);
    for (x, y) in WORLD.cells().filter(|&(x, y)| stands(x, y)) {
        let own = Realm::at(x, y);
        let is_other = |x, y| WORLD.contains(x, y) && Realm::at(x, y) != own;
        let ends = [-TOO_NEAR, 0, TOO_NEAR];
        let mut corners = ends.iter().flat_map(|dx| ends.map(|dy| (x + dx, y + dy)));
        if !corners.any(|(x, y)| is_other(x, y)) {
            continue;
        }
        let beyond = near.cells().map(|(dx, dy)| (x + dx, y + dy));
        let seen = beyond
            .clone()
            .find(|&(x, y)| is_other(x, y) && stands(x, y));
        assert_eq!(seen, None, "too near to ({x}, {y})");
    }
}

/// 화면은 다리가 네모나고 긴 쪽으로 건넌다고 보고 널의 방향을 고른다. 정사각형이면 위아래로 건넌다.
#[test]
fn bridges_are_longer_the_way_they_cross() {
    let is_bridge = |x, y| WORLD.contains(x, y) && WIDE.map.tile(x, y) == tile::BRIDGE;
    let is_wet = |(x, y)| tile::is_pool(WIDE.map.tile(x, y));
    let (mut down, mut over, mut wrong) = (0, 0, Vec::new());
    for (left, top) in WORLD.cells() {
        let is_corner = is_bridge(left, top) && !is_bridge(left - 1, top);
        if !is_corner || is_bridge(left, top - 1) || Realm::at(left, top) == Realm::Center {
            continue;
        }
        let right = (left..).find(|&x| !is_bridge(x, top)).unwrap() - 1;
        let bottom = (top..).find(|&y| !is_bridge(left, y)).unwrap() - 1;
        let bridge = rect([left, top, right, bottom]);
        // 굽이 다리나 풍차의 날개처럼 네모가 아닌 것은 칸마다 방향을 따로 찾는다.
        let planks = bridge.grown(1).cells().filter(|&(x, y)| is_bridge(x, y));
        if planks.count() as i32 != bridge.width() * bridge.height() {
            continue;
        }
        let sides = [left - 1, right + 1].map(|x| rect([x, top, x, bottom]));
        let ends = [top - 1, bottom + 1].map(|y| rect([left, y, right, y]));
        // 양옆이 물이고 앞뒤로 땅을 밟으면 건너는 다리다. 물로 내민 나루는 어느 쪽도 아니다.
        let crosses = |wet: [Rect; 2], dry: [Rect; 2]| {
            wet.iter().all(|line| line.cells().any(is_wet))
                && dry.iter().all(|line| line.cells().any(|(x, y)| open(x, y)))
        };
        let is_wide = bridge.width() > bridge.height();
        if crosses(sides, ends) {
            down += 1;
            wrong.extend(is_wide.then_some(bridge));
        }
        if crosses(ends, sides) {
            over += 1;
            wrong.extend((!is_wide).then_some(bridge));
        }
    }
    assert_eq!(wrong, []);
    assert!(down > 0 && over > 0);
}

/// 한 줄짜리 구멍은 둘레의 바닥에 덮여 보이지 않으면서 앞을 막는다.
#[test]
fn holes_in_the_sky_are_two_tiles_wide() {
    let is_hole = |(x, y)| WIDE.map.tile(x, y) == tile::SKY_HOLE;
    let haven = Realm::Sky.haven().unwrap();
    for (x, y) in Realm::Sky.area().cells().filter(|&cell| is_hole(cell)) {
        let mut squares = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)]
            .map(|(x, y)| rect([x, y, x + 1, y + 1]))
            .into_iter();
        let is_wide = squares.any(|square| square.cells().all(is_hole));
        let is_fixed = WIDE.rim[WIDE.map.index(x, y)] || haven.contains(x, y);
        assert!(is_wide || is_fixed, "({x}, {y})");
    }
}

/// 네 땅을 두른 허공의 끝이 한 화면 내내 곧으면 자로 그은 것 같다.
#[test]
fn the_shore_of_space_is_never_straight_for_a_screen() {
    const SCREEN: usize = 34;
    let depth = |x: i32, y: i32, (dx, dy): (i32, i32)| {
        let mut steps = 0..;
        steps.find(|step| open(x + dx * step, y + dy * step))
    };
    let along = |at: i32| {
        [
            depth(at, INNER.top - 1, (0, -1)),
            depth(at, INNER.bottom + 1, (0, 1)),
            depth(INNER.left - 1, at, (-1, 0)),
            depth(INNER.right + 1, at, (1, 0)),
        ]
    };
    let depths: Vec<_> = (INNER.left..=INNER.right).map(along).collect();
    for side in 0..4 {
        let line: Vec<_> = depths.iter().map(|depths| depths[side]).collect();
        let longest = line.chunk_by(|a, b| a == b).map(<[_]>::len).max().unwrap();
        assert!(longest < SCREEN, "side {side}: {longest} tiles");
    }
}

#[test]
fn map_edge_is_closed() {
    for (x, y) in WORLD.cells().filter(|&(x, y)| WORLD.depth(x, y) == 1) {
        assert!(!open(x, y), "({x}, {y})");
    }
}

/// 제단에 선 보스의 내려치기가 옆 땅에 선 사람에게 닿지 않는다.
#[test]
fn nobody_stands_below_the_altar() {
    let standing = ALTAR_REACH.cells().find(|&(x, y)| open(x, y));
    assert_eq!(standing, None);
}

#[test]
fn a_straight_road_leads_from_gate_to_gate() {
    for road in &ROADS {
        for part in [road.gate, road.lane, road.porch] {
            assert_eq!(closed(part), None, "{:?} {part:?}", road.realm);
            assert_eq!(part.width().min(part.height()), 6);
        }
        assert!(INNER.contains(road.lane.left, road.lane.top));
    }
}

#[test]
fn signs_stand_beside_the_roads() {
    let standing = WORLD
        .cells()
        .filter(|&(x, y)| WIDE.map.tile(x, y) == tile::SIGNPOST);
    let mut listed: Vec<_> = ZONES.signs.iter().map(|sign| (sign.y, sign.x)).collect();
    listed.sort_unstable();
    let standing: Vec<_> = standing.map(|(x, y)| (y, x)).collect();
    assert_eq!(standing, listed);
    assert_eq!(standing.len(), 16);
    for sign in &ZONES.signs {
        let near = ROADS.iter().any(|road| {
            road.lane.distance(sign.x, sign.y) == 1 || road.porch.distance(sign.x, sign.y) == 1
        });
        assert!(near, "({}, {})", sign.x, sign.y);
        assert!(open(sign.x, sign.y + 1), "({}, {})", sign.x, sign.y);
        let (dx, dy) = match sign.arrow.as_str() {
            "→" => (1, 0),
            "←" => (-1, 0),
            "↓" => (0, 1),
            "↑" => (0, -1),
            other => panic!("{other}"),
        };
        // 화살표를 따라 곧장 가면 적힌 땅이 나온다.
        let realm = |zone: usize| &ZONES.zones[zone].realm;
        let mut ahead = (1..80).filter_map(|n| zone_at(sign.x + n * dx, sign.y + n * dy));
        assert!(
            ahead.any(|zone| realm(zone) == realm(sign.zone)),
            "({}, {})",
            sign.x,
            sign.y
        );
    }
}

/// 길 둘레 열 칸, 문 둘레 열여섯 칸, 안전지대 둘레 여덟 칸에는 몬스터를 놓지 않는다.
/// 가운데 땅의 몬스터는 옛 자리 그대로여야 하므로 거기까지는 넣지 않는다.
#[test]
fn quiet_places_cover_roads_gates_and_havens() {
    let quiet: Vec<Rect> = ZONES.quiet.iter().copied().map(rect).collect();
    let mut wanted = Vec::new();
    for road in &ROADS {
        wanted.extend([road.lane.grown(10), road.porch.grown(10)]);
        // 문은 두 땅이 만나는 줄의 양쪽 한 칸이다.
        for gate in [CENTER, INNER] {
            let mouth = road
                .lane
                .cells()
                .chain(road.porch.cells())
                .filter(|&(x, y)| {
                    gate.distance(x, y) == 1 || gate == INNER && INNER.depth(x, y) == 1
                });
            let mouth: Vec<_> = mouth.collect();
            let ends = |of: fn(&(i32, i32)) -> i32| {
                let all = mouth.iter().map(of);
                (all.clone().min().unwrap(), all.max().unwrap())
            };
            let ((left, right), (top, bottom)) = (ends(|cell| cell.0), ends(|cell| cell.1));
            wanted.push(Rect::new(left, top, right, bottom).grown(16));
        }
        wanted.push(road.realm.haven().unwrap().grown(8));
    }
    for (x, y) in wanted.into_iter().flat_map(Rect::cells) {
        let covered = quiet.iter().any(|rect| rect.contains(x, y));
        assert_eq!(covered, !CENTER.contains(x, y), "({x}, {y})");
    }
}

#[test]
fn lands_share_the_world_without_gaps() {
    let area = |rect: Rect| rect.width() * rect.height();
    let lands: i32 = REALMS[..5].iter().map(|realm| area(realm.area())).sum();
    assert_eq!(lands, area(INNER));
}
