//! 천국과 극락. 흰 길로 이어진 구름 섬들 위쪽에, 금빛 큰길로 나뉜 연꽃 뜰이 있다.

use crate::canvas::tile::*;
use crate::curve::Distance;
use crate::land::{Land, Plot};
use crate::layout::{Realm, Rect, Yard, distance};
use crate::noise::{chance, patches};
use crate::picture::Picture;

// 무작위 값마다 다른 시드. `patches`는 다음 번호까지 쓴다.
const BORDER: u32 = 3000;
const FRAY: u32 = 3002;
const EDGE: u32 = 3010;
const SHORE: u32 = 3020;
const MOAT: u32 = 3022;
const PAVING: u32 = 3030;
const PUFFS: u32 = 3040;
const STRAY_PUFF: u32 = 3042;
const GROVE: u32 = 3050;
const CROWN: u32 = 3060;
const TUFT: u32 = 3070;

const AREA: Rect = Realm::Sky.area();
const HAVEN: Rect = Realm::Sky.haven().unwrap();
/// 천국의 맨 윗줄. `zones.json`과 같다.
const HEAVEN_TOP: i32 = -72;

/// 가운데와 반지름.
type Circle = (i32, i32, f32);

/// 구름 섬. 겹친 두 섬은 목으로 이어지고, 떨어진 두 섬은 길이 다리가 된다.
#[rustfmt::skip]
const ISLANDS: &[Circle] = &[
    (20, -57, 17.0), (49, -61, 16.0), (72, -58, 15.0), (19, -25, 16.0), (47, -28, 16.0),
    (72, -29, 14.5), (34, -13, 8.0), (62, -13, 9.0), (80, -15, 7.0),
    (126, -27, 13.5), (145, -26, 16.0), (166, -27, 14.0), (184, -20, 14.0),
    (178, -53, 15.0), (203, -56, 17.0), (204, -34, 17.5), (232, -58, 16.0), (233, -26, 16.0),
    (216, -13, 7.0),
];

/// 섬에 난 구멍. 앞의 넷은 회랑을 하늘 위의 다리로 만든다.
#[rustfmt::skip]
const GAPS: &[Circle] = &[
    (171, -76, 5.0), (190, -76, 5.5), (169, -61, 5.0), (190, -61, 5.5),
    (77, -73, 2.4), (79, -51, 2.2), (10, -41, 2.4), (64, -19, 2.2),
    (154, -17, 2.4), (222, -55, 2.4), (214, -76, 2.4),
];

/// 극락의 작은 못.
#[rustfmt::skip]
const PONDS: &[Circle] = &[
    (15, -122, 5.0), (24, -92, 5.0), (68, -93, 5.5), (77, -126, 5.5), (92, -129, 5.5),
    (112, -131, 4.5), (124, -112, 2.6), (173, -110, 2.8), (134, -99, 2.6), (161, -97, 3.0),
    (32, -100, 2.4), (242, -127, 3.2), (186, -134, 2.6), (87, -98, 2.6),
    (247, -84, 2.8),
];

/// 보리수 숲.
#[rustfmt::skip]
const GROVES: &[Circle] = &[
    (17, -133, 9.0), (26, -80, 9.0), (70, -134, 7.0), (88, -118, 7.0), (62, -80, 9.0),
    (80, -86, 9.0), (83, -98, 6.0), (113, -112, 6.0), (129, -98, 9.0), (152, -98, 8.0),
    (141, -112, 7.0), (171, -97, 7.0), (181, -132, 11.0), (229, -132, 12.0), (243, -114, 8.0),
    (174, -82, 10.0), (228, -80, 8.0), (31, -101, 7.0), (150, -136, 7.0), (58, -100, 6.0),
];

