use std::collections::HashMap;

use rand::SeedableRng;

use super::*;
use crate::map::around;
use crate::map::tests::split_map;
use crate::rules::tests::RULES;
use crate::rules::{is_quiet, zones};

/// 벽에 부딪히지 않고 `path`를 끝까지 걸은 자리들. 첫 칸은 `from`이다.
fn walked(map: &Map, from: Pos, mut path: Vec<u8>) -> Vec<Pos> {
    let mut trail = vec![from];
    while let Some(d) = path.pop() {
        let at = step(trail[trail.len() - 1], d).unwrap();
        assert!(map.is_walkable(at), "{at:?}");
        trail.push(at);
    }
    trail
}

/// 걸을 수 있는 칸 `count`개.
fn somewhere(map: &Map, count: usize, rng: &mut SmallRng) -> Vec<Pos> {
    tiles().filter(|&at| map.is_walkable(at)).sample(rng, count)
}

#[test]
fn path_goes_through_the_gap_without_touching_walls() {
    let map = split_map();
    let mut rng = SmallRng::seed_from_u64(1);
    let (from, to) = ((90, 170), (110, 170));
    let path = map.path(from, to, &mut rng).unwrap();
    assert_eq!(path.len(), 20 + 30 * 2);
    assert_eq!(walked(&map, from, path).last(), Some(&to));
}

#[test]
fn unreachable_target_has_no_path() {
    let map = split_map();
    let mut rng = SmallRng::seed_from_u64(1);
    assert_eq!(map.path((0, 0), (100, 0), &mut rng), None, "벽");
    assert_eq!(map.path((90, 10), (110, 10), &mut rng), None, "틈이 멀다");
    assert_eq!(map.path((0, 0), (65, 0), &mut rng), None);
    assert_eq!(map.path((0, 0), (64, 0), &mut rng), Some(vec![3; 64]));
}

#[test]
fn the_tile_one_stands_on_is_not_a_place_to_go() {
    let mut rng = SmallRng::seed_from_u64(1);
    let from = (128, 128);
    let spread = Spread::new(&split_map(), from, None, &mut rng);
    assert_eq!(spread.found().count(), spread.reached.len() - 1);
    assert!(spread.found().all(|at| at != from));
}

#[test]
fn a_path_is_as_short_as_the_whole_map_allows() {
    let map = Map::load().unwrap();
    let mut rng = SmallRng::seed_from_u64(2);
    for to in somewhere(&map, 5, &mut rng) {
        let table = map.table(Place::Around(to, 0));
        for from in somewhere(&map, 100, &mut rng) {
            let path = map.path(from, to, &mut rng);
            let steps = usize::from(table.steps(from));
            if let Some(path) = &path {
                assert_eq!(path.len(), steps, "{from:?}, {to:?}");
            }
            assert!(path.is_some() || steps > REACH.into(), "{from:?}, {to:?}");
        }
    }
}

#[test]
fn every_place_is_reached_from_anywhere_without_touching_walls() {
    let map = Map::load().unwrap();
    let mut rng = SmallRng::seed_from_u64(3);
    let altar = Place::Around(RULES.boss.altar(), 8);
    let mut places = vec![Place::Anywhere, Place::Town, altar];
    places.extend(zones().iter().map(|zone| Place::Zone(zone.id)));
    for place in places {
        let table = map.table(place);
        for from in somewhere(&map, 50, &mut rng) {
            let (goal, path) = map.route(from, place, &mut rng).unwrap();
            let trail = walked(&map, from, path);
            assert_eq!(trail.last(), Some(&goal));
            assert!(place.holds(goal) && goal != from, "{place:?}, {from:?}");
            // 멀리 있는 동안은 한 걸음도 돌아가지 않는다.
            let far = trail.iter().map(|&at| table.steps(at));
            let far: Vec<_> = far.take_while(|&steps| steps > REACH.into()).collect();
            assert!(far.is_sorted_by(|before, after| before - 1 == *after));
        }
    }
}

#[test]
fn bots_leaving_the_same_spot_do_not_walk_in_a_line() {
    // 비스듬히 가는 트인 땅과, 장애물이 있는 진짜 맵.
    let place = Place::Around((128, 128), 8);
    for (map, from) in [(split_map(), (250, 250)), (Map::load().unwrap(), (20, 20))] {
        let mut rng = SmallRng::seed_from_u64(4);
        let mut trail = || {
            let (_, path) = map.route(from, place, &mut rng).unwrap();
            walked(&map, from, path)
        };
        let trails: Vec<_> = (0..200).map(|_| trail()).collect();
        for steps in [20, 40, 80, 120] {
            let mut crowds = HashMap::new();
            for trail in &trails {
                *crowds.entry(trail[steps]).or_insert(0) += 1;
            }
            let most = *crowds.values().max().unwrap();
            assert!(crowds.len() >= 5, "{steps}걸음, {}칸", crowds.len());
            assert!(most <= 130, "{steps}걸음, 한 칸에 {most}");
        }
    }
}

#[test]
fn bots_share_one_table() {
    let map = split_map();
    let table = map.table(Place::Town);
    assert!(Arc::ptr_eq(&table, &map.table(Place::Town)));
    assert_eq!(
        [(128, 128), (90, 200)].map(|at| table.steps(at)),
        [0, 14 + 49]
    );
    assert_eq!(table.steps((100, 0)), UNREACHABLE);
}

#[test]
fn a_gathering_spot_lies_whole_inside_its_zone_and_off_the_roads() {
    let map = Map::load().unwrap();
    for zone in zones() {
        let spot = map.clearing(zone.id, 8).unwrap();
        assert!(map.is_walkable(spot));
        assert!(around(&map, spot, 8).all(|at| Place::Zone(zone.id).holds(at)));
        assert!(zone.safe || around(&map, spot, 8).all(|at| !is_quiet(at)));
    }
    assert_eq!(map.clearing(0, 24), None, "마을은 48칸이다");
}
