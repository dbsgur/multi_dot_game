//! 땅들을 한 장에 모으고, 모든 땅이 지킬 것을 마지막에 놓는다.
//! 막는 띠, 문에서 문까지의 길, 안전지대의 네모와 트임, 깨어나는 자리, 팻말.

use crate::canvas::{Canvas, tile::*};
use crate::data::{Sign, ZONES, is_walkable};
use crate::finish;
use crate::land::{Land, Plot};
use crate::layout::{
    ALTAR_REACH, CENTER, INNER, REALMS, ROADS, Realm, Rect, Road, WAKE_RADIUS, WORLD, Yard,
};
use crate::noise::patches;
use crate::{center, east, hell, sky, space, west};

const WOBBLE: u32 = 900;
const SPILL: u32 = 910;

/// 막는 띠의 너비. 옛 맵의 숲은 얇은 곳이 한 칸이라, 가운데 쪽은 바깥 땅이 나머지를 맡는다.
/// 이웃한 두 땅의 것을 더하면 어디서나 여덟 칸이 넘어, 띠 너머로는 사거리가 닿지 않는다.
const RIM_TO_CENTER: i32 = 8;
const RIM: i32 = 5;
/// 맵의 끝.
const WORLD_EDGE: i32 = 2;
/// 띠의 안쪽 끝이 들쭉날쭉한 폭.
const MAX_WOBBLE: i32 = 3;

pub struct World {
    pub map: Canvas,
    /// 막는 띠. 칸의 차례는 `map`과 같다.
    pub rim: Vec<bool>,
    /// 두 칸 폭으로 닿지 않아 메운 칸.
    pub filled: Vec<(i32, i32)>,
}

pub fn paint() -> World {
    let lands = Lands::new();
    let mut map = Canvas::new(WORLD, |x, y| match lands.get(Realm::at(x, y)) {
        Some(land) => land.soil(x, y),
        None => GRASS,
    });
    let rim: Vec<bool> = WORLD.cells().map(|(x, y)| is_rim(x, y)).collect();
    let kept = keep(&map, &rim, &lands);

    for (realm, land) in lands.iter() {
        let mut plot = Plot {
            map: &mut map,
            realm,
            kept: &kept,
            legend: land.legend(),
        };
        land.plant(&mut plot);
        for sight in land.sights() {
            plot.draw(sight);
        }
    }

    map.paste(&center::paint());
    for ((x, y), _) in WORLD.cells().zip(&rim).filter(|(_, rim)| **rim) {
        map.set(x, y, lands.rim(x, y));
    }
    for road in &ROADS {
        open_gate(&mut map, road.gate);
        let land = lands.of(road.realm);
        for (x, y) in road.lane.cells() {
            map.set(x, y, land.road(x, y));
        }
        for (x, y) in road.porch.cells() {
            map.set(x, y, lands.of(Realm::Space).road(x, y));
        }
        build_haven(&mut map, &kept, road, land);
    }
    for &Sign { x, y, .. } in &ZONES.signs {
        // 나무에 가려지지 않게 아래 두 칸을 비운다.
        for y in y + 1..=y + 2 {
            if !is_walkable(map.tile(x, y)) {
                map.set(x, y, lands.of(Realm::at(x, y)).road(x, y));
            }
        }
        map.put(x, y, SIGNPOST);
    }

    let blocker = |x: i32, y: i32, ground: u8| match lands.get(Realm::at(x, y)) {
        Some(land) => land.blocker(x, y, ground),
        None => finish::old_blocker(x, y, ground),
    };
    let filled = finish::fill_narrow_gaps(&mut map, CENTER.center(), blocker);
    finish::settle_outer_rocks(&mut map, blocker);
    World { map, rim, filled }
}

pub struct Lands([(Realm, Box<dyn Land>); 5]);

impl Lands {
    pub fn new() -> Self {
        Self([
            (Realm::East, Box::new(east::East::new())),
            (Realm::West, Box::new(west::West::new())),
            (Realm::Sky, Box::new(sky::Sky::new())),
            (Realm::Hell, Box::new(hell::Hell::new())),
            (Realm::Space, Box::new(space::Space::new())),
        ])
    }

    fn iter(&self) -> impl Iterator<Item = (Realm, &dyn Land)> {
        self.0.iter().map(|(realm, land)| (*realm, land.as_ref()))
    }

    /// 가운데면 `None`.
    fn get(&self, realm: Realm) -> Option<&dyn Land> {
        self.iter()
            .find(|(own, _)| *own == realm)
            .map(|(_, land)| land)
    }

    pub fn of(&self, realm: Realm) -> &dyn Land {
        self.get(realm).expect("an outer land")
    }