/// 굽은 길. 천국에서는 흰 대리석, 극락에서는 금 벽돌이다.
#[rustfmt::skip]
const PATHS: &[&[(i32, i32)]] = &[
    // 안전지대 왼쪽에서 하늘 샘과 구름 신전으로, 남쪽 섬들을 지나 큰길로 돌아온다.
    &[(84, -68), (72, -67), (58, -63), (45, -57), (32, -57)],
    &[(45, -70), (45, -57), (47, -48), (44, -42), (44, -34)],
    &[(45, -29), (46, -20)],
    &[(21, -46), (18, -38), (23, -28), (34, -24), (46, -20), (58, -24), (72, -31), (86, -37), (99, -37)],
    // 큰길 오른쪽으로 기둥 숲과 하늘 문을 지나 극락의 동쪽 끝까지
    &[(106, -37), (118, -34), (130, -26), (146, -25), (160, -27), (172, -32), (181, -39), (192, -39)],
    &[(179, -66), (180, -55), (175, -44), (172, -32)],
    &[(215, -39), (224, -43), (232, -52), (238, -62), (239, -74), (238, -84), (243, -93), (241, -101), (234, -106)],
    &[(204, -28), (203, -20), (213, -15), (226, -19), (238, -28), (238, -40), (232, -52)],
    // 극락의 서쪽 끝에서 하늘 샘으로
    &[(20, -106), (13, -101), (13, -92), (18, -84), (18, -76), (21, -67)],
    // 금당, 큰길, 연등 마당, 굽이 다리, 연꽃 못을 잇는다.
    &[(66, -118), (76, -113), (88, -114), (99, -119)],
    &[(106, -120), (112, -121), (119, -123)],
    &[(161, -106), (161, -116)],
    &[(176, -122), (181, -119)],
];

/// 곧은 큰길. 양 끝 줄에 천국은 흰 기둥, 극락은 연등이 선다.
struct Avenue {
    rect: Rect,
    /// 기둥 하나가 서는 자리와 기둥 사이의 칸 수. 사냥터를 지나는 길은 사이가 넓다.
    first: i32,
    apart: i32,
}

/// 문에서 문까지의 길을 양쪽으로 두 칸씩 넓힌다. 안전지대의 위와 아래로 나뉜다.
const UPPER_LANE: Avenue = Avenue::new(Rect::new(98, -135, 107, -91), -135, 5);
const LOWER_LANE: Avenue = Avenue::new(Rect::new(98, -45, 107, -13), -13, 5);

const AVENUES: [Avenue; 6] = [
    UPPER_LANE,
    LOWER_LANE,
    // 안전지대의 오른쪽 트임에서 뻗은 흰 기둥의 회랑
    Avenue::new(Rect::new(163, -72, 207, -65), 165, 5),
    Avenue::new(Rect::new(16, -108, 238, -103), 9, 18),
    Avenue::new(Rect::new(43, -114, 48, -69), 0, 9),
    Avenue::new(Rect::new(201, -135, 206, -65), 3, 9),
];

impl Avenue {
    const fn new(rect: Rect, first: i32, apart: i32) -> Self {
        Self { rect, first, apart }
    }

    fn has_post(&self, x: i32, y: i32) -> bool {
        let Rect {
            left,
            top,
            right,
            bottom,
        } = self.rect;
        let (on_side, along) = if self.rect.width() > self.rect.height() {
            (y == top || y == bottom, x)
        } else {
            (x == left || x == right, y)
        };
        on_side && (along - self.first).rem_euclid(self.apart) == 0
    }
}

/// 연꽃 모양의 큰 못. 가운데는 네 칸이 만나는 모서리다.
const LOTUS: (f32, f32) = (203.5, -105.5);
/// 꽃잎 여덟 장이 뻗는 쪽. 가로세로와 대각선으로는 못 위의 길이 난다.
const PETALS: [(f32, f32); 8] = {
    const LONG: f32 = 0.9239;
    const SHORT: f32 = 0.3827;
    [
        (LONG, SHORT),
        (SHORT, LONG),
        (-SHORT, LONG),
        (-LONG, SHORT),
        (-LONG, -SHORT),
        (-SHORT, -LONG),
        (SHORT, -LONG),
        (LONG, -SHORT),
    ]
};

