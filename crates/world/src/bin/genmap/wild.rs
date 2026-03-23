//! 마을 밖의 땅. 마을에서 멀어질수록 메말라 간다.

use crate::canvas::{Canvas, SIZE, cells, tile::*};
use crate::curve::Distance;
use crate::layout::{CENTER, distance};
use crate::noise::{chance, patches};
use crate::places::{BOSS_ALTAR, LANDMARKS};

// 무작위 값마다 다른 시드. `patches`는 다음 번호까지 쓴다.
const BORDER: u32 = 10;
const FRAY: u32 = 20;
const SOIL: u32 = 30;
const MEADOW: u32 = 40;
const BLOOM: u32 = 45;
const BANK: u32 = 50;
const WOODS: u32 = 60;
const STONES: u32 = 70;
const PLANT: u32 = 80;
const ROADSIDE: u32 = 90;
const WEAR: u32 = 93;
const EDGE: u32 = 100;
const RUINS: u32 = 110;
const RUBBLE: u32 = 115;
const CLUMP: u32 = 120;
const TRAIL: u32 = 130;

/// 마을 한가운데에서 초급과 중급 구역이 끝나는 곳까지의 거리. `zone_at`의 사각형과 같다.
const BEGINNER_END: f32 = 55.0;
const MIDDLE_END: f32 = 92.0;

#[rustfmt::skip]
const ROADS: &[&[(i32, i32)]] = &[
    // 성문에서 재에 묻힌 마을까지
    &[(127, 103), (128, 94), (121, 84), (126, 72), (137, 61), (132, 48), (120, 36), (112, 27), (103, 18)],
    &[(127, 152), (128, 161), (136, 171), (131, 184), (127, 196), (127, 208), (134, 219), (128, 231), (114, 243)],
    &[(152, 127), (161, 128), (171, 121), (184, 126), (196, 130), (210, 130), (220, 124), (233, 124), (240, 120)],
    &[(103, 127), (95, 128), (85, 136), (72, 131), (60, 121), (48, 128), (35, 134), (20, 135)],
    // 초급 구역을 한 바퀴 도는 길
    &[(123, 88), (140, 86), (156, 92), (167, 88), (171, 103), (169, 121)],
    &[(168, 122), (165, 140), (171, 154), (167, 167), (151, 164), (135, 170)],
    &[(134, 169), (118, 165), (101, 170), (87, 166), (86, 150), (86, 135)],
    &[(88, 134), (84, 118), (88, 102), (84, 88), (98, 84), (112, 90), (125, 88)],
    // 농가로 들어가는 길
    &[(162, 115), (161, 127)],
    &[(95, 148), (92, 152), (87, 153)],
    &[(149, 82), (148, 88)],
    // 북동쪽과 남서쪽 다리를 건너는 길
    &[(167, 88), (182, 82), (194, 79), (202, 78), (211, 72), (222, 56), (232, 41)],
    &[(87, 166), (79, 182), (74, 194), (74, 210), (67, 221), (56, 235)],
    // 보스 제단으로 가는 길
    &[(168, 166), (178, 178), (190, 181), (208, 181), (216, 191), (211, 206), (200, 214), (189, 224), (195, 236)],
];

/// 북쪽 호수에서 동쪽과 남쪽을 돌아 서쪽 호수로 흐른다.
#[rustfmt::skip]
const RIVER: &[(i32, i32)] = &[
    (168, 47), (180, 50), (192, 58), (199, 68), (197, 84), (204, 100), (207, 114),
    (203, 129), (206, 146), (200, 162), (201, 181), (196, 196), (182, 203), (164, 199),
    (146, 205), (127, 202), (108, 206), (90, 199), (74, 203), (58, 198), (47, 186),
];

/// 길이 강을 건너는 곳. 왼쪽, 위, 오른쪽, 아래.
pub const BRIDGES: &[(i32, i32, i32, i32)] = &[
    (194, 77, 201, 80),
    (200, 128, 206, 131),
    (198, 179, 204, 182),
    (125, 199, 128, 205),
    (72, 200, 75, 206),
];

