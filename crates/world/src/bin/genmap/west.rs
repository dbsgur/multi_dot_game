//! 서양. 황금 들판에서 무너진 성터를 지나 용의 바위산으로 이어진다.
//! 들판은 산울타리로 나뉜 밭, 성터는 왕의 길을 따라 늘어선 성, 바위산은 산줄기와 골짜기로 이루어진다.

use crate::canvas::tile::*;
use crate::curve::Distance;
use crate::land::{Land, Plot, blocker_on};
use crate::layout::{Realm, Rect, Yard, distance};
use crate::noise::{chance, patches};
use crate::picture::Picture;

// 무작위 값마다 다른 시드. `patches`는 다음 번호까지 쓴다.
const BORDER: u32 = 2000;
const SOIL: u32 = 2010;
const SCORCH: u32 = 2015;
const BEND: u32 = 2020;
const CROP: u32 = 2030;
const HEDGE: u32 = 2040;
const HEDGE_ROLL: u32 = 2045;
const COPSE: u32 = 2050;
const COPSE_CLUMP: u32 = 2055;
const BANK: u32 = 2060;
const ROADSIDE: u32 = 2065;
const PAVING: u32 = 2067;
const COLUMN: u32 = 2069;
const CURTAIN: u32 = 2070;
const RUBBLE: u32 = 2075;
const RANGE: u32 = 2080;
const SCREE: u32 = 2085;
const GORGE_WALL: u32 = 2090;
const STONES: u32 = 2095;
const MARGIN: u32 = 2100;

/// 첫 번째와 두 번째 띠가 끝나는 곳. `zones.json`과 같다.
const FIELDS: i32 = -48;
const RUINS: i32 = -96;

/// 마을과 볼거리를 잇는 길.
#[rustfmt::skip]
const ROADS: &[&[(i32, i32)]] = &[
    // 들판의 시골길
    &[(-30, 134), (-30, 120), (-22, 106), (-29, 90), (-22, 74), (-15, 62), (-15, 44), (-24, 32), (-38, 24), (-42, 12), (-38, 10)],
    &[(-22, 10), (-16, 4), (-15, -8), (-22, -20), (-30, -28), (-30, -34)],
    &[(-30, -48), (-18, -48), (-14, -58), (-20, -68), (-14, -80), (-14, -98), (-24, -108), (-36, -116), (-36, -121)],
    &[(-20, -68), (-32, -72), (-39, -78)],
    &[(-15, 47), (-22, 47)],
    &[(-28, 134), (-24, 150), (-32, 166), (-20, 176), (-17, 196), (-26, 206), (-30, 214)],
    &[(-30, 236), (-30, 250), (-28, 262), (-18, 270), (-15, 288), (-24, 300), (-37, 308), (-38, 326), (-30, 336), (-31, 350), (-31, 372), (-31, 386)],
    // 바위산의 고갯길
    &[(-126, 134), (-128, 118), (-120, 102), (-127, 86), (-130, 66), (-128, 46), (-116, 32), (-108, 18), (-110, 2), (-120, -10), (-122, -28), (-114, -40), (-114, -54), (-122, -66), (-130, -78), (-122, -92), (-114, -102), (-121, -111)],
    &[(-128, 134), (-120, 150), (-114, 164), (-112, 178), (-104, 192), (-116, 210), (-116, 224), (-106, 230), (-101, 240), (-101, 256), (-110, 266), (-122, 278), (-114, 294), (-124, 310), (-120, 326)],
    &[(-120, 338), (-116, 348), (-108, 358), (-118, 366)],
    // 띠와 띠를 잇는 샛길
    &[(-114, -50), (-98, -54), (-81, -52), (-64, -54), (-46, -48), (-38, -48)],
    &[(-108, 18), (-96, 34), (-81, 38), (-62, 40), (-46, 34), (-36, 26)],
    &[(-104, 192), (-94, 186), (-81, 184), (-64, 186), (-46, 198), (-26, 206)],
    &[(-122, 310), (-104, 314), (-81, 316), (-62, 318), (-44, 304), (-28, 303)],
];

/// 성채의 두 문에서 성터의 양 끝까지 곧게 뻗은 왕의 길.
const AVENUE: [Rect; 2] = [Rect::new(-83, -128, -78, 73), Rect::new(-83, 164, -78, 386)];

/// 바위산에서 솟아 들판으로 흐르는 두 시내. 하나는 큰 성의 해자를 채운다.
#[rustfmt::skip]
const STREAMS: &[&[(i32, i32)]] = &[
    &[(-134, -40), (-124, -44), (-114, -40), (-104, -36), (-93, -34)],
    &[(-55, -20), (-48, -12), (-38, -10), (-29, -6), (-28, 1)],
    &[(-25, 12), (-24, 20), (-16, 25), (-6, 24)],
    &[(-108, 246), (-98, 246), (-88, 243), (-76, 245), (-64, 241), (-54, 246), (-44, 254), (-32, 255), (-22, 259), (-6, 256)],
];

/// 물 건너에서 맞기만 하지 않게 스무 칸 남짓마다 놓는다.
#[rustfmt::skip]
const BRIDGES: &[Rect] = &[
    Rect::new(-116, -42, -112, -38),
    Rect::new(-46, -13, -43, -9),
    Rect::new(-35, -10, -33, -7),
    Rect::new(-26, 17, -23, 19),
    Rect::new(-15, 24, -13, 27),
    Rect::new(-83, 241, -78, 247),
    Rect::new(-103, 244, -99, 249),
    Rect::new(-61, 240, -58, 245),
    Rect::new(-46, 252, -43, 256),
    Rect::new(-31, 254, -28, 258),
    Rect::new(-17, 257, -15, 260),
];

/// 바위나 무너진 돌이 시내를 메워 걸어서 건너는 곳.
#[rustfmt::skip]
const FORDS: &[Rect] = &[
    Rect::new(-129, -46, -126, -39),
    Rect::new(-104, -40, -101, -32),
    Rect::new(-93, 240, -91, 248),
    Rect::new(-71, 238, -69, 248),
];

/// 숲 조각. 가운데와 반지름.
#[rustfmt::skip]
const COPSES: &[(i32, i32, f32)] = &[
    (-15, -126, 6.0), (-40, -106, 6.5), (-43, -64, 6.0), (-15, -36, 4.5), (-43, -23, 6.0), (-13, 14, 3.0),
    (-43, 67, 7.0), (-16, 82, 6.0), (-40, 104, 6.0), (-14, 114, 5.0),
    (-42, 160, 6.0), (-14, 158, 5.0), (-44, 204, 5.0), (-14, 246, 5.0), (-44, 266, 6.0), (-43, 298, 6.0), (-13, 300, 4.0), (-14, 366, 6.0),
    // 성터를 뒤덮은 숲
    (-57, -78, 6.5), (-60, -66, 5.0), (-92, 10, 5.0), (-91, 62, 6.0), (-60, 68, 6.0),
    (-91, 176, 6.0), (-57, 206, 6.5), (-91, 266, 5.0), (-91, 300, 6.0), (-54, 332, 5.0), (-90, 236, 4.0),
];

/// 용이 내려앉아 그을린 자리.
const SCORCHED: &[(i32, i32, f32)] = &[
    (-104, -98, 7.0),
    (-120, -4, 9.0),
    (-108, 64, 7.0),
    (-124, 194, 9.0),
    (-106, 300, 8.0),
    (-130, 352, 8.0),
];

/// 고갯길이 지나는 골짜기.
#[rustfmt::skip]
const GORGE: &[(i32, i32)] = &[(-114, -54), (-122, -66), (-130, -78), (-122, -92), (-114, -102), (-120, -112)];

/// 산줄기 대신 선 바위가 작은 무리로 흩어진 들. 위와 아래.
const STONE_FOREST: (i32, i32) = (264, 322);

/// 성벽의 줄. 들판과 바위산 쪽으로 하나씩 섰고 곳곳이 무너졌다.
const CURTAINS: [i32; 2] = [-98, -51];