pub struct Sky {
    path: Distance,
}

impl Sky {
    pub fn new() -> Self {
        Self {
            path: Distance::within(AREA, PATHS),
        }
    }

    /// 섬 사이의 하늘, 작은 못, 안전지대를 두른 물.
    fn dig(&self, plot: &mut Plot) {
        for (x, y) in plot.cells() {
            let deep = if is_paradise(x, y) {
                let wave = 1.8 * patches(SHORE, x, y, 7.0);
                PONDS.iter().any(|&pond| from_circle(pond, x, y) < wave)
            } else {
                from_island(x, y) > 0.0
            };
            let moat = 1.3 + 1.6 * patches(MOAT, x, y, 6.0);
            if deep || HAVEN.distance(x, y) as f32 <= moat {
                plot.set(x, y, pool_at(x, y));
            }
        }
    }

    fn pave(&self, plot: &mut Plot) {
        for (x, y) in plot.cells() {
            if self.path.at(x, y) < 2.1 + 0.5 * patches(PAVING, x, y, 5.0) {
                plot.set(x, y, pavement(x, y));
            }
        }
        for avenue in &AVENUES {
            for (x, y) in avenue.rect.cells() {
                plot.set(x, y, pavement(x, y));
            }
        }
        for avenue in &AVENUES {
            for (x, y) in avenue.rect.cells().filter(|&(x, y)| avenue.has_post(x, y)) {
                // 다른 길과 만나는 곳은 비운다.
                let here = |road: &&Avenue| road.rect.grown(1).contains(x, y);
                if AVENUES.iter().filter(here).count() == 1 {
                    let lit = is_paradise(x, y);
                    let post = if lit { LOTUS_LANTERN } else { WHITE_PILLAR };
                    plot.set(x, y, post);
                }
            }
        }
        // 가운데 땅에서 올라오면 먼저 보이는 천국의 문.
        let Rect {
            left,
            right,
            bottom,
            ..
        } = LOWER_LANE.rect;
        plot.set(left, bottom, GOLD_GATE);
        plot.set(right, bottom, GOLD_GATE);
    }

    /// 길에 잘려 한 줄로 남은 구멍은 구름으로 메운다. 둘레의 바닥이 넘어와 덮여 구멍으로 보이지 않으면서 앞을 막는다.
    fn mend(&self, plot: &mut Plot) {
        // 볼거리에 잘리는 것까지 보려고 먼저 그려 본다.
        for sight in SIGHTS {
            plot.draw(sight);
        }
        let slits: Vec<_> = plot
            .cells()
            .filter(|&(x, y)| {
                let is_hole = |(x, y)| !AREA.contains(x, y) || plot.tile(x, y) == SKY_HOLE;
                let mut squares = Rect::new(x - 1, y - 1, x, y).cells();
                is_hole((x, y))
                    && !squares.any(|(x, y)| Rect::new(x, y, x + 1, y + 1).cells().all(is_hole))
            })
            .collect();
        for (x, y) in slits {
            plot.set(x, y, CLOUD);
        }
    }

    /// 구름 덩이는 섬의 가장자리에 뭉치고, 가운데는 싸울 자리로 비운다.
    fn plant_puffs(&self, plot: &mut Plot) {
        for (x, y) in plot.cells() {
            if !plot.free(x, y) || plot.tile(x, y) != CLOUD || self.path.at(x, y) < 4.0 {
                continue;
            }
            let thick = patches(PUFFS, x, y, 5.0) + 0.12 * from_island(x, y).max(-6.0);
            if thick > 0.17 || chance(STRAY_PUFF, x, y) < 0.006 {
                plot.set(x, y, CLOUD_PUFF);
            }
        }
    }