    /// 띠의 한 칸에 놓을 것. 바깥 땅의 앞쪽 두어 칸에는 안쪽 땅의 것이 번져 나온다.
    fn rim(&self, x: i32, y: i32) -> u8 {
        let own = Realm::at(x, y);
        let spill = ((patches(SPILL, x, y, 9.0) + 1.0) * 1.8) as i32;
        let inner = REALMS.iter().take_while(|realm| **realm != own);
        let nearest = inner
            .map(|&realm| (realm.area().distance(x, y), realm))
            .min_by_key(|(distance, _)| *distance);
        let tile = match nearest {
            Some((distance, realm)) if distance <= spill => match self.get(realm) {
                Some(land) => land.rim(x, y, 1 - distance),
                None => DARK_TREE,
            },
            _ => self.of(own).rim(x, y, depth(own, x, y)),
        };
        assert!(!is_walkable(tile), "{own:?}: rim is open at ({x}, {y})");
        tile
    }
}

/// 제 땅 끝에서 몇 칸째인지. 끝 칸이 1이다.
fn depth(realm: Realm, x: i32, y: i32) -> i32 {
    match realm {
        Realm::Space => INNER.distance(x, y).min(WORLD.depth(x, y)),
        _ => realm.area().depth(x, y),
    }
}

fn is_rim(x: i32, y: i32) -> bool {
    let realm = Realm::at(x, y);
    let wobble = || ((patches(WOBBLE, x, y, 7.0) + 1.0) * 1.9) as i32;
    let within = |away: i32, width: i32| {
        away <= width || (away <= width + MAX_WOBBLE && away <= width + wobble())
    };
    match realm {
        Realm::Center => false,
        Realm::Space => within(INNER.distance(x, y), RIM) || within(WORLD.depth(x, y), WORLD_EDGE),
        _ => {
            let beside = [Realm::Sky, Realm::Hell, Realm::East, Realm::West];
            within(CENTER.distance(x, y), RIM_TO_CENTER)
                || within(INNER.depth(x, y), RIM)
                || beside
                    .iter()
                    .any(|&other| other != realm && within(other.area().distance(x, y), RIM))
                || ALTAR_REACH.contains(x, y)
        }
    }
}

/// 땅마다 나무를 심지 않을 칸.
fn keep(map: &Canvas, rim: &[bool], lands: &Lands) -> Vec<bool> {
    let mut kept = rim.to_vec();
    let mut mark = |rect: Rect| {
        for (x, y) in rect.cells().filter(|&(x, y)| WORLD.contains(x, y)) {
            kept[map.index(x, y)] = true;
        }
    };
    for rect in fixed_places() {
        mark(rect.grown(2));
    }
    for (_, land) in lands.iter() {
        for sight in land.sights() {
            mark(sight.rect.grown(2));
        }
    }
    kept
}

/// 틀이 놓는 네모들. 볼거리가 여기 걸리면 잘린다.
pub fn fixed_places() -> Vec<Rect> {
    let mut places = Vec::new();
    for road in &ROADS {
        places.extend([road.lane, road.porch]);
        let yard = Yard::of(road.realm).expect("every road passes a haven");
        places.push(yard.rect);
        places.extend(yard.aprons());
    }
    let signs = ZONES.signs.iter();
    places.extend(signs.map(|&Sign { x, y, .. }| Rect::new(x, y, x, y)));
    places
}

/// 옛 맵의 테두리를 튼다. 이미 걸을 수 있는 칸은 그대로 둔다.
fn open_gate(map: &mut Canvas, gate: Rect) {
    for (x, y) in gate.cells() {
        if !is_walkable(map.tile(x, y)) {
            map.lay(x, y, DIRT);
        }
    }
}

fn build_haven(map: &mut Canvas, kept: &[bool], road: &Road, land: &dyn Land) {
    let yard = Yard::of(road.realm).expect("every road passes a haven");
    let is_gate = |x, y| yard.gates.iter().any(|gate| gate.contains(x, y));
    for (x, y) in yard.aprons().into_iter().flat_map(Rect::cells) {
        map.set(x, y, land.road(x, y));
    }
    for (x, y) in yard.rect.cells() {
        map.set(x, y, land.road(x, y));
        if yard.rect.depth(x, y) <= Yard::WALL && !is_gate(x, y) {
            map.set(x, y, land.wall(x, y));
        }
    }
    land.haven(
        &mut Plot {
            map,
            realm: road.realm,
            kept,
            legend: land.legend(),
        },
        &yard,
    );

    // 그림이 무엇을 놓았든 담은 이어지고, 길과 깨어나는 자리는 트여 있다.
    let (cx, cy) = yard.rect.center();
    let wake = Rect::around(cx, cy, WAKE_RADIUS);
    for (x, y) in yard.rect.cells() {
        let open = is_gate(x, y) || road.lane.contains(x, y) || wake.contains(x, y);
        let walkable = is_walkable(map.tile(x, y));
        if open && !walkable {
            map.set(x, y, land.road(x, y));
        } else if !open && walkable && yard.rect.depth(x, y) == 1 {
            map.set(x, y, land.wall(x, y));
        }
    }
}