pub struct West {
    road: Distance,
    stream: Distance,
    gorge: Distance,
}

impl West {
    pub fn new() -> Self {
        let within = |curves| Distance::within(Realm::West.area(), curves);
        Self {
            road: within(ROADS),
            stream: within(STREAMS),
            gorge: within(&[GORGE]),
        }
    }

    /// 물, 다리, 길.
    fn lay_out(&self, plot: &mut Plot) {
        for (x, y) in AVENUE.into_iter().flat_map(Rect::cells) {
            // 가장자리부터 돌이 빠졌다.
            let edge = if (-82..=-79).contains(&x) { 0.0 } else { 0.7 };
            if patches(PAVING, x, y, 7.0) < 0.5 - edge {
                plot.set(x, y, PLAZA);
            }
        }
        for (x, y) in plot.cells() {
            let stream = self.stream.at(x, y) + 0.5 * patches(BANK, x, y, 6.0);
            let road = self.road.at(x, y) + 0.4 * patches(ROADSIDE, x, y, 5.0);
            if stream < 1.7 {
                plot.set(x, y, WATER);
            } else if road < 1.6 {
                plot.set(x, y, PATH);
            } else if stream < 3.2 && x >= RUINS {
                plot.set(x, y, GRASS);
            }
        }
        for &bridge in BRIDGES {
            plot.fill(bridge, BRIDGE);
        }
        for (x, y) in FORDS.iter().copied().flat_map(Rect::cells) {
            if plot.tile(x, y) == WATER {
                plot.set(x, y, if x < RUINS { CRAG } else { CASTLE_FLOOR });
            }
        }
    }

    /// 심을 수 있고 길과 물에서 `away`칸 넘게 떨어진 칸인지.
    fn is_clear(&self, plot: &Plot, x: i32, y: i32, away: f32) -> bool {
        let avenue = AVENUE.iter().map(|road| road.distance(x, y)).min();
        // 볼거리의 네모난 자리를 따라 숲이나 산이 반듯하게 잘리지 않게 한다.
        let margin = 3 + (2.0 * patches(MARGIN, x, y, 6.0)) as i32;
        plot.free(x, y)
            && self.road.at(x, y).min(self.stream.at(x, y)) > away
            && avenue > Some(away as i32)
            && SIGHTS
                .iter()
                .all(|sight| sight.rect.distance(x, y) > margin)
    }

    /// 밭의 가장자리를 따라 늘어선 나무와 울타리.
    fn hedge(&self, plot: &mut Plot) {
        for (x, y) in plot.cells() {
            if !matches!(plot.tile(x, y), GRASS | WHEAT)
                || x + swell(x, y) < FIELDS + 2
                || !self.is_clear(plot, x, y, 3.0)
            {
                continue;
            }
            let field = Field::at(x, y);
            if field.edge < 1.0 && patches(HEDGE, x, y, 13.0) > 0.12 {
                let roll = chance(HEDGE_ROLL, x, y);
                if field.across && field.crop == GRASS {
                    plot.set(x, y, FENCE);
                } else if roll < 0.62 {
                    plot.set(x, y, TREE);
                }
            }
        }
    }

    fn copses(&self, plot: &mut Plot) {
        for (x, y) in plot.cells() {
            let depth = in_copse(x, y);
            if depth > 0.0 && self.is_clear(plot, x, y, 2.6) {
                let clump = patches(COPSE_CLUMP, x, y, 6.0);
                if clump > -0.05 {
                    plot.set(x, y, TREE);
                }
            }
        }
    }

    /// 왕의 길 양옆에 늘어선 돌기둥.
    fn colonnade(&self, plot: &mut Plot) {
        for (x, y) in plot.cells() {
            let beside = matches!(x, -86 | -75) && y.rem_euclid(7) == 0;
            let crossing = self.road.at(x, y).min(self.stream.at(x, y)) < 3.0;
            if !beside || crossing || !plot.free(x, y) {
                continue;
            }
            match chance(COLUMN, x, y) {
                0.0..0.5 => plot.set(x, y, PILLAR),
                0.5..0.8 => plot.set(x, y, BROKEN_PILLAR),
                0.8..0.9 => plot.set(x, y, BANNER),
                _ => {}
            }
        }
    }

    /// 띠의 두 끝을 따라 선 성벽과 망루.
    fn curtains(&self, plot: &mut Plot) {
        for x in CURTAINS {
            for y in rows() {
                let standing = patches(CURTAIN, x, y, 24.0) > -0.1;
                if !self.is_clear(plot, x, y, 4.0) {
                    continue;
                }
                if standing {
                    plot.set(x, y, CASTLE_WALL);
                } else if chance(RUBBLE, x, y) < 0.18 {
                    plot.set(x + (y % 3) - 1, y, BROKEN_PILLAR);
                }
            }
            for top in rows().step_by(34) {
                let tower = Rect::new(x - 2, top, x + 2, top + 4);
                if tower.cells().all(|(x, y)| self.is_clear(plot, x, y, 4.0)) {
                    plot.fill(tower, CASTLE_WALL);
                    plot.fill(Rect::new(x - 1, top + 1, x + 1, top + 3), TREE);
                }
            }
        }
    }

    /// 산줄기와 골짜기, 선 바위 숲.
    fn mountains(&self, plot: &mut Plot) {
        for (x, y) in plot.cells() {
            if x + swell(x, y) >= RUINS - 1 || !self.is_clear(plot, x, y, 3.4) {
                continue;
            }
            let gorge = self.gorge.at(x, y);
            // 골짜기의 벽은 스무 칸쯤마다 끊겨 옆으로 빠져나갈 수 있다.
            let wall = (4.6..7.6).contains(&gorge)
                && patches(GORGE_WALL, x, y, 13.0) > -0.3
                && y.rem_euclid(21) > 4;
            let ragged = y + (8.0 * patches(STONES + 2, x, y, 12.0)) as i32;
            let forest = (STONE_FOREST.0..=STONE_FOREST.1).contains(&ragged);
            // 산줄기는 북동에서 남서로 눕는다.
            let ridge = patches(RANGE, x + y / 2, y - x / 2, 15.0);
            let rock = wall
                || if forest {
                    patches(STONES, x, y, 8.0) > 0.37
                } else {
                    gorge > 9.0 && ridge > 0.36
                };
            if rock {
                plot.set(x, y, CRAG_SPIRE);
            } else if !forest && ridge > 0.2 && gorge > 4.6 && chance(SCREE, x, y) < 0.12 {
                plot.set(x, y, ROCK);
            }
        }
    }
}

/// 밭 한 뙈기에서의 자리.
struct Field {
    /// 가장 가까운 밭둑까지의 거리.
    edge: f32,
    /// 가장 가까운 밭둑이 가로로 뻗는지.
    across: bool,
    crop: u8,
    /// 고랑의 자리.
    row: i32,
}

impl Field {
    const WIDTH: f32 = 19.0;
    const HEIGHT: f32 = 16.0;

    fn at(x: i32, y: i32) -> Self {
        let u = x as f32 + 5.0 * patches(BEND, x, y, 26.0) + 0.12 * y as f32;
        let v = y as f32 + 4.0 * patches(BEND + 2, x, y, 26.0) - 0.1 * x as f32;
        let down = (v / Self::HEIGHT).floor();
        let u = u + Self::WIDTH * chance(CROP, 0, down as i32);
        let right = (u / Self::WIDTH).floor();
        let border = |at: f32, size: f32| at.min(size - at);
        let beside = border(u - right * Self::WIDTH, Self::WIDTH);
        let above = border(v - down * Self::HEIGHT, Self::HEIGHT);
        let roll = chance(CROP + 1, right as i32, down as i32);
        Self {
            edge: beside.min(above),
            across: above < beside,
            crop: match roll {
                0.0..0.6 => WHEAT,
                0.6..0.75 => DRY_GRASS,
                0.75..0.87 => DIRT,
                _ => GRASS,
            },
            row: v.floor() as i32,
        }
    }