    /// 보리수는 몇 그루씩 모여 선다. 무리 사이는 두 칸 넘게 떨어져 어디로든 빠져나간다.
    fn plant_bodhi(&self, plot: &mut Plot) {
        const APART: usize = 8;
        let corners = (AREA.top..=AREA.bottom)
            .step_by(APART)
            .flat_map(|y| (AREA.left..=AREA.right).step_by(APART).map(move |x| (x, y)));
        for (x, y) in corners {
            let roll = |nth| chance(GROVE + nth, x, y);
            let (x, y) = (x + (roll(0) * 6.0) as i32, y + (roll(1) * 6.0) as i32);
            let radius = if GROVES.iter().any(|&grove| from_circle(grove, x, y) < 0.0) {
                0.6 + 2.2 * roll(2)
            } else if roll(3) < 0.12 {
                1.1
            } else {
                continue;
            };
            for (tx, ty) in Rect::around(x, y, 4).cells() {
                let ragged = 1.6 * patches(CROWN, tx, ty, 3.0);
                let by_road = self.path.at(tx, ty) < 4.0
                    || AVENUES.iter().any(|road| road.rect.distance(tx, ty) < 3);
                if from_circle((x, y, radius), tx, ty) < ragged
                    && !by_road
                    && plot.free(tx, ty)
                    && plot.tile(tx, ty) == JADE_GRASS
                {
                    plot.set(tx, ty, BODHI);
                }
            }
        }
    }
}

/// 꽃잎마다 금 벽돌로 테를 두른다. 이웃한 테가 만나 못 위의 길이 된다.
fn dig_lotus(plot: &mut Plot) {
    // 꽃잎 한 장은 두 원이 겹친 자리다. 못 가운데에서의 거리, 원의 반지름, 두 원이 벌어진 반폭.
    const AWAY: f32 = 17.0;
    const RADIUS: f32 = 14.0;
    const SPREAD: f32 = 9.6;
    let (cx, cy) = LOTUS;
    for (x, y) in Rect::around(cx as i32, cy as i32, 32).cells() {
        let (dx, dy) = (x as f32 - cx, y as f32 - cy);
        let from_petal = PETALS.map(|(px, py)| {
            let along = dx * px + dy * py - AWAY;
            let across = (dx * py - dy * px).abs() + SPREAD;
            (along * along + across * across).sqrt() - RADIUS
        });
        let edge = from_petal.into_iter().fold(f32::INFINITY, f32::min);
        let core = (dx * dx + dy * dy).sqrt();
        if edge < 0.0 {
            plot.set(x, y, LOTUS_POND);
        } else if core < 3.0 {
            plot.set(x, y, JADE_GRASS);
            if core < 1.0 {
                plot.set(x, y, BODHI);
            }
        } else if edge < 2.3 || core < 9.0 {
            plot.set(x, y, GOLD_BRICK);
        }
    }
}

/// 극락의 바닥이 깔리는지. 천국의 구름이 바깥쪽으로만 번진다.
fn is_paradise(x: i32, y: i32) -> bool {
    let spread = 6.0 + 9.0 * patches(BORDER, x, y, 22.0) + 3.0 * patches(FRAY, x, y, 6.0);
    y + (spread.max(0.0) as i32) < HEAVEN_TOP
}

fn pavement(x: i32, y: i32) -> u8 {
    if is_paradise(x, y) {
        GOLD_BRICK
    } else {
        MARBLE
    }
}

fn pool_at(x: i32, y: i32) -> u8 {
    if is_paradise(x, y) {
        LOTUS_POND
    } else {
        SKY_HOLE
    }
}

/// 원의 끝까지의 거리. 안쪽은 음수.
fn from_circle((cx, cy, radius): Circle, x: i32, y: i32) -> f32 {
    distance((cx, cy), (x, y)) - radius
}

/// 천국에서 가장 가까운 섬의 끝까지의 거리. 섬 안은 음수. 안전지대와 극락도 섬으로 친다.
fn from_island(x: i32, y: i32) -> f32 {
    let islands = ISLANDS.iter().map(|&island| from_circle(island, x, y));
    let temple = HAVEN.distance(x, y) as f32 - 6.0;
    let paradise = (y - HEAVEN_TOP) as f32 - 3.0;
    let land = islands.fold(temple.min(paradise), f32::min);
    let gaps = GAPS.iter().map(|&gap| -from_circle(gap, x, y));
    gaps.fold(land, f32::max) + 2.0 * patches(EDGE, x, y, 7.0)
}