/// 연못. 가운데와 반지름.
const PONDS: &[(i32, i32, f32)] = &[
    (165, 46, 6.0),
    (46, 183, 7.0),
    (102, 158, 5.5),
    (158, 148, 4.0),
    (141, 95, 3.5),
    (57, 62, 5.5),
];

/// 숲이 더 우거지거나(양수) 트인(음수) 곳. 가운데, 반지름, 세기.
const FORESTS: &[(i32, i32, f32, f32)] = &[
    (24, 24, 34.0, 0.35),
    (80, 156, 14.0, 0.5),
    (96, 50, 22.0, 0.4),
    (235, 70, 30.0, -0.5),
];

/// 돌밭. 가운데, 반지름, 세기.
const CRAGS: &[(i32, i32, f32, f32)] = &[
    (235, 70, 30.0, 0.5),
    (52, 86, 20.0, 0.5),
    (24, 210, 26.0, 0.5),
    (178, 96, 10.0, 0.5),
];

pub fn soil(x: i32, y: i32) -> u8 {
    let ragged = 7.0 * patches(BORDER, x, y, 20.0) + 2.0 * (chance(FRAY, x, y) - 0.5);
    let depth = distance_from_center(x, y) + corner_cut(x, y) + ragged;
    let patch = patches(SOIL, x, y, 11.0);
    if depth < BEGINNER_END {
        let blooms = patches(MEADOW, x, y, 8.0) > 0.3 && chance(BLOOM, x, y) < 0.55;
        if blooms { FLOWERS } else { GRASS }
    } else if depth < MIDDLE_END {
        // 바깥으로 갈수록 풀이 벗겨진다.
        let bare = 0.45 - 0.35 * (depth - BEGINNER_END) / (MIDDLE_END - BEGINNER_END);
        if patch > bare { DIRT } else { DRY_GRASS }
    } else if patch > 0.25 {
        CRACKED
    } else {
        ASH
    }
}

/// 겹친 원들의 세기. 원마다 가운데에서 `amount`, 가장자리에서 0이다.
pub fn swell(places: &[(i32, i32, f32, f32)], x: i32, y: i32) -> f32 {
    let add = |&(cx, cy, radius, amount): &(i32, i32, f32, f32)| {
        amount * (1.0 - distance((cx, cy), (x, y)) / radius).max(0.0)
    };
    places.iter().map(add).sum()
}

/// 마을 한가운데에서 가로·세로 중 먼 쪽의 거리.
fn distance_from_center(x: i32, y: i32) -> f32 {
    from_center(x).max(from_center(y))
}

/// 땅 색이 반듯한 사각형으로 보이지 않게 모서리에서 더하는 거리.
fn corner_cut(x: i32, y: i32) -> f32 {
    let (dx, dy) = (from_center(x), from_center(y));
    (dx.min(dy) - 0.75 * dx.max(dy)).max(0.0) * 0.3
}

fn from_center(v: i32) -> f32 {
    (2 * v - (SIZE - 1)).abs() as f32 / 2.0
}

pub struct Wild {
    road: Distance,
    river: Distance,
}

impl Wild {
    pub fn new() -> Self {
        Self {
            road: Distance::within(CENTER, ROADS),
            river: Distance::within(CENTER, &[RIVER]),
        }
    }

    pub fn flood(&self, map: &mut Canvas) {
        for (x, y) in cells() {
            let wave = patches(BANK, x, y, 7.0);
            let in_river = self.river.at(x, y) < 2.3 + 1.1 * wave;
            if in_river || PONDS.iter().any(|&pond| shore(pond, x, y) < 1.8 * wave) {
                map.lay(x, y, WATER);
            }
        }
    }