    fn soil(&self) -> u8 {
        match self.crop {
            _ if self.edge < 1.0 => GRASS,
            // 갈아엎은 밭의 이랑
            DIRT if self.row % 3 == 0 => DRY_GRASS,
            crop => crop,
        }
    }
}

/// 안쪽 띠의 바닥이 바깥쪽으로 번지는 폭.
fn swell(x: i32, y: i32) -> i32 {
    ((patches(BORDER, x, y, 20.0) + 1.0) * 4.0) as i32
}

/// 숲 조각의 가장자리에서 안으로 몇 칸인지. 밖이면 음수.
fn in_copse(x: i32, y: i32) -> f32 {
    let wave = 5.0 * patches(COPSE, x, y, 8.0);
    deepest(COPSES, x, y) + wave
}

fn deepest(circles: &[(i32, i32, f32)], x: i32, y: i32) -> f32 {
    let depth = |&(cx, cy, radius): &(i32, i32, f32)| radius - distance((cx, cy), (x, y));
    circles.iter().map(depth).fold(f32::NEG_INFINITY, f32::max)
}

/// 이 땅의 모든 줄.
fn rows() -> std::ops::RangeInclusive<i32> {
    let area = Realm::West.area();
    area.top..=area.bottom
}

/// 붉은 지붕을 얹은 망루에서 이 칸에 놓을 것.
fn turret(tower: Rect, x: i32, y: i32) -> u8 {
    let side = x == tower.left || x == tower.right;
    if side || y == tower.top {
        CASTLE_WALL
    } else {
        GABLE_HOUSE
    }
}

impl Land for West {
    fn soil(&self, x: i32, y: i32) -> u8 {
        let inward = x + swell(x, y);
        let patch = patches(SOIL, x, y, 11.0);
        if inward >= RUINS && in_copse(x, y) > -1.5 {
            GRASS
        } else if inward >= FIELDS {
            Field::at(x, y).soil()
        } else if inward >= RUINS {
            match patch {
                0.16.. => GRASS,
                ..-0.5 => DRY_GRASS,
                _ => CASTLE_FLOOR,
            }
        } else {
            let burnt = deepest(SCORCHED, x, y) + 4.0 * patches(SCORCH, x, y, 7.0);
            match burnt {
                4.0.. => CRACKED,
                0.0.. => ASH,
                _ if patch > 0.45 => DRY_GRASS,
                _ => CRAG,
            }
        }
    }

    fn plant(&self, plot: &mut Plot) {
        self.lay_out(plot);
        self.hedge(plot);
        self.copses(plot);
        self.colonnade(plot);
        self.curtains(plot);
        self.mountains(plot);
    }

    fn sights(&self) -> &[Picture] {
        SIGHTS
    }

    fn haven(&self, plot: &mut Plot, yard: &Yard) {
        let Rect { left, top, .. } = yard.rect;
        plot.draw(&Picture::new(left, top, CITADEL));
    }

    /// 위아래 담은 두 칸 높이로, 양옆은 한 칸 두께로 선다.
    fn wall(&self, x: i32, y: i32) -> u8 {
        let yard = const { Realm::West.haven().unwrap() };
        let inside = x > yard.left && x < yard.right;
        if inside && yard.depth(x, y) == 2 && y > yard.top + 1 && y < yard.bottom - 1 {
            GRASS
        } else {
            CASTLE_WALL
        }
    }

    /// 들판 쪽은 숲을 등진 긴 성벽, 성터의 위아래는 해자를 낀 성벽, 바위산은 산이다.
    fn rim(&self, x: i32, y: i32, depth: i32) -> u8 {
        for towers in [GATE_TOWERS, WALL_TOWERS] {
            if let Some(tower) = towers.iter().find(|tower| tower.contains(x, y)) {
                return turret(*tower, x, y);
            }
            // 나무와 바위는 키가 커서 바로 아래에 서면 망루의 앞면을 가린다.
            if towers.iter().any(|tower| tower.contains(x, y - 1)) {
                return CASTLE_WALL;
            }
        }
        if x >= FIELDS {
            if -x == depth && matches!(depth, 4 | 5) {
                CASTLE_WALL
            } else {
                TREE
            }
        } else if x >= RUINS {
            match depth {
                ..=3 => WATER,
                4 | 5 => CASTLE_WALL,
                _ => TREE,
            }
        } else {
            CRAG_SPIRE
        }
    }

    fn road(&self, _x: i32, _y: i32) -> u8 {
        PATH
    }

    /// 밭 사이의 좁은 틈은 돌밭이 아니라 숲이 된다.
    fn blocker(&self, x: i32, _y: i32, ground: u8) -> u8 {
        match ground {
            ASH | CRACKED => DARK_TREE,
            DRY_GRASS if x < RUINS => CRAG_SPIRE,
            WHEAT | DRY_GRASS | DIRT => TREE,
            _ => blocker_on(ground),
        }
    }

    fn legend(&self) -> &'static [(char, u8)] {
        &[
            ('.', WHEAT),
            (',', GRASS),
            ('o', CASTLE_FLOOR),
            (':', CRAG),
            ('I', PILLAR),
            ('i', BROKEN_PILLAR),
            ('N', BANNER),
            ('^', CRAG_SPIRE),
            ('W', CASTLE_WALL),
            ('S', WALL),
            ('H', GABLE_HOUSE),
            ('G', GOLD_BRICK),
            ('M', MARBLE),
            ('Z', WHITE_PILLAR),
        ]
    }
}

/// 두 문의 길 양옆.
const GATE_TOWERS: &[Rect] = &[
    Rect::new(-7, 126, -3, 131),
    Rect::new(-7, 138, -3, 143),
    Rect::new(-143, 126, -139, 131),
    Rect::new(-143, 138, -139, 143),
];

/// 들판 쪽 긴 성벽의 망루.
#[rustfmt::skip]
const WALL_TOWERS: &[Rect] = &[
    Rect::new(-6, -104, -3, -100), Rect::new(-6, -60, -3, -56), Rect::new(-6, -20, -3, -16),
    Rect::new(-7, 44, -3, 48), Rect::new(-7, 88, -3, 92), Rect::new(-7, 180, -3, 184),
    Rect::new(-7, 226, -3, 230), Rect::new(-6, 284, -3, 288), Rect::new(-6, 330, -3, 334), Rect::new(-6, 372, -3, 376),
];

#[rustfmt::skip]
const SIGHTS: &[Picture] = &[
    // 황금 들판
    Picture::new(-45, -133, WINDMILL),
    Picture::new(-45, -94, FARMSTEAD),
    Picture::new(-44, -54, VINEYARD),
    Picture::new(-40, 0, WATERMILL),
    Picture::new(-45, 38, ORCHARD),
    Picture::new(-44, 178, WINDMILL),
    Picture::new(-45, 212, HAMLET),
    Picture::new(-40, 276, STONE_CIRCLE),
    Picture::new(-44, 310, FARMSTEAD),
    Picture::new(-44, 340, ORCHARD),
    Picture::new(-41, 374, CHURCH),
    // 무너진 성터
    Picture::new(-95, -136, GATEHOUSE),
    Picture::new(-94, -117, QUARTER),
    Picture::new(-96, -83, GARDEN),
    Picture::new(-96, -46, KEEP),
    Picture::new(-66, -4, FOUNDATION),
    Picture::new(-77, 12, CLOISTER),
    Picture::new(-71, 46, CHAPEL),
    Picture::new(-74, 169, BARRACKS),
    Picture::new(-98, 194, ARENA),
    Picture::new(-68, 227, FOUNDATION),
    Picture::new(-77, 258, CATHEDRAL),
    Picture::new(-74, 300, GRAVEYARD),
    Picture::new(-95, 321, FALLEN_TOWER),
    Picture::new(-93, 350, TOURNEY),
    Picture::new(-95, 384, SOUTH_GATE),
    // 용의 바위산
    Picture::new(-135, -132, HOARD),
    Picture::new(-134, -24, ROOST),
    Picture::new(-112, -16, ROOST),
    Picture::new(-131, 8, ROOST),
    Picture::new(-122, 42, WATCHTOWER),
    Picture::new(-135, 168, MINE),
    Picture::new(-112, 206, ROOST),
    Picture::new(-134, 206, ROOST),
    Picture::new(-135, 232, HYDRA),
    Picture::new(-132, 326, CAMP),
    Picture::new(-135, 364, BONES),
];