impl Land for Sky {
    fn soil(&self, x: i32, y: i32) -> u8 {
        if is_paradise(x, y) { JADE_GRASS } else { CLOUD }
    }

    fn plant(&self, plot: &mut Plot) {
        self.dig(plot);
        dig_lotus(plot);
        self.pave(plot);
        self.mend(plot);
        self.plant_puffs(plot);
        self.plant_bodhi(plot);
    }

    fn sights(&self) -> &[Picture] {
        SIGHTS
    }

    fn haven(&self, plot: &mut Plot, _yard: &Yard) {
        plot.draw(&SKY_TEMPLE);
    }

    /// 담 대신 물과 하늘이 안전지대를 두른다.
    fn wall(&self, x: i32, y: i32) -> u8 {
        pool_at(x, y)
    }

    fn rim(&self, x: i32, y: i32, _depth: i32) -> u8 {
        let tuft = patches(TUFT, x, y, 4.0) > 0.62;
        match is_paradise(x, y) {
            true if tuft => BODHI,
            false if tuft => CLOUD_PUFF,
            _ => pool_at(x, y),
        }
    }

    fn road(&self, _x: i32, y: i32) -> u8 {
        if y < HEAVEN_TOP { GOLD_BRICK } else { MARBLE }
    }

    fn legend(&self) -> &'static [(char, u8)] {
        &[
            ('.', CLOUD),
            ('o', MARBLE),
            ('~', SKY_HOLE),
            ('I', WHITE_PILLAR),
            ('C', CLOUD_PUFF),
            ('G', GOLD_GATE),
            ('H', WHITE_TEMPLE),
            (',', JADE_GRASS),
            ('g', GOLD_BRICK),
            ('=', LOTUS_POND),
            ('B', BODHI),
            ('L', LOTUS_LANTERN),
        ]
    }
}

const SIGHTS: &[Picture] = &[
    Picture::new(25, -133, GOLDEN_HALL),
    Picture::new(35, -99, BODHI_RING),
    Picture::new(118, -132, LANTERN_YARD),
    Picture::new(144, -134, ZIGZAG_BRIDGE),
    Picture::new(11, -68, SKY_WELL),
    Picture::new(37, -39, CLOUD_CHAPEL),
    Picture::new(127, -34, PILLAR_HALL),
    Picture::new(191, -64, HEAVEN_GATE),
    Picture::new(226, -32, FOUNTAIN),
    Picture::new(56, -72, LONE_GATE),
    Picture::new(162, -20, LONE_GATE),
    Picture::new(30, -88, LONE_LANTERN),
    Picture::new(80, -115, LONE_LANTERN),
    Picture::new(66, -86, LONE_LANTERN),
    Picture::new(166, -90, LONE_LANTERN),
    Picture::new(236, -124, LONE_LANTERN),
    Picture::new(8, -32, PILLAR_RUIN),
    Picture::new(68, -55, PILLAR_RUIN),
    Picture::new(182, -21, PILLAR_RUIN),
    Picture::new(222, -66, PILLAR_RUIN),
    Picture::new(164, -54, PILLAR_RUIN),
];

const SKY_TEMPLE: Picture = Picture::new(HAVEN.left, HAVEN.top, TEMPLE_YARDS);

/// 금당과 그 앞의 두 못
const GOLDEN_HALL: &str = "
  ggggggggggHHHHHHHHHHHHHHHHHHgggggggggg
 gggHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHggg
 gggHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHggg
 gggHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHggg
 gggHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHHggg
 gggggggggggHHHHHHHHHHHHHHHHHHggggggggggg
 gggggggggggggggggggggggggggggggggggggggg
 ggLggggLggggggggggggggggggggggggLggggLgg
 gggggggggggggggggggggggggggggggggggggggg
 ggggggggggggggggLggggggLgggggggggggggggg
 gggg===========gggggggggg===========gggg
 ggg=============gggggggg=============ggg
 ggg=============gggggggg=============ggg
 ggg=============LggggggL=============ggg
 ggg=============gggggggg=============ggg
 ggg=============gggggggg=============ggg
 gggg===========gggggggggg===========gggg
 ggggggggggggggggLggggggLgggggggggggggggg
 gggggggggggggggggggggggggggggggggggggggg
  gLggggggLggggggggggggggggggggLggggggLg
                 gggggggg";