    pub fn pave(&self, map: &mut Canvas) {
        for (x, y) in cells() {
            let on_road = self.road.at(x, y) < 1.7 + 0.6 * patches(ROADSIDE, x, y, 5.0);
            // 멀리 갈수록 다니는 사람이 없어 길이 흐려진다.
            let worn = (distance_from_center(x, y) - BEGINNER_END) / 45.0
                + 0.25 * patches(WEAR, x, y, 8.0);
            if !on_road || worn > 1.2 || map.ground(x, y) == WATER {
                continue;
            }
            map.lay(x, y, if worn > 0.3 { DIRT } else { PATH });
        }
        for &(left, top, right, bottom) in BRIDGES {
            for y in top..=bottom {
                for x in left..=right {
                    map.lay(x, y, BRIDGE);
                }
            }
        }
    }

    pub fn plant(&self, map: &mut Canvas) {
        for (x, y) in cells() {
            let ground = map.ground(x, y);
            let clear = self.road.at(x, y).min(self.river.at(x, y)) < 4.5
                || PONDS.iter().any(|&pond| shore(pond, x, y) < 2.5)
                || LANDMARKS
                    .iter()
                    .chain([&BOSS_ALTAR])
                    .any(|place| place.is_near(x, y));
            if clear || matches!(ground, WATER | BRIDGE | PATH) {
                continue;
            }
            let thick = patches(WOODS, x, y, 14.0) + swell(FORESTS, x, y);
            let stony = patches(STONES, x, y, 9.0) + swell(CRAGS, x, y);
            let roll = chance(PLANT, x, y);
            let tree = tree_on(ground);
            // 숲이 되는 값, 빽빽한 덩어리가 되는 값, 그 사이에 드문드문 선 나무의 비율.
            let (forest, dense, stray) = match tree {
                TREE => (0.0, -0.05, 0.04),
                DEAD_TREE => (0.08, 0.36, 0.13),
                _ => (0.12, 0.24, 0.08),
            };
            // 노이즈가 0인 선은 끊기지 않고 이어지므로, 숲마다 지나갈 수 있는 오솔길이 된다.
            let trail = patches(TRAIL, x, y, 14.0).abs() < 0.14;
            let wooded =
                thick > forest && !trail && (roll < stray || patches(CLUMP, x, y, 6.0) > dense);
            // 마른 나무 그림에는 풀이 깔려 있어 맨흙에 세우면 네모난 자국이 보인다.
            if ground != DIRT && (wooded || roll < 0.008) {
                map.put(x, y, tree);
            } else if roll > 0.995 || (stony > 0.4 && roll > 0.8) {
                map.put(x, y, ROCK);
            }
        }
    }

    /// 중급과 고급 사이의 무너진 옛 성벽. 길이 지나는 곳에는 문기둥처럼 남아 있다.
    pub fn rampart(&self, map: &mut Canvas) {
        for (x, y) in cells() {
            let on_line =
                (MIDDLE_END - 1.0..MIDDLE_END + 1.0).contains(&distance_from_center(x, y));
            let road = self.road.at(x, y);
            if !on_line || road < 4.0 {
                continue;
            }
            if road < 8.0 || patches(RUINS, x, y, 18.0) > 0.15 {
                map.put(x, y, WALL);
            } else if chance(RUBBLE, x, y) < 0.15 {
                map.put(x, y, ROCK);
            }
        }
    }

    /// 맵 가장자리를 숲으로 막는다.
    pub fn enclose(&self, map: &mut Canvas) {
        for (x, y) in cells() {
            let inward = x.min(y).min(SIZE - 1 - x).min(SIZE - 1 - y);
            if inward == 0 || (inward as f32) < 1.9 + 3.0 * patches(EDGE, x, y, 7.0) {
                map.put(x, y, DARK_TREE);
            }
        }
    }
}

/// 연못 가장자리까지의 거리. 안쪽은 음수.
pub fn shore((cx, cy, radius): (i32, i32, f32), x: i32, y: i32) -> f32 {
    let (dx, dy) = ((x - cx) as f32, (y - cy) as f32 * 1.3);
    (dx * dx + dy * dy).sqrt() - radius
}

pub fn tree_on(ground: u8) -> u8 {
    match ground {
        DRY_GRASS | DIRT => DEAD_TREE,
        ASH | CRACKED => DARK_TREE,
        _ => TREE,
    }
}