/// 서양 성채. 왼쪽 위에 성주의 집, 오른쪽 위에 교회, 가운데에 우물과 광장이 있다.
const CITADEL: &str = "

 WWWWW                   WWW        WWW                   WWWWW
 WHHHW,,,,,,,,,,,,,,,,,,,WHW        WHW,,,,,,,,,,,,,,,,,,,WHHHW
 WHHHW,,,,,,,,,,,,,,,,,,,WHW        WHW,,,,,,,,,,,,,,,,,,,WHHHW
 WHHHW,,,,,,,,,,,,,,,,,,,,,          ,,,T,,,,,,,,,,,,,,,,,WHHHW
 WHHHW,,,,,,,,,,,,,,,,,,,,,          ,,,,HHHHHHHHH,,,,,,,,WHHHW
 ,,,,,WWWW,,,,,,,,,,WWWW,,,          ,,,,HHHHHHHHH,,,,,,,,,,,,,
 ,,,,,WHHWWWWWWWWWWWWHHW,,T          T,,,HHHHHHHHH,,i,,i,,,,,,,
 ,,,,,WHHWHHHHHHHHHHWHHW,,,          ,,,,HHHHHHHHH,,,,,,,,,,,,,
 ,,,,,WHHWHHHHHHHHHHWHHW,,,          ,,,,HHHHHHHHH,,,,,,,,,,,,,
 ,,,,,,WooHHHHHHHHHHooW,,,,          ,,,,HHHHHHHHH,,i,,i,,i,,,,
 ,,,,,,WooHHHHHHHHHHooW,,,T          T,,,,,WHHHW,,,,,,,,,,,,,,,
 ,,,,,,WooooHHHHHHooooW,,,,          ,,,,,,WHHHW,,,,,,,,,,,,,,,
 ,,,,,,WooooooooooooooW,,,,          ,,FFFFWHHHW,,,,,HHHHHHH,,,
 ,,,,,,WooooooooooooooW,,,,          ,,ffff,ppp,,,,,,HHHHHHH,,,
 ,,,,,,WooooNooooNooooW,,,T          T,ffff,ppp,,,,,,HHHHHHH,,,
 ,,,,,,WooooooooooooooW,,,,          ,,ffff,ppp,,,T,,HHHHHHH,,,
 ,,,,,WWWWooooooooooWWWW,,,          ,,ffff,ppp,,,,,,HHHHHHH,,,
 ,,,,,WHHWooooooooooWHHW,,,          ,,ffff,pppppppppppppppp,,,
 ,,,,,WHHWooooooooooWHHW,,T          ,,FFFF,pppppppppppppppp,,,
 ,,,,,WHHWWWooooooWWWHHW,,,          ,,,,,,,ppp,fffffffffff,,,,
 ,,,,,,,,,,NppppppN,,,,,,,,          ,,,,,,,ppp,FFFFFFFFFFFF,,,
 ,,,,,,,,,,,pppppp,,,,,,,,,          ,,,,,,,ppp,,,,,,,,,,,,,,,,
            ppp           PPPPPPPPPPPPP           ppp
   ,,,,,,,,,pppoHHHHHHHHHoPPPPPSSSPPPPPoHHHHHHHHHoppp,,,,,,,,
   ,,,,,,,,,pppoHHHHHHHHHoPPPPPSwSPPPPPoHHHHHHHHHoppp,HHHHHHH
   HHHHHHH,,pppoHHHHHHHHHoPPPPPSSSPPPPPoHHHHHHHHHoppp,HHHHHHH
   HHHHHHH,,pppoHHHHHHHHHoPPPPPPPPPPPPPoHHHHHHHHHoppp,HHHHHHH
   HHHHHHH,,pppoHHHHHHHHHoPPPPPPPPPPPPPoHHHHHHHHHoppp,HHHHHHH
   HHHHHHH,,pppooPPPPsPPPPPPPPPPPPPPPPPPPPPmPPPPooppppppppppp
   HHHHHHH,,pppooPPPPPPPPPPPPPoooooPPPPPPPPPPPPPooppppppppppp
   ,,,HHH,,,pppooPPPPPPPPPPoooPPoPPoooPPPPPPPPPPooppp,,,,,,,,
   ,,,HHH,,,pppooPPPPPPPPPooPPPPoPPPPooPPPPPPPPPooppp,,,,,,,,
   ppppppppppppooPPPPPPPPoPPPPPPoPPPPPPoPPPPPPPPooppp,,,,f,T,
   ppppppppppppoNPPPPPPPooPPPPPPoPPPPPPooPPPPPPPNoppp,,T,ff,,
   ,,,,,,,,,pppooPPPPPPPoPPPPPPPoPPPPPPPoPPPPPPPooppp,,,,,,,,
   ,Tff,T,,,pppooPPPPPPooPPPPPPoooPPPPPPooPPPPPPooppp,,,,,,,,
   ,,,f,,,,,pppooPPPPPPoPPPPPPoooooPPPPPPoPPPPPPooppp,HHHHHHH
   ,,,,,,,,,pppoIPPPPPPoPoooooooooooooooPoPPPPPPIoppp,HHHHHHH
   HHHHHHHH,pppooPPPPPPoPPPPPPoooooPPPPPPoPPPPPPooppp,HHHHHHH
   HHHHHHHH,pppooPPPPPPooPPPPPPoooPPPPPPooPPPPPPooppp,HHHHHHH
   HHHHHHHH,pppooPPPPPPPoPPPPPPPoPPPPPPPoPPPPPPPooppp,HHHHHHH
   HHHHHHHH,pppoNPPPPPPPooPPPPPPoPPPPPPooPPPPPPPNoppp,HHHHHHH
   ppppppppppppooPPPPPPPPoPPPPPPoPPPPPPoPPPPPPPPooppppppppppp
   ppppppppppppooPPPPPPPPPooPPPPoPPPPooPPPPPPPPPooppppppppppp
   ,,,,,,,,,pppooPPPPPPPPPPoooPPoPPoooPPPPPPPPPPooppp,,,,,,,,
 WWW,,,T,,,,pppooPPPPPPPPPPPPPoooooPPPPPPPPPPPPPooppp,,,,,,,WWW
 WHW,,,,,,,,pppoIoooooooooooooooooooooooooooooooIoppp,,,,,,,WHW
 WHW,,,,,,,,pppoooooooooooooooooooooooooooooooooooppp,,,,,,,WHW
 WHW,,,,,,,,ppp,,,,,,,,,,,,          ,,,,,,,,,,,,,ppp,,,,,,,WHW
            ppp                                   ppp






              ppp                              ppp
 WWW,,,,,,,,,,ppp,,,,,,,,,,,        ,,,,,,,,,,,ppp,,,,,,,,,,WWW
 WHW,,,,,,,,,,ppp,FFFFFFFFF,        ,,,HHHHHHHHppp,,,,,,,,,,WHW
 WHW,,HHHHHHHHppp,,ddddddd,,        ,,,HHHHHHHHpppT,,wwww,,,WHW
 WHW,,HHHHHHHHppp,,ddddddd,,        ,,,HHHHHHHHppp,,wwwwwww,WHW
 ,,,,,HHHHHHHHppp,,ddddddd,,        ,,,HHHHHHHHppp,,wwwwwww,,,,
 ,,,,,HHHHHHHHppp,,ddddddd,,        ,,,HHHHHHHHppp,,wwwwwww,,,,
 ,,,,,HHHHHHHHppp,,ddddddd,,        ,,,ppppppppppp,,wwwwwww,,,,
 ,,,,,ppppppppppp,,ddddddd,,        ,,,ppppppppppp,,,wwww,,,,,,
 ,,,,,ppppppppppp,,ddddddd,,        ,,,,,,,,,,,,,,,,,,,,,,,,,,,
 ,,,,,,,,,,,,,,,,,FFFFFFFFF,        ,,,,,,,,,,,,,,,,,ffff,,,,,,
 ,,,,,,,,,,,,,,,,,,,,,,,,,,,        ,,,T,,,T,,,T,,,T,ffff,,,,,,
 ,,,,,,,DDDDDDDDDDDDDDD,,,,,        ,,,,,,,,,,,,,,,,,,,,,,,,,,,
 WWWWW,,ddddddddddddddd,,,,,        ,,,,,,,,,,,,,,,,,,,,,,WWWWW
 WHHHW,,DDDDDDDDDDDDDDD,,,,,        ,,,T,,,T,,,T,,,T,,,,,,WHHHW
 WHHHW,,ddddddddddddddd,,WWW        WWW,,,,,,,,,,,,,,,,,,,WHHHW
 WHHHW,,,,,,,,,,,,,,,,,,,WHW        WHW,,,,,,,,,,,,,,,,,,,WHHHW
 WHHHW                   WHW        WHW                   WHHHW";