/// 보리수가 둥글게 선 터
const BODHI_RING: &str = "
          gg
      BBggggggBB
     BBBggggggBBB
    BBB,,gggg,,BBB
   BBB,,,gggg,,,BBB
  BBB,,,,gggg,,,,BBB
 BBB,,,,,gggg,,,,,BBB
 BB,,,,,gggggg,,,,,BB
 gg,,,,ggg,,ggg,,,,gg
 gggggggg,,,,gggggggg
gggggggg,,BB,,gggggggg
gggggggg,,BB,,gggggggg
 gggggggg,,,,gggggggg
 gg,,,,ggg,,ggg,,,,gg
 BB,,,,,gggggg,,,,,BB
 BBB,,,,,gggg,,,,,BBB
  BBB,,,,gggg,,,,BBB
   BBB,,,gggg,,,BBB
    BBB,,gggg,,BBB
     BBBggggggBBB
      BBggggggBB
          gg";

/// 연등 마당
const LANTERN_YARD: &str = "
gggggggggggggggggggggggggg
gggggggggggggggggggggggggg
ggLgggLgggLgggLgggLgggLggg
gggggggggggggggggggggggggg
gggggggggggggggggggggggggg
ggggLgggLgggLgggLgggLgggLg
gggggggggggggggggggggggggg
gggggggggggggggggggggggggg
ggLgggLgggggggggggLgggLggg
gggggggggggggggggggggggggg
gggggggggggggggggggggggggg
ggggLgggLgggLgggLgggLgggLg
gggggggggggggggggggggggggg
gggggggggggggggggggggggggg
ggLgggLgggLgggLgggLgggLggg
gggggggggggggggggggggggggg
gggggggggggggggggggggggggg";

/// 못을 건너는 굽이 다리
const ZIGZAG_BRIDGE: &str = "

             ========
          =============
        ================
      ==========bbbbbbbbbbb
bbbbbbbbbbb=====bbbbbbbbbbb
bbbbbbbbbbb=====bbbbbbbbbbb==
bbbbbbbbbbb=====bbb=====bbb====
    ====bbb=====bbb=====bbb=====
    ====bbb=====bbb=====bbb======
    ====bbb=====bbb=====bbbbbbbbbb
    ====bbbbbbbbbbb=====bbbbbbbbbb
   =====bbbbbbbbbbb=====bbbbbbbbbb
   =====bbbbbbbbbbb==========
    ============bbb=========
     ===========bbb=======
        ========bbb=====
                bbb
                bbb";

/// 하늘 샘
const SKY_WELL: &str = "
        oooooo
      oooooooooo
    oooIooooooIooo
   oooo~~oooo~~oooo
  oooo~~~oooo~~~oooo
  ooo~~~~oooo~~~~ooo
 ooo~~~~~oooo~~~~~ooo
 oI~~~~~oooooo~~~~~Io
ooo~~~~oIooooIo~~~~ooo
oooooooooooooooooooooo
oooooooooooooooooooooo
oooooooooooooooooooooo
oooooooooooooooooooooo
ooo~~~~oIooooIo~~~~ooo
 oI~~~~~oooooo~~~~~Io
 ooo~~~~~oooo~~~~~ooo
  ooo~~~~oooo~~~~ooo
  oooo~~~oooo~~~oooo
   oooo~~oooo~~oooo
    oooIooooooIooo
      oooooooooo
        oooooo";

/// 구름 신전
const CLOUD_CHAPEL: &str = "
  CC          CC
 CCCHHHHHHHHHHCCC