/// 날개가 네 개인 풍차와 방앗간 집.
const WINDMILL: &str = "
  ,,bb,,,,,,,bb,,,,,
 ,,,,bb,,,,,bb,,,,,,,
,,,,,,bb,,,bb,,,,,,,,,
,ff,,,,bWWWb,,,,,,,,,,,
,fff,,,,WWW,,,,,HHHHH,,,
,,,,,,,bWHWb,,,,HHHHH,,,
,,,,,,bbWHWbb,,,HHHHH,,,
,,,,,bb,WHW,bb,,HHHHH,,,
,,,,bb,,WHW,,bb,,ppp,,,,
,,,,,,,,ppp,,,,,,ppp,,,
,,,,,,,,pppppppppppp,,,
,dd,dd,,ppp,,,,,,,,,,,
 dd,dd,,ppp,FFFFFF,,,
  ,,,,,,ppp,,,,,,,";

/// 헛간과 방목장이 딸린 농가.
const FARMSTEAD: &str = "
 ,,,,,,,,,,,,,,,,,,,,,,,T
,T,HHHHHHHH,,,,HHHHH,,,,,,
,,,HHHHHHHH,,,,HHHHH,,T,,,
,,,HHHHHHHH,f,,HHHHH,,,,,,
,,,HHHHHHHH,ff,HHHHH,,,,,,
,,,pppppppp,,,,HHHHH,,,,,
,,,pppppppppppppppppp,,,,
,SSS,ppp,,,,,,,,,ppp,,,,,
,SwS,ppp,,,,,,,,,ppp,,T,,
,SSS,ppp,,FFFFFF,,,,FFFFF
,,,,,ppp,,,ddddddddddddd,
,DDDDppp,,,dddddddddddd,,
,....ppp,,,ddddRRdddddd,,
,DDDDppp,,,dddddddddddd,,
,....ppp,,,dddddddddddd,,
,DDDDppp,,FFFFFFFF,,,FFFF
,,,,,ppp,,,,,,,,,,,,,,,,";

/// 포도밭과 별장.
const VINEYARD: &str = "
 ,,,,,,,,HHHHHHHHH,,,,,,,,
,T,,,,,,,HHHHHHHHH,,,,,,,T,,
,,,,HHHHHHHHHHHHHH,,,T,,,,,,
,,,,HHHHHHHHHHHHHH,,,,,,,,,,
,,,,HHHHHHHHHHHHHH,,,,,,,,,,
,,T,pppppppppppppp,,,,,,T,,,
,,,,pppppppppppppp,,,,,,,,,,
,,,,,,,,,,,,pppp,,,,,,,,,,,,
FFFFFFFFFFF,pppp,FFFFFF,,FFF
,,,,,,,,,,,,pppp,,,,,,,,,,,,
,,,,,,,,,,,,pppp,,,fffffff,,
,,,,,,,,,,,,pppp,,,,,,,,,,,,
FFFF,,FFFFF,pppp,FFFFFFFFFFF
,,,,,,,,,,,,pppp,,,,,,,,,,,,
,ffffffff,,,pppp,,,,,,,,,,,,
,,,,,,,,,,,,pppp,,,,,,,,,,,,
FFFFFFFFFFF,pppp,FFF,,FFFFFF
,,,,,,,,,,,,pppp,,,,,,,,,,,,
,,,,,,,,,,,,pppp,,ffffff,,,,
,,,,,,,,,,,,pppp,,,,,,,,,,,,
FFFFFFF,,,,,pppp,FFFFFFFFFFF
,,,,,,,,,,,,pppp,,,,,,,,,,,,
,,,,,,,,,,,,pppp,,,,,,,,,,,,";

/// 물방아 못. 위아래로 시내가 이어진다.
const WATERMILL: &str = "
  ,,,,,,,,,www,,,,,
 ,,T,,,,,,,www,,,T,,
,,,,HHHHHHbbwwwww,,,
,,,,HHHHHHbbwwwwwww,
,T,,HHHHHHbbwwwwwwww
,,,,HHHHHHbbwwwwwwww
,,,,HHHHHHbbwwwwwwww
,,,,pppppp,,wwwwwww,
,,pppppppp,,,wwwww,,
,,ppp,,f,,,,,,www,,,
pppppppppppppbbbbbpp
pppppppppppppbbbbbpp
ppp,,,,,,,,,,bbbbb,,
,,,,FFFFF,,,,,www,,";

/// 줄 맞춰 심은 과수원.
const ORCHARD: &str = "
  ,,,,,,,,,ppp,,,,,,,,,,,
 ,T,,,T,,,TpppT,,,T,,,T,,,T
,,,,,,,,,,,ppp,,,,,,,,,,,,,
,,,,ff,,,,,ppp,,,,,,ff,,,,,
,,,,,,,,,,,ppp,,,,,,,,,,,,,
,,T,,,,,,,TpppT,,,T,,,T,,,T
,,,,,,,,,,,pfp,,,,,,,,,,,,,
,,,,,,,,,,,ppf,,,,,,,,,,,,,
ppppppppppppppppppppppppppp
ppppppppppppppppppppppppppp
ppppppppppppppppppppppppppp
,,,,,,,,,,,ppp,,,,,,,,,,,,,
,,,,,,,,ff,ppp,,,,,,,,,,,,,
,,T,,,T,,,TpppT,,,T,,,,,,,T
,,,,,,,,,,,ppp,,,,,,,,,,,,,
,,,,,,,,,,,ppp,,ff,,,,,,,,,
,,,,,,,,,,,ppp,,,,,,,,,,f,,
,,T,,,T,,,TpppT,,,T,,,T,,,T
 ,,,,,,,,,,ppp,,,,,,,,,,,,";

/// 우물 둘레에 모인 마을.
const HAMLET: &str = "
T,,,,,,,,,,,,ppppp,,,,,,,,,,,,,
,,,,,,,,,,,,,ppppp,,HHHHHHHHH,,
,,HHHHHHHH,,,ppppp,,HHHHHHHHH,,
,,HHHHHHHH,,Tppppp,,HHHHHHHHH,,
,,HHHHHHHH,,,ppppp,,HHHHHHHHH,,
,,HHHHHHHH,,,ppppp,,HHHHHHHHH,,
,,HHHHHHHH,,,ppppp,,,,,HHHH,,,,
,,,,pppp,,,,,ppppp,,,ppp,,,,,,,
,,,,pppppppppppppppppppp,,,,,,,
T,,,,,,,ppppppppppppppp,,,,,,T,
,,,,,,,,pp,,,,,,,,,,,pp,,,,,,,,
,,,,,,,,pp,f,,SSS,,T,pp,,,,,,,,
pppppppppp,ff,SwS,,,,pppppppppp
pppppppppp,,,,SSS,,,,pppppppppp
pppppppppp,,,,,,,,f,,pppppppppp
pppppppppp,,f,,,,,,,,pppppppppp
,,,,,,,ppp,T,,,,,f,T,pp,,,,,,,,
,HHHHHHppp,,,,,,,,,,,ppp,,,,,,,
,HHHHHH,ppppppppppppppppHHHHHH,
,HHHHHH,ppppppppppppppppHHHHHH,
,HHHHHH,,,,,,pppppT,,,,,HHHHHH,
,,ppHHHHHHHH,ppppp,,,,,,HHHHHH,
,,ppHHHHHHHH,ppppp,FFFFFHHHHHH,
,,,,HHHHHHHH,ppppp,,DDD......,,
T,,,HHHHHHHH,ppppp,,DDD......,,
,,,,,ppppppppppppp,FFFFFFFFFF,,
,,,,,ppppppppppppp,,,,,,,,,,,,,";

/// 누가 세웠는지 모르는 선돌.
const STONE_CIRCLE: &str = "
    ,,,,,,,,,,,
  ,,,,^^,,,^^,,,,
 ,,,,,,,,,,,,,,,,,
 ,^^,,ffffff,,,^^,
,,^,,ff::::ff,,,^,,
,,,,,f::::::f,,,,,,
,,,,ff::^^::ff,,,,,
,^,,ff::^^::ff,,,^,
,^,,,f::::::f,,,,^,
,,,,,ff::::ff,,,,,,
 ,,,,,ffffff,,,,,,
 ,,^^,,,,,,,,,^^,,
  ,,,,,,^^,,,,,,,
    ,,,,,,,,,,,";

/// 종탑이 선 시골 교회와 묘지.
const CHURCH: &str = "
,,,T,,,,,,,,,,,,,,,,,,,
,,,,,HHHHHHHHH,,,,,,,,,
,T,,,HHHHHHHHH,,i,,i,,i
,,,,,HHHHHHHHH,,,,,,,,,
,,,,,HHHHHHHHH,,,,,,,,,
,,,,,HHWWWWWHH,,i,,i,,i
,,,,,,,WHHHW,,,,,,,,,,,
,ff,,,,WHHHW,,,,,,,,,,,
,fff,,,WHHHW,,,,i,,,,,i
,,,,,,,,ppp,,,,,,,,,,,,
,,,,,,,,ppp,,,,,,,,,,,
,T,FFFF,ppp,FFFFFFFF,,
,,,,,,,,ppp,,,,,,,,";

/// 쇠창살이 내려온 북쪽 성문.
const GATEHOUSE: &str = "
WWWWWWWWWWWWFFFFFFWWWWWWWWWWWW
WooooooooWWWFFFFFFWWWooooooooW
WooooooooWooooooooooWoooooiooW
WooioooooWoNooooooNoWooooooooW
WooooooooWooooooooooWooooooooW
WooooooooWooooooooooWooooooooW
WWWWoooWWWooooooooooWWWWoooWWW
  i       oIooooooIo
          oooooooooo       i";

/// 집터만 남은 거리. 왼쪽 골목으로 왕의 길이 지난다.
const QUARTER: &str = "
ooWWWWWWWWoooooooooooooooooooooWWWWWWooWWW
W,i,,,,,,WooooooooWWWWWWWWoooooW,,,,,,,,,W
W,,,,,,,,oooooooooW,,,,,,,oooooo,,,,,,,,,W
W,,,T,,,,oooooooooW,,,,,,,Wooooo,,,T,,,,,W
W,,,,,,,,oooooooooo,,ff,,,Wooooo,,,,,,,,,W
W,,,,,,,,Wooooooooo,,,,,,,WooooW,,,,,,f,,o
W,,,,,,,,WooooooooW,,,,,,,WooooW,,,,,,,,,o
WWWooooWWWoooooooiWWWoooWWWooooWWWooooWWWo
 ooooooooooooooooooooooooooooooooooooooooo
,,,,ooooioooooooooooooooooooiooooooooooooo
,,,,oooooooooooooooooooooooooooooooo,,,,,,
,,,,oooooooooooooooooooooooooooooooo,,,,,,
o,oooooooooooooooioooooooooooooooooo,,,,,,
WWWWooooWWoooooooooooooooooooooooooooooooo
W,,,,,,,,WooooooooooHHHHHHHooooWWWooooWWWo
W,,,,,,,,WooooooooooHHHHHHHooooW,,,,,,,,Wo
W,,,,f,,,WooooooooooHHHHHHHooooW,,,,,,,,Wo
W,,,,,,,,oooooooooooHHHHHHHooooo,,,,,,,,Wo
W,,,T,,,,oooooooooooHHHHHHHooooo,,,,ff,,Wo
o,,,,,,,,ooooooooooopppppppooooo,,,,,,,,Wo
o,,,,,,,,ooooooooooopppppppooioW,,,,,,,,Wo
oWWWWWWWWWoooooooo,,,,,,,,,ooooWWWWWWWoooo
  oooooooooooooooo,,,,,,,,,ooooooooooooooo
   ooooooooooooooo,,,,,,,,,o,oooooooooooo";

/// 분수가 있던 왕의 뜰.
const GARDEN: &str = "
,,,,,,,,,,,,,PPPPP,,,,,,,,,,,,,
,FFFF,,FFFF,,PPPPP,,FFF,,,FFFF,
,,,,,,,,,,,I,PPPPP,I,,,,,,,,,,,
,,ffffffff,,,PPPPP,,,ffffffff,,
,,fffTffff,,,PPPPP,,,ffffTfff,,
,,ffffffff,,,PPPPP,,,ffffffff,,
,,,,,,,,,,,,,PPPPP,,,,,,,,,,,,,
,,,,F,,FFFFPPPPPPPPPFFFF,,FFFF,
,,,,,,,,,,PPPPPPPPPPP,,,,,,,,,,
,,,,,,I,,PPPPPPSPPPPPP,,I,,,,,,
PPPPPPPPPPPPPSSwSSPPPPPPPPPPPPP
PPPPPPPPPPPPSSwwwSSPPPPPPPPPPPP
PPPPPPPPPPPPSwwwwwSPPPPPPPPPPPP
PPPPPPPPPPPPSSwwwSSPPPPPPPPPPPP
PPPPPPPPPPPPPSSwSSPPPPPPPPPPPPP
,,,,,,I,,PPPPPPSPPPPPP,,I,,,,,,
,,,,,,,,,,PPPPPPPPPPP,,,,,,,,,,
,FFFF,,FFFFPPPPPPPPPFFFF,,FFFF,
,,,,,,,,,,,,,PPPPP,,,,,,,,,,,,,
,,ffffffff,,,PPPPP,,,ffffffff,,
,,fffTffff,,,PPPPP,,,ffffTfff,,
,,ffffffff,,,PPPPP,,,ffffffff,,
,,,,,,,,,,,I,PPPPP,I,,,,,,,,,,,
,FFFF,,,,,F,,PPPPP,,FFFF,,FFFF,
,,,,,,,,,,,,,PPPPP,,,,,,,,,,,,,";

/// 해자를 두른 큰 성. 남북은 다리로, 동서는 무너진 성벽이 해자를 메운 곳으로 드나든다.
const KEEP: &str = "
       wwwwwwbbbbbbwwwwwwwwwwwwwwwwww
    wwwwwwwwwbbbbbbwwwwwwwwwwwwwwwwwwwww
   wwwwwwwwwwbbbbbbwwwwwwwwwwwwwwwwwwwwww
  wWWWWWwwwwwbbbbbbwwwwwwwwwwwwwwwwwWWWWWw
 wwWTTTWwwWWWbbbbbbWWWwwwwwwwwwwwwwwWTTTWww
 wwWTTTWWoWWWbbbbbbWWWWWWWWWWWWWWWWWWTTTWww
 wwWTTTWooWWWooooooWWWooooNooooNooooWTTTWww