CCCCHHHHHHHHHHCCCC
 CCCHHHHHHHHHHCCC
  CIHHHHHHHHHHIC
  oooooooooooooo
  oooooooooooooo
  oIooooooooooIo
   oooooooooooo
   .oooooooooo.
    G.oooooo.G
     .oooooo.";

/// 기둥 숲
const PILLAR_HALL: &str = "
oooooooooooooooooooooooo
oooooooooooooooooooooooo
ooIooooIooooIooooIooooIo
oooooooooooooooooooooooo
oooooooooooooooooooooooo
oooooooooooooooooooooooo
ooIooooIooooIooooIooooIo
oooooooooooooooooooooooo
oooooooooooooooooooooooo
oooooooooooooooooooooooo
ooIooooIooooIooooIooooIo
oooooooooooooooooooooooo
oooooooooooooooooooooooo
oooooooooooooooooooooooo
ooIooooIooooIooooIooooIo
oooooooooooooooooooooooo
oooooooooooooooooooooooo";

/// 하늘 문. 금빛 문 셋을 지나 둥근 마당에 든다.
const HEAVEN_GATE: &str = "
        oooooooooo
        oooooooooo
        GooooooooG
        oooooooooo
        oooooooooo
        oooooooooo
        oooooooooo
        GooooooooG
        oooooooooo
        oooooooooo
        oooooooooo
        oooooooooo
        GooooooooG
        oooooooooo
        oooooooooo
        oooooooooo
       ~~~oooooo~~~
      ~~~~oooooo~~~~
     ~~~~IooooooI~~~~
    ~~~~oooggggooo~~~~
   ~~~~ooggggggggoo~~~~
   ~~~ooggooggooggoo~~~
   ~~IoggoooggoooggoI~~
 oooooogooooggoooogoooooo
ooooooggooooggooooggoooooo
ooooooggggggggggggggoooooo
ooooooggggggggggggggoooooo
ooooooggooooggooooggoooooo
 oooooogooooggoooogoooooo
   ~~IoggoooggoooggoI~~
   ~~~ooggooggooggoo~~~
   ~~~~ooggggggggoo~~~~
    ~~~~oooggggooo~~~~
     ~~~~IooooooI~~~~
      ~~~~oooooo~~~~
       ~~~oooooo~~~
          oooooo";

/// 작은 하늘 샘
const FOUNTAIN: &str = "
   ooooooooo
 IoooooooooooI
 ooooo~~~ooooo
oooo~~~~~~~oooo
oooo~~~I~~~oooo
oooo~~~~~~~oooo
 ooooo~~~ooooo
 IoooooooooooI
   ooooooooo";

/// 외딴 금빛 문
const LONE_GATE: &str = "
 oooooooo
oGooooooGo
 oooooooo";

/// 외딴 연등
const LONE_LANTERN: &str = "
 ggg
ggggg
ggLgg
ggggg
 ggg";

/// 무너진 기둥 자리
const PILLAR_RUIN: &str = "
 ooo  oo
oIooooooI
ooooo ooo
 oIoooooo
  ooooIo";

/// 하늘 신전. 위의 반은 극락, 아래의 반은 천국이고 한가운데 바닥에 해가 있다.
const TEMPLE_YARDS: &str = "

            G      G
  HHHHHHHggggggggggggggg=========================ggggB,,,B,,,B,,,B,,,B
  HHHHHHHggggggggggggggg=========================gggg,,,,,,,,,,,,,,,,,
  HHHHHHHgggggggggggggggHHHHHHHHHHHHHHHHHHHHHHHHHgggg,,ggggggggggggg,,
  HHHHHHHggLggggggggLgggHHHHHHHHHHHHHHHHHHHHHHHHHgggg,,gg=========gg,,
  HHHHHHHgggggggggggggggHHHHHHHHHHHHHHHHHHHHHHHHHgggg,,g===========g,B
  ,,,gg,,gggggggggggggggHHHHHHHHHHHHHHHHHHHHHHHHHgggg,,g===========g,,
  ,,,gg,,gggggggggggggggHHHHHHHHHHHHHHHHHHHHHHHHHgggg,,g====BB=====g,,
  ,,,gg,,gggggggggggggLggggggggHHHHHHHHHHHggggggggLgg,,g=====BB====g,,
  B,,gg,BggLggggggggLggggggggggHHHHHHHHHHHggggggggggg,,g===========g,B
  ,,,gg,,gggggggggggggggggggLggHHHHHHHHHHHggLgggggggg,,g===========g,,
  ,,,gg,,ggggggggggggggggggggggHHHHHHHHHHHggggggggggg,,gg=========gg,,
  B,,gg,Bggggggggggggggggggggggggoooooooggggggggggggg,,ggggggggggggg,,
  ,,,gg,,ggggggggggggggggggggggoooooooooooggggggggggg,,,,,,,,,,,,,,,,B
  ,,,gg,,ggLggggggggLgggggggggooooogggooooogggggggggg,,,,,,,,,,,,,,,,,
  B,,gg,Bgggggggggggggggggsggoooogggggggooooggmggggggggggggggggggggggg
  LggggLggggggggggggggggggggooogggooooogggooogggggggggLggggLggggLggggL
 GoooooooooooooooooooooooooooooggoooooooggooooooooooooooooooooooooooooG
  ooooooooooooooooooooooooooooggoooooooooggooooooooooooooooooooooooooo
  oooooooooooooooooooooooooooogoooogggoooogooooooooooooooooooooooooooo
  oooooooooooooooooooooooooooggooogggggoooggoooooooooooooooooooooooooo
  oooooooooooooooooooooooooooggooogggggoooggoooooooooooooooooooooooooo
  oooooooooooooooooooooooooooggooogggggoooggoooooooooooooooooooooooooo
  oooooooooooooooooooooooooooogoooogggoooogooooooooooooooooooooooooooo
 GooooooooooooooooooooooooooooggoooooooooggoooooooooooooooooooooooooooG
  ooooooooooooooooooooooIooooooggoooooooggooooooIoooooIooooIooooIooooI
  HHHHHHHoooooooooooooooooooooogggooooogggoooooooooooooHHHHHHHHHHHHooo
  HHHHHHHoooooooooooooooooooooooogggggggoooooooooooooooHHHHHHHHHHHHooo
  HHHHHHHoooooooooooooooooooooooooogggoooooooooooooooooHHHHHHHHHHHHooo
  HHHHHHHooIooooooooIooooooooooooooooooooooooooooooooooHHHHHHHHHHHHooo
  HHHHHHHooooooooooooooooooooooooooooooooooooooooooooooHHHHHHHHHHHHooo
  HHHHHHHooooooooooooooooooooooooooooooooooooooooooooooHHHHHHHHHHHHooo
  oooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooo
  ooooooooooooooooooooooooI~~~~~~IoooooI~~~~~~Iooooooooooooooooooooooo
  oooooooooIooooooooIooooo~~~~~~~ooooooo~~~~~~~oooooooIoooIooooIoooIoo
  ~~~~~Ioooooooooooooooooo~~~~~~~ooooooo~~~~~~~ooooooooooooooooooooooo
  ~~~~~~oooooooooooooooooo~~~~~~~ooooooo~~~~~~~ooooo......ooooooCC....
  ~~~~~~oooooooooooooooooo~~~~~~~ooooooo~~~~~~~oooooCC....oooooo......
  ~~~~~~oooooooooooooooooo~~~~~~~ooooooo~~~~~~~oooooC.....oooooo.....C
  ~~~~~~oooIooooooooIoooooI~~~~~~IoooooI~~~~~~Iooooo......oooooo....CC
  ~~~~~~oooooooooooooooooooooooooooooooooooooooooooo......oooooo....CC
  ~~~~~Ioooooooooooooooooooooooooooooooooooooooooooo....CCoooooo....CC
            G      G
";