wwwWTTTWoooNooooooooWooooooAAAAoooooWTTTWwww
wwwWWWWWooooooooooooWooooooAAAAoooooWWWWWwww
wwwwwWooooooooooooooWoooIooooooooIooooWwwwww
wwwwwWoo,,,,ooooooooWoooooooooooooooooWwwwww
wwwwwWoo,,,,ooooooooooooooooooooooooioWwwwww
wwwwwoooioooooooooooooooIooooooooIooooooo,o,
wwwwwooooooooooooooooooooooooooooooooooooo,o
wwwwwWoooooooooooooooooooooooooooooooooooooo
wwwwwWoooooooooooooooooooooooooooooooooooioo
wwwwiWioooooooooooooWoooIooooooooioooooooooo
,o,oooooooooooooooooWooooooooooooooooooio,o,
ooooooooooooooooooooWoooooooooooooooooWwwwww
ooooooooooooooooooooWWWWWWoooooWWWWWWWWwwwww
ooooooooooooooooooooooooooooooooooooooWwwwww
ooooooooooooooooooooooooooooooooooooooWwwwww
,,oooooooooooooooooooooooooooooooiooooWwwwww
wwwiwWooooooooooooooooooSSSoooooooooooWwwwww
wwwwwWoo,,,,ooooooooooooSwSooo,,T,,oioowwwww
wwwwwooi,T,,ooooooooooooSSSooo,,,,,oooowwwww
wwwwwooo,,,,oooooooooooooooooo,,,,,oooWwwwww
wwwwwWooo,ooooooooooooooooooooooo,ooooWwwwww
wwwWWWWWoooNooooooooNoooioooooooooooWWWWWwww
wwwWTTTWooooooooooooooooooooooioooooWTTTWwww
 wwWTTTWooWWWooooooWWWooooooooooooooWTTTWww
 wwWTTTWWWWWWbbbbbbWWWWWWWWWoooWWWWWWTTTWww
 wwWTTTWwwWWWbbbbbbWWWwwwwwwwwwwwwwwWTTTWww
  wWWWWWwwwwwbbbbbbwwwwwwwwwwwwwwwwwWWWWWw
   wwwwwwwwwwbbbbbbwwwwwwwwwwwwwwwwwwwwww
    wwwwwwwwwbbbbbbwwwwwwwwwwwwwwwwwwwww
       wwwwwwbbbbbbwwwwwwwwwwwwwwwwww";

/// 버려진 집터.
const FOUNDATION: &str = "
WWWW  WWWWWWW
W,,oo,,,ooo,W
W,,oo,,,,oo,W
W,ooPPPoo,,,
 ,,oPPPoo,i,
 ,,ooPPo,,,,
W,,,,ooo,,,W
Wooo,,,,,ooW
Wooo,,,,,oiW
WWWW,,,,WWWW";

/// 돌기둥이 늘어선 안뜰.
const CLOISTER: &str = "
WWWWWWWWWWWoooooWWWoooWWWWW
WoooooooooNoooooNoooooooooW
WoooooooooooooooooooooooooW
Woooooooooooooooooooooooooo
WoooIooIooioooooIooIooIoooo
WoooooooooooooooooooooooooW
WoooooooooooooooooooooooooW
WoooIoo,,,,,ooo,,,,,ooioooW
Woooooo,fff,ooo,fff,ooooooW
ooooooo,,,,,ooo,,,,,ooooooo
ooooooooooooSSSoooooooooooo
ooooooooooooSwSoooooooooooo
ooooooooooooSSSoooooooooooo
ooooooo,,,,,ooo,,,,,ooooooo
Woooooo,fff,ooo,fff,ooooooW
WoooIoo,,,,,ooo,,,,,ooIoooW
WoooooooooooooooooooooooooW
WoooooooooooooooooooooooooW
ooooIooIooIoooooIooiooIoooW
ooooooooooooooooooooooooooW
WoioooooooooooooooooooooooW
WoooooooooNoooooNoooooooio
WWWWWoooWWWoooooWWWWWWWWW";

/// 작은 예배당.
const CHAPEL: &str = "
    WWWWWWW
  WWWooooiWWW
  WoooAAAoooW
  WNoooooooNW
  WoooooooooW
  Woooooooooo
  WooIoooIooo
  Wooooooooo,
  ooooooooio,
  oooIoooIoo
  WoooooooooW
  WoooooooooW
  WooIoooIooW
  WoooooooooW
  WWWWoooWWWW";

/// 병사들이 묵던 긴 집.
const BARRACKS: &str = "
WWWWWWWW  WWWWWWWWWWWW
WooooooWooooWooo,,,oiW
WooooooWooooWoo,,,,,oW
WoiooooWooooWooo,T,,oo
WoooooooooooooooooooooW
WooooooooooooooooooooW
WWooooWWooooWWooooWWWW
 oooooooooooooooooooo
 oNooooooNooooNooooo";

/// 둥근 투기장.
const ARENA: &str = "
             WWooooooWW
          WWWWWooooooWWWWW
        WWWoooNooooooNoooWoooo
      WWWooooooooooooooooooooo
     WWooooooooooooooooooooiooo
    WWooooooooooooooooooooooooiW
   WWoooooooIooIDDDDoIoooooooooWW
  WWoooooooIDDDDDDDDDDDDooooooooWW
  WoooooooIDDDDDDDDDDDDDDIoooooooW
 WWooooooDDDDDDDDDDDDDDDDDDIoooooWW
 WoNooooDDDDddDDDDDDDDDDDDDDooooNoW
oooooooIDDDDDDDDDDDDDDDDdDDDIooooooo
oooooooDDDDDDDDDDDDDDDDDDDDDDooooooo
oooooooDDDDDDDDDddddDDDDDDDDDooooooo
oooooooDDDDDDDDDddddDDDDDDDDDooooooo
oooooooDDDDDDDDDddddDDDDDDDDDooooooo
oooooooDDDDDDDDDDDDDDDDDDDDDDooooooo
WWoNoooIDDDdDDDDDDDDDDDDDDDDIoooNoWW
 WooooooDDDDDDDDDDDDDDddDDDDooooooW
 WWoooooIDDDDDDDDDDDDDDDDDDooooooWW
  WoooooooIDDDDDDDDDDDDDDIooooooiW
  WWooooooooDDDDDDDDDDDDIooooooooo
   WoiooooooooIoDDDDIooIooooooooo
    ooooooooooooooooooooooooooWo
     ooooooooooooooooooooooooWW
     ooiWooooooooooooooooooWWW
        WWWoooNooooooNoooWWW
          WWWWWooooooWWWWW
             WWooooooWW";

/// 지붕이 무너진 대성당.
const CATHEDRAL: &str = "
            WWWWW
          WWWoooWWW
         WWoNoooNoWW
        WWoooAAAoooWW
        WooooAAAooooW
        WoooooooooooW
        Woooooooooooo
        WooIoooooIooo
        ooooooooooooW
        oooooooooooiW
        WoooooooooooW
        WooIoooooIooW
WWWWWWWWWoooooooooooWWWooWWWW
WoooooooooooooooooooooooooooW
WoooIoooooooooooooooooooIoooW
ooooooooooooPPPPPoooooooooooo
ooooooooooooPPPPPoooooooooooo
ooooooooooooPPPPPoooooooooooo
ooooooooooooPPPPPoooooooooooo
ooooooooooooPPPPPoooooooooooo
WoooIoooooooooooooooooooioooW
WoooooioooooooooooooooooooooW
WWWWoooWWoooooooooooWooWWWWWW
        WoooooooooooW
        oooIoooooIooW
       iooooooooooooW
        ooooooooooooo
        Wooooooooooooi
        WooIoooooiooo
        WoooooooooooW
        WoooooooooooW
        WooioooooIooW
        WoooooooooooW
        WoooooooooooW
        WWWWoooooWWWW
        WWW ooooo WWW
        WWW ooooo WWW";

/// 기사들의 묘지.
const GRAVEYARD: &str = "
FFFFF,,,,,FFFFF
,,,,,,,,,,,,,,,
,i,,i,,,,i,,i,,
,,,,,,,,,,,,,,,
,,,,,,,,,,,,,,T
,i,,i,,,,i,,,,,
,,,,,,,,,,,,,,,
,,,,,,,,,,,,,,,
,i,,,,,,,i,,i,,
,,,,,,,,,,,,,,,
T,,,,,,,,,,,,,,
,i,,i,,,,,,,i,,
,,,,,,,,,,,,,,,
FFFFF,,,,,FFFFF";

/// 옆으로 쓰러진 둥근 탑.
const FALLEN_TOWER: &str = "


   WWWWWWWW     i              i
  WWWooooWWW                    WWW
 WWooooooooWW ooooWWWoWWWWWoWWW WWW
 WWoNooooNoooooooooooooooooooooooo i
WWoooooooooooooooooiooooooooiooooo
WWooooooooooooooooooo,,,ooooooooooWW
WWooooooooooooooooooo,T,oooooooooWWW
WWoooooooooooooooiooo,,,oooooooooWWW
WWoooooooooooooooooooooooioooooooo
 WWooooooooooooooooooooooooooooooo
 WWooooooooWW ooooWWWWooWWWWWWooooW i
  WWWooooWWW           i        WWW
   WWooooWW
     oooo";

/// 마상 시합장.
const TOURNEY: &str = "
  N    N   ooooooo   N    N
 oooooooooooooooooooooooooooo
WWWWWWWoooooIoooIoooooWWWWWWWW
oooooooooooooooooooooooooooooo
,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
,DDDDDDDDDDDDDDDDDDDDDDDDDDDD,
DDDDDDDDDDDDDDDDDDDDDDDDDDDDDD
DDDDDDDDDDDDDDDDDDDDDDDDDDDDDD
DDDDDFFFFFFFFDDDDDFFFFFFFDDDDD
DDDDDDDDDDDDDDDDDDDDDDDDDDDDDD
DDDDDDDDDDDDDDDDDDDDDDDDDDDDDD
,DDDDDDDDDDDDDDDDDDDDDDDDDDDD,
,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
oooooooooooooooooooooooooooooo
WWWWWWooooooIoooIooooWWWWWWWWW
 ooooiooooooooooooooooooiooo
  N    N   ooooooo   N    N";

/// 쇠창살이 내려온 남쪽 성문.
const SOUTH_GATE: &str = "
 oooooooooooooooooooooooooooo
WWWoooWWWWoIooooooIoWWWWoooWWW
WooooooooWoooooooooooWoooooooW
WooiooooooooooooooooooooooiooW
WooooooooWoooooooooooWoooooooW
WWooooooWWNoooooooooNWWooooooW
 WWWWWWWWWWWFFFFFFFWWWWWWWWWW";

/// 용이 모은 보물 더미.
const HOARD: &str = "
        ^^^R^^^^^^
      ^^^^:^^^::^^^^^
    ^^^^::::::::::^^^^
   ^^^:::::aa::::::::^^^
  ^^R:::a:aaaa:a:::::R^^^
  ^^:::aaaaacaaaaa::::::^^
 ^^::::aacaGGGaaaaa::::::::
^^R:::aaaGGGGGGiaaaa::::::::
^^::::aaGGGNGGGGGaca:::::::
^^::::aaaGGGGGGGGaaa:::::::
^^::::acaGiGGGGGaaaa:::::^
^^::::aaaaaGGGGaaaa:::::^^
^^R:::::aaaaaaacaaa::::^^^
 ^^::::::aaaacaaaa::::R^^
 ^^^:::::::aaaaaa::::^^^
  ^^R:::::::aaa:::::^^^
   ^^^:::::::aa::::^^
    ^^^::::::::::::^^
      ^^:::::::::::^
      ^::::::::::::";

/// 마른풀을 깐 와이번의 둥지.
const ROOST: &str = "
  :^::^^:
 ^::ddd::^
^::ddddd:^
::ddRRddd:
^:ddRdddd:
:::ddddd:^
 ^::ddd::
  ^^:::^:";

/// 반쯤 무너진 망루.
const WATCHTOWER: &str = "
      :::::
   ::WWWWW:::
  ::WWoooWW:::
 :::WoooooW::::
 ::WWoooooWW::i:
 ::WooooooW:::::
 ::WWooooo:::i::
 :::Woooo:i:::::
  ::WWooooW:::::
   ::Noooo::i::
   ::::ooo:::::
     :::::::::";

/// 벼랑에 뚫린 광산.
const MINE: &str = "
 ^^^^^^^^^^^^^^^^^
^^^^^^^^^WHW^^^^^^^^
^^^^R:^^^WHW^^^:R^^^
^^R::::^^bb^^:::::R^
^:::::::RbbR:::::::^
^::R:::::bb::::HHHH:
::R::R:::bb::::HHHH:
::::R::::bb::::HHHH:
:::::::::bb:::::pp::
:::::::::bbbbbbbbb::
::R:R:::::bbbbbbbb::
:::R::i:::::::::bb::
 :::::::::::::::bb:
  :::::::::::::::bb";

/// 머리 다섯을 뻗은 모양의 늪. 가운데 섬을 지나 남북으로 건넌다. 오른쪽 아래에서 시내가 시작된다.
const HYDRA: &str = "
           :::::::::
      ::www::::::::www:::
   :::wwww:::www::::www::::
  ::::www::::www::::www:::::
 ::R:::www:::www:::www::::::
 ::::::wwww::www::www:::::::
:::www:::wwwwwwwbbwww:::::::
:::wwwww::wwwwwwbbw::wwww:::
::::::wwwwwwwwwwbbwwwwwww:::
:R::::::wwwww::::::wwww:::::
::::::::wwww:::::::www:::::
 ::^^:::::www:::^:::www::::::
 :^^^:::::::ww:::::wwwwww::::
  ::::::::::www:bb:wwwwwwwwww
   :::R::::::wwwbbwwwwwwwwwww
     :::::::::::bb::::::::::
        ::::::::::::::::";

/// 용을 잡으러 온 기사들의 진지.
const CAMP: &str = "
  WWWWWW::::WWWWWWW
 WHHHH::::::::::HHHHW
 WHHHH::::::::::HHHHW
WWHHHH::N:::N:::HHHHWW
W:::::::::::::::::::::
W::::::::::a:::::::::W
::::::::::aca:::::::::
::::::i::acaca::i:::::
::::::::::aca:::::::::
W::::::::::a:::::::::W
W:R:R::::::::::::::::W
W::R::::::::::::HHHHWW
 :::::::N:::N:::HHHHW
 W::::::::::::::HHHHW
  WWWWW:::::::WWWWWW";

/// 누워서 굳은 용의 뼈.
const BONES: &str = "
          :::::::::::::
      ::::::::::::::::::::
    ::::::::::::Z::::::::::::
   ::::::::::Z::Z::Z::::::::::
 ::MMMMM:::::Z::Z::Z::Z:::::::::
::MMMMMMM:Z::Z::Z::Z::Z:::::MMM::
:MMMZMMMM::MM:MM:MM:MM::::::::MM:
:MMMMMMMMMMMMMMMMMMMMMMMM:::::MM:
:MMMMMMMMMMMMMMMMMMMMMMMMMM::MMM:
:MMMZMMMM::MM:MM:MM:MM::MMMMMMM::
::MMMMMMM:Z::Z::Z::Z::Z:::MMMM:::
 ::MMMMM:::::Z::Z::Z::Z::::::::
   ::::::::::Z::Z::Z:::::::::
    ::::::::::::Z::::::::::
      :::::::::::::::::::";
