//! 동양. 안쪽부터 대숲, 옛 절터, 사신의 산. 북쪽과 남쪽이 다른 볼거리로 이어진다.

use crate::canvas::tile::*;
use crate::curve::Distance;
use crate::data::is_walkable;
use crate::frame::fixed_places;
use crate::land::{Land, Plot, blocker_on};
use crate::layout::{Realm, Rect, Yard, beside};
use crate::noise::patches;
use crate::picture::Picture;
use crate::wild::{shore, swell};

// 무작위 값마다 다른 시드. `patches`는 다음 번호까지 쓴다.
const BORDER: u32 = 1000;
const SOIL: u32 = 1010;
const SECTION: u32 = 1012;
const BANK: u32 = 1015;
const WEAR: u32 = 1020;
const ROADSIDE: u32 = 1022;
const GROVE: u32 = 1030;
const CAPE: u32 = 1033;
const RED: u32 = 1035;
const RIDGE: u32 = 1040;
const RIDGE_GAP: u32 = 1042;
const CLUMP: u32 = 1045;
const RIM: u32 = 1050;

/// 두 번째와 세 번째 띠가 시작하는 곳. `zones.json`과 같다.
const TEMPLE: i32 = 304;
const CRAGS: i32 = 352;

/// 안전지대의 나루로 드는 강과, 산의 못에서 대숲으로 내려오는 개울 둘. 끝은 땅 밖이다.
#[rustfmt::skip]
const RIVERS: [&[(i32, i32)]; 2] = [
    &[(308, 139), (296, 139), (286, 141), (274, 139), (262, 142), (248, 141)],
    &[(364, 136), (376, 136), (386, 138), (396, 136), (410, 137)],
];
#[rustfmt::skip]
const STREAMS: [&[(i32, i32)]; 2] = [
    &[(372, -92), (360, -95), (350, -98), (340, -95), (328, -99), (314, -97), (302, -92),
      (290, -89), (278, -93), (264, -89), (248, -90)],
    &[(378, 290), (364, 284), (352, 282), (342, 286), (328, 283), (312, 286), (300, 282),
      (288, 276), (274, 280), (262, 284), (248, 283)],
];

/// 못. 가운데와 반지름.
const PONDS: &[(i32, i32, f32)] = &[
    (372, -92, 6.0),
    (378, 290, 6.0),
    (274, 10, 6.5),
    (298, -28, 4.5),
    (274, 216, 5.0),
    (272, 338, 5.5),
    (310, 66, 4.5),
    (346, -52, 5.0),
    (346, 250, 5.0),
    (310, 334, 5.0),
    (386, -22, 5.0),
    (361, 176, 5.0),
    (386, 330, 4.5),
];

/// 숲이 더 우거지거나(양수) 트인(음수) 곳. 가운데, 반지름, 세기.
const THICKETS: &[(i32, i32, f32, f32)] = &[
    // 오솔길을 양옆에서 조이는 대숲
    (283, -100, 9.0, 0.8),
    (286, 32, 11.0, 0.9),
    (289, 158, 11.0, 0.9),
    (296, 246, 9.0, 0.8),
    (288, 336, 11.0, 0.9),
    (299, -116, 9.0, 0.7),
    (270, -78, 9.0, 0.7),
    (298, -76, 9.0, 0.6),
    (270, -32, 11.0, 0.7),
    (299, 324, 9.0, 0.6),
    // 절터의 매화밭과 숲
    (312, -106, 7.0, 0.6),
    (346, -76, 8.0, 0.6),
    (308, 4, 8.0, 0.6),
    (344, 286, 7.0, 0.6),
    // 싸울 빈터
    (303, 274, 9.0, -0.8),
    (298, 10, 9.0, -0.6),
    (274, 146, 9.0, -0.6),
    (320, 330, 9.0, -0.6),
];

/// 물을 건너는 자리. 네모 안에서 물에 걸린 줄과 그 위아래 한 줄에만 널을 놓는다.
#[rustfmt::skip]
const CROSSINGS: &[Rect] = &[
    Rect::new(269, 128, 273, 152), Rect::new(284, 128, 288, 152), Rect::new(298, 128, 302, 152),
    Rect::new(370, 128, 374, 146), Rect::new(380, 128, 384, 146),
    Rect::new(268, -100, 272, -80), Rect::new(280, -100, 284, -80), Rect::new(296, -104, 300, -80),
    Rect::new(322, -106, 326, -88), Rect::new(342, -106, 346, -86), Rect::new(357, -104, 361, -86),
    Rect::new(276, 270, 280, 290), Rect::new(294, 270, 298, 290), Rect::new(317, 276, 321, 294),
    Rect::new(337, 276, 341, 294), Rect::new(357, 274, 361, 292),
];

/// 가운데 맵에서 들어서는 첫 칸.
const GATE_FROM_CENTER: (i32, i32) = (256, 119);

/// 안전지대의 위아래 트임에서 절까지 곧게 난 참배길.
const AVENUES: [Rect; 2] = [Rect::new(333, 12, 338, 80), Rect::new(333, 157, 338, 197)];

#[rustfmt::skip]
const TRAILS: &[&[(i32, i32)]] = &[
    // 대숲 북쪽
    &[(283, 116), (280, 104), (287, 92), (286, 80), (282, 70)],
    &[(282, 59), (289, 46), (285, 32), (288, 18), (284, 4), (290, -10), (286, -24), (282, -36), (282, -46)],
    &[(282, -67), (288, -78), (281, -90), (284, -102), (279, -111)],
    // 대숲 남쪽
    &[(285, 123), (285, 134), (286, 148), (290, 158), (284, 168), (282, 173)],
    &[(282, 193), (288, 206), (290, 222), (285, 232), (296, 240), (297, 252), (286, 262), (278, 272), (278, 286), (283, 300)],
    &[(283, 319), (290, 330), (286, 344), (296, 354), (296, 366), (284, 376)],
    // 절터 북쪽과 남쪽
    &[(335, -28), (340, -40), (332, -52), (326, -66)],
    &[(326, -86), (323, -97), (327, -110)],
    &[(335, 227), (342, 238), (334, 248), (324, 253)],
    &[(324, 271), (318, 283), (322, 292), (328, 297)],
    &[(328, 313), (336, 324), (328, 338), (327, 349)],
    // 산 북쪽과 남쪽
    &[(381, 116), (384, 104), (376, 92), (372, 78), (380, 64), (374, 52), (371, 44)],
    &[(371, 20), (378, 8), (372, -6), (374, -20), (366, -34), (361, -50), (361, -66), (368, -78), (359, -90), (364, -103), (374, -107)],
    &[(364, -42), (375, -50)],
    &[(381, 123), (382, 137), (380, 152), (372, 166), (378, 182), (374, 196), (378, 205)],
    &[(376, 229), (368, 242), (376, 256), (366, 270), (359, 284), (362, 298), (372, 312), (366, 328), (374, 348)],
    // 띠와 띠 사이
    &[(290, -118), (302, -121), (315, -119)],
    &[(340, -119), (350, -121), (359, -119)],
    &[(295, -57), (306, -62), (313, -75)],
    &[(284, 4), (300, 2), (317, 0)],
    &[(354, 0), (362, 8), (371, 20)],
    &[(289, 64), (304, 60), (318, 64), (332, 60)],
    &[(339, 64), (352, 62), (366, 66), (376, 70)],
    &[(295, 183), (306, 186), (318, 188), (332, 188)],
    &[(339, 186), (352, 186), (366, 180), (376, 180)],
    &[(290, 206), (304, 211), (317, 212)],
    &[(354, 212), (360, 220), (366, 221)],
    &[(295, 310), (302, 306), (307, 305)],
    &[(347, 305), (356, 302), (362, 298)],
    &[(296, 366), (305, 364), (313, 360)],
    &[(325, 368), (334, 378), (350, 372), (359, 358)],
];

pub struct East {
    river: Distance,
    stream: Distance,
    trail: Distance,
}

impl East {
    pub fn new() -> Self {
        // 우주로 번지는 띠에서도 강이 끊기지 않게 조금 넓게 잰다.
        let area = Realm::East.area().grown(4);
        Self {
            river: Distance::within(area, &RIVERS),
            stream: Distance::within(area, &STREAMS),
            trail: Distance::within(area, TRAILS),
        }
    }

    /// 물가까지의 거리. 물이면 0 이하.
    fn shore(&self, x: i32, y: i32) -> f32 {
        let wave = patches(BANK, x, y, 7.0);
        // 나루에 가까울수록 넓어진다.
        let harbor = ((x - 292) as f32 / 12.0).clamp(0.0, 1.0) * f32::from(x < TEMPLE);
        let river = self.river.at(x, y) - 2.5 - 2.2 * harbor - 0.7 * wave;
        let stream = self.stream.at(x, y) - 1.5 - 0.5 * wave;
        let ponds = PONDS.iter().map(|&pond| shore(pond, x, y) - 1.6 * wave);
        ponds.fold(river.min(stream), f32::min)
    }

    fn flood(&self, plot: &mut Plot) {
        for (x, y) in plot.cells() {
            let shore = self.shore(x, y);
            if shore <= 0.0 {
                plot.set(x, y, WATER);
            } else if shore < 1.6 && band(x, y) != Band::Crags {
                plot.set(x, y, MOSS);
            }
        }
    }

    fn pave(&self, plot: &mut Plot) {
        for (x, y) in plot.cells() {
            let edge = 1.6 + 0.6 * patches(ROADSIDE, x, y, 5.0);
            // 사람이 드물어 군데군데 묻혔다.
            let buried = patches(WEAR, x, y, 6.0) > 0.45;
            if self.trail.at(x, y) < edge && !buried && plot.ground(x, y) != WATER {
                let stone = band(x, y) == Band::Temple;
                plot.set(x, y, if stone { PLAZA } else { DIRT });
            }
        }
        for (x, y) in AVENUES.into_iter().flat_map(Rect::cells) {
            if patches(WEAR, x, y, 6.0) < 0.3 {
                plot.set(x, y, PLAZA);
            }
        }
        for crossing in CROSSINGS {
            let wet = |y: &i32| (crossing.left..=crossing.right).any(|x| plot.tile(x, *y) == WATER);
            let first = (crossing.top..=crossing.bottom).find(wet);
            let last = (crossing.top..=crossing.bottom).rev().find(wet);
            if let (Some(top), Some(bottom)) = (first, last) {
                // 긴 쪽으로 건너는 다리로 그려지니, 물이 좁은 데서도 폭보다 짧지 않게 물가까지 놓는다.
                let planks = Rect::new(crossing.left, top - 1, crossing.right, bottom + 1);
                plot.fill(planks, BRIDGE);
            }
        }
    }

    /// 나무나 바위를 심지 않고 비워 두는 자리.
    fn is_clear(&self, x: i32, y: i32) -> bool {
        // 볼거리 둘레가 네모나게 잘려 보이지 않게 들쭉날쭉 비운다.
        let ragged = 5 + (2.4 * patches(ROADSIDE, x, y, 6.0)) as i32;
        SIGHTS
            .iter()
            .any(|sight| sight.rect.distance(x, y) < ragged)
            || self.trail.at(x, y) < 3.3
            || self.shore(x, y) < 1.8
            || AVENUES.iter().any(|avenue| avenue.distance(x, y) < 6)
            || CROSSINGS
                .iter()
                .any(|bridge| bridge.grown(2).contains(x, y))
    }

    fn plant_groves(&self, plot: &mut Plot) {
        for (x, y) in plot.cells() {
            if !plot.free(x, y) || self.is_clear(x, y) {
                continue;
            }
            // 양옆의 숲은 곶처럼 들쭉날쭉 나온다.
            let aside = (x - 264).min(393 - x) as f32;
            let cape = aside < 0.8 + 7.0 * patches(CAPE, x, y, 13.0);
            let wood = patches(GROVE, x, y, 12.0) + f32::from(cape) + swell(THICKETS, x, y);
            // 숲 둘레에만 서너 그루씩 떨어져 선다.
            let stray = wood > -0.1 && patches(CLUMP, x, y, 4.5) > 0.62;
            let red = patches(RED, x, y, 34.0);
            let (least, tree) = match (band(x, y), plot.ground(x, y)) {
                (Band::Bamboo, _) if red > 0.35 && !cape => (0.4, MAPLE),
                (Band::Bamboo, _) => (0.4, BAMBOO),
                (Band::Temple, TEMPLE_YARD) => (0.38, PLUM_TREE),
                (Band::Temple, _) if red > -0.2 => (0.3, MAPLE),
                (Band::Temple, _) => (0.3, BAMBOO),
                (Band::Crags, _) => (0.54, TREE),
            };
            if wood < least && !stray {
                continue;
            }
            if tree == TREE {
                plot.set(x, y, GRASS);
            }
            plot.set(x, y, tree);
        }
    }

    /// 산의 벼랑. 끊긴 데마다 넘어 다닌다.
    fn raise_ridges(&self, plot: &mut Plot) {
        for (x, y) in plot.cells() {
            if !plot.free(x, y) || self.is_clear(x, y) || band(x, y) != Band::Crags {
                continue;
            }
            let line = patches(RIDGE, x, y, 17.0).abs() < 0.13;
            if line && patches(RIDGE_GAP, x, y, 13.0) > -0.12 && plot.tile(x, y) != TREE {
                plot.set(x, y, ROCK);
            }
        }
    }

    /// 두꺼운 벼랑은 바위를 두르고 속에 소나무를 세운다.
    fn wood_ridges(&self, plot: &mut Plot, rim: &Mask) {
        let is_ridge =
            |x, y| rim.at(x, y) || plot.owns(x, y) && matches!(plot.tile(x, y), ROCK | TREE);
        let deep: Vec<_> = plot
            .cells()
            .filter(|&(x, y)| {
                let around = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
                plot.tile(x, y) == ROCK && around.iter().all(|&(x, y)| is_ridge(x, y))
            })
            .collect();
        for (x, y) in deep {
            plot.set(x, y, GRASS);
            plot.set(x, y, TREE);
        }
    }

    /// 샛길이 굽는 데마다 선 석등. 어디서나 하나쯤은 보여 길을 잃지 않는다.
    fn light_trails(&self, plot: &mut Plot) {
        for &(x, y) in TRAILS.iter().flat_map(|trail| &trail[1..trail.len() - 1]) {
            let sides = [(x + 3, y), (x - 3, y), (x, y - 3), (x, y + 3)];
            let roomy = |&(x, y): &(i32, i32)| {
                plot.free(x, y)
                    && self.trail.at(x, y) > 2.2
                    && Rect::around(x, y, 2)
                        .cells()
                        .all(|(x, y)| plot.owns(x, y) && is_walkable(plot.tile(x, y)))
            };
            if let Some((x, y)) = sides.into_iter().find(roomy) {
                plot.set(x, y, STONE_LANTERN);
            }
        }
    }

    /// 다섯 칸 폭으로 들어설 수 없는 구석은 메운다. 몰리면 빠져나올 길이 없는 자리다.
    /// 그러고도 세 칸 폭으로 닿지 않는 빈터는 통째로 숲이나 벼랑이 된다.
    fn close_nooks(&self, plot: &mut Plot, rim: &Mask) {
        let open = |plot: &Plot| Mask::of(|x, y| is_walkable(plot.tile(x, y)) && !rim.at(x, y));
        let roomy = open(plot).corners(5).squares(5);
        self.close(plot, |x, y| !roomy.at(x, y) && !self.is_clear(x, y));
        let reached = open(plot).corners(3).connected_to(GATE_FROM_CENTER);
        let reached = reached.squares(3);
        self.close(plot, |x, y| !reached.at(x, y));
    }

    fn close(&self, plot: &mut Plot, chosen: impl Fn(i32, i32) -> bool) {
        for (x, y) in plot.cells() {
            if plot.free(x, y) && is_walkable(plot.tile(x, y)) && chosen(x, y) {
                plot.set(x, y, self.blocker(x, y, plot.ground(x, y)));
            }
        }
    }

    /// 참배길 양옆의 석등과 나무. 북쪽은 매화, 남쪽은 단풍.
    fn line_avenues(&self, plot: &mut Plot) {
        for (avenue, tree) in AVENUES.into_iter().zip([PLUM_TREE, MAPLE]) {
            for (x, y) in avenue.grown(5).cells() {
                let (aside, along) = (avenue.distance(x, avenue.top), (y - avenue.top) % 7);
                let tile = match (aside, along) {
                    (2, 0) => STONE_LANTERN,
                    (4, 2 | 3) | (5, 3 | 4) => tree,
                    _ => continue,
                };
                let along_it = avenue.top <= y && y <= avenue.bottom;
                if along_it && plot.free(x, y) && self.trail.at(x, y) > 2.5 {
                    plot.set(x, y, tile);
                }
            }
        }
    }
}

/// 동양의 칸마다 예, 아니오. 땅 밖은 모두 아니오.
struct Mask(Vec<bool>);

impl Mask {
    const AREA: Rect = Realm::East.area();

    fn of(test: impl Fn(i32, i32) -> bool) -> Self {
        Self(Self::AREA.cells().map(|(x, y)| test(x, y)).collect())
    }

    fn at(&self, x: i32, y: i32) -> bool {
        Self::AREA.contains(x, y) && self.0[Self::AREA.index(x, y)]
    }

    /// 한 변이 `side`칸인 네모가 통째로 들어가는 왼쪽 위 칸.
    fn corners(&self, side: i32) -> Self {
        let square = |x, y| Rect::new(x, y, x + side - 1, y + side - 1);
        Self::of(|x, y| square(x, y).cells().all(|(x, y)| self.at(x, y)))
    }

    /// 왼쪽 위 칸이 여기 든 네모들이 덮는 칸.
    fn squares(&self, side: i32) -> Self {
        let square = |x, y| Rect::new(x - side + 1, y - side + 1, x, y);
        Self::of(|x, y| square(x, y).cells().any(|(x, y)| self.at(x, y)))
    }

    /// `start`에서 상하좌우로 이어진 칸.
    fn connected_to(&self, start: (i32, i32)) -> Self {
        let mut reached = Self::of(|_, _| false);
        let mut queue = vec![start];
        while let Some((x, y)) = queue.pop() {
            if self.at(x, y) && !std::mem::replace(&mut reached.0[Self::AREA.index(x, y)], true) {
                queue.extend(beside(x, y));
            }
        }
        reached
    }
}

/// 나중에 놓일 막는 띠. 심을 수 없는 칸 가운데 볼거리와 길의 둘레가 아닌 칸이다.
fn rim_of(plot: &Plot) -> Mask {
    let sights = SIGHTS.iter().map(|sight| sight.rect);
    let placed: Vec<Rect> = fixed_places().into_iter().chain(sights).collect();
    Mask::of(|x, y| !plot.free(x, y) && !placed.iter().any(|rect| rect.distance(x, y) <= 2))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Band {
    Bamboo,
    Temple,
    Crags,
}

/// 안쪽 띠의 땅이 바깥쪽으로만 번진다.
fn band(x: i32, y: i32) -> Band {
    let inward = x - ((patches(BORDER, x, y, 18.0) + 1.0) * 5.5) as i32;
    if inward < TEMPLE {
        Band::Bamboo
    } else if inward < CRAGS {
        Band::Temple
    } else {
        Band::Crags
    }
}

impl Land for East {
    fn soil(&self, x: i32, y: i32) -> u8 {
        let patch = patches(SOIL, x, y, 11.0) + 0.4 * patches(SECTION, x, y, 48.0);
        match band(x, y) {
            Band::Bamboo if patch > 0.0 => MOSS,
            Band::Bamboo => BAMBOO_LITTER,
            Band::Temple if patch > 0.08 => MOSS,
            Band::Temple => TEMPLE_YARD,
            Band::Crags if patch > 0.45 => MOSS,
            Band::Crags => BLUE_CRAG,
        }
    }

    fn plant(&self, plot: &mut Plot) {
        self.flood(plot);
        self.pave(plot);
        self.plant_groves(plot);
        self.raise_ridges(plot);
        let rim = rim_of(plot);
        self.close_nooks(plot, &rim);
        self.wood_ridges(plot, &rim);
        self.line_avenues(plot);
        self.light_trails(plot);
    }

    fn sights(&self) -> &[Picture] {
        SIGHTS
    }

    fn haven(&self, plot: &mut Plot, yard: &Yard) {
        plot.draw(&Picture::new(yard.rect.left, yard.rect.top, HAVEN));
    }

    fn rim(&self, x: i32, y: i32, _depth: i32) -> u8 {
        let lake = patches(RIM, x, y, 9.0) > 0.25;
        if lake || self.shore(x, y) <= 0.0 {
            return WATER;
        }
        match band(x, y) {
            Band::Bamboo => BAMBOO,
            Band::Temple => MAPLE,
            Band::Crags => TREE,
        }
    }

    fn road(&self, _x: i32, _y: i32) -> u8 {
        PLAZA
    }

    fn blocker(&self, x: i32, y: i32, ground: u8) -> u8 {
        match ground {
            MOSS if band(x, y) == Band::Temple => MAPLE,
            MOSS if band(x, y) == Band::Crags => TREE,
            TEMPLE_YARD => PLUM_TREE,
            _ => blocker_on(ground),
        }
    }

    fn legend(&self) -> &'static [(char, u8)] {
        &[
            ('.', MOSS),
            (',', BAMBOO_LITTER),
            ('o', TEMPLE_YARD),
            (':', BLUE_CRAG),
            ('B', BAMBOO),
            ('Q', PLUM_TREE),
            ('M', MAPLE),
            ('L', STONE_LANTERN),
            ('H', GIWA_HOUSE),
        ]
    }
}

/// 띠마다 북쪽부터.
const SIGHTS: &[Picture] = &[
    // 대숲
    Picture::new(270, -126, HERMITAGE),
    Picture::new(270, -66, BAMBOO_RING),
    Picture::new(276, 60, GUARDIAN),
    Picture::new(270, 174, HAMLET),
    Picture::new(269, 238, PAVILION),
    Picture::new(272, 302, CAIRNS),
    Picture::new(270, 358, DEEP_SHRINE),
    // 옛 절터
    Picture::new(306, -134, STONE_PAGODA),
    Picture::new(345, -134, STONE_PAGODA),
    Picture::new(316, -128, PLUM_HERMITAGE),
    Picture::new(314, -84, STUPAS),
    Picture::new(306, -46, HALL_SITE),
    Picture::new(318, -26, GREAT_TEMPLE),
    Picture::new(309, 20, HALL_SITE),
    Picture::new(343, 22, STONE_PAGODA),
    Picture::new(326, 44, GATE),
    Picture::new(318, 70, STONE_PAGODA),
    Picture::new(308, 160, HALL_SITE),
    Picture::new(344, 166, STONE_PAGODA),
    Picture::new(326, 176, GATE),
    Picture::new(318, 198, CLOISTER),
    Picture::new(307, 232, STONE_PAGODA),
    Picture::new(314, 254, PAGODA_SITE),
    Picture::new(338, 264, HALL_SITE),
    Picture::new(308, 298, TWIN_PONDS),
    Picture::new(343, 322, STONE_PAGODA),
    Picture::new(314, 350, MAPLE_TEMPLE),
    Picture::new(306, 374, HALL_SITE),
    // 사신의 산
    Picture::new(359, -131, TORTOISE),
    Picture::new(366, -64, MOUNTAIN_SHRINE),
    Picture::new(358, 22, TIGER),
    Picture::new(380, 84, BEACON),
    Picture::new(380, 162, BEACON),
    Picture::new(364, 206, DRAGON),
    Picture::new(376, 312, BEACON),
    Picture::new(360, 350, PHOENIX),
];

/// 나루터. 왼쪽 아래가 나루이고 강이 다리 밑을 지나 동쪽 담으로 빠진다.
const HAVEN: &str = "
WWWWWWWWWWWWWWWWWWWWWWWWWWWWWPPPPPPWWWWWWWWWWWWWWWWWWWWWWWWWWWWW
WWWWWWWWWWWWWWWWWWWWWWWWWWWWWPPPPPPWWWWWWWWWWWWWWWWWWWWWWWWWWWWW
WWBBBBBBBBBBBBBBB............PPPPPP.............MMMMMMMMMMMMMMWW
WWBBBBBBBBBBBBBBB............PPPPPP.............MMMMMMMMMMMMMMWW
WWBBBBBBBBBBBBBBBHHHHHHHHH.ooPPPPPPoo.HHHHHHHHHMMMMMMMMMMMMMMMWW
WWB..HHHHHHHBBBMMHHHHHHHHH.ooPPPPPPoo.HHHHHHHHH..MM..HHHHHHHMMWW
WWB..HHHHHHHBBBMMHHHHHHHHH.oLPPPPPPLo.HHHHHHHHH..M...HHHHHHHMMWW
WWB..HHHHHHHBBBMMHHHHHHHHH.ooPPPPPPoo.HHHHHHHHH......HHHHHHHMMWW
WWB..HHHHHHH..BBMHHHHHHHHH.ooPPPPPPoo.HHHHHHHHH......HHHHHHHMMWW
WW....oooooo....Mooooooooo.ooPPPPPPoo.oooooooo.......oooo....MWW
WW....oooooo....QooooooooooooPPPPPPooooooooooooQ....ooooo....MWW
WW..QoooooooQ...ooooooooooooQPPPPPPQoooooooooooo...oQoooo....MWW
WW..oooooooooo.ooooooooooooooPPPPPPoooooooooooooo.oooooooo....WW
WW..oooooooooooooooooooooooooPPPPPPooooooooooooooooooooooo....WW
WW..ooooooooooooooooooooooooLPPPPPPLoooooooooooooooooooooooo..WW
WW..oooooooooooooooooooooooooPPPPPPooooooooooooooooooooooooo..WW
WW..ooPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPoo..WW
WW..ooPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPoo..WW
WW..PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP..WW
WW..PPPoooooooooooooooooooooLPPPPPPLoooooooooooooooooooooPPP..WW
WW..PPPoHHHHHHHoooHHHHHHHHHooPPPPPPooHHHHHHHHHoooHHHHHHHoPPP..WW
WW..PPPoHHHHHHHoooHHHHHHHHHooPPPPPPooHHHHHHHHHRooHHHHHHHoPPP..WW
WWB.PPPoHHHHHHHoooHHHHHHHHHooPPPPPPooHHHHHHHHHRooHHHHHHHoPPP..WW
WWB.PPPoHHHHHHHoooHHHHHHHHHooPPPPPPooHHHHHHHHHRRQHHHHHHHoPPP..WW
WWB.PPPoo.....ooooHHHHHHHHHooPPPPPPooHHHHHHHHHoDDoo.....oPPP..WW
WWB.PPP.........oooooooooooooPPPPPPoooooooooooDDD........PPP..WW
WWB.PPP..........ooooooooooooPPPPPPoooooooooooDDD........PPP.MWW
WWB.PPP.........QooooooooooooPPPPPPoooooooooooQ.......MMMPPP.MWW
WWB.PPP..MMM.....oooooosooPPPPPPPPPPPPoomoooooo........M.PPP.MWW
WW..PPP..MMMM.....ooooooPPoPPPPPPPPPPPPPoooooo...........PPP..WW
WW..PPP...MM.....QooooPPPPPPPPPPPPPPPPPPPPoooooQ...M.....PPP..WW
WW..PPP..........ooooPPPPPPooPPPPPPooPPPPPPoooo.....M...MPPP..WW
WW..PPP..........oooLPPPPooooPPPPPPooooPPPPLoooo........MPPP..WW
WW..PPP.........oooPPPPPoooPPPPPPPPPPoooPPPPPoooo........PPP..WW
WW..PPPoo...L.oooooPPPPoooPPPPPPPPPPPPoooPPPPooooooL....oPPP..WW
WWo.PPPoooooooooooPPPPoooPPPPPPPPPPPPPPoooPPPPoooooooooooPPP.oWW
PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP
PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP
PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP
PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP
PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP
PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP
WW..PPPoHHHHHHHoooPPPPoooPPPPPPPPPPPPPPoooPPPPooHHHHHHHooPPP..WW
WW..PPPoHHHHHHHooooPPPPoooPPPPPPPPPPPPoooPPPPoooHHHHHHHooPPP..WW
WW..PPPoHHHHHHHooooPPPPPoooPPPPPPPPPPoooPPPPP.ooHHHHHHHooPPP..WW
WW..PPPoHHHHHHHoooooLPPPPooooPPPPPPooooPPPPL...oHHHHHHHooPPP..WW
WW..PPPooooooooooooooPPPPPPooPPPPPPooPPPPPP.....oooooooooPPP..WW
WW..PPPoooooooooooooooPPPPPPPPPPPPPPPPPPPP.....ooooooooooPPP..WW
WW.PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP.WW
WW.PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP.WW
WW.PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP.WW
WW..oowbbbwLwwbbbwLoobbboooooPPPPPPooLooooooLoooQooPPPPooQoo..WW
WW..wwwbbbwwwwbbbwwwwbbbooLoobbbbbbooQooooooQoooQoobbbbooQoo..WW
wwwwwwwbbbwwwwbbbwwwwbbbwwwwwbbbbbbwwwwwwwwwwwwwwwwbbbbwwwwwwwww
wwwwwwwbbbwwwwbbbwwwwbbbwwwwwbbbbbbwwwwwwwwwwwwwwwwbbbbwwwwwwwww
wwwwwwwbbbwwwwbbbwwwwbbbwwwwwbbbbbbwwwwwwwwwwwwwwwwbbbbwwwwwwwww
wwwwwwwbbbwwwwbbbwwwwbbbwwwwwbbbbbbwwwwwwwwwwwwwwwwbbbbwwwwwwwww
wwwwwwwbbbwwwwbbbwwwwbbbwwwwwbbbbbbwwwwwwwwwwwwwwwwbbbbwwwwwwwww
wwwwwwwbbbwwwwbbbwwwwwwwwwooLbbbbbbLooooooooooooooobbbbooooo..WW
wwwwwwwwwwwwwwbbbwwwwwwwwooooPPPPPPooooooooooooooooPPPPoooo...WW
wwwwwwwwwwwwwwbbbwwwwwwwwooooPPPPPPooooooooooooooooPPPPoo.....WW
wwwwwwwwwwwwwwbbbwwwwwwwwooooPPPPPPooHHHHHHH.....ooPPPPo......WW
wwwwwwwwwwwwwwwwwwwwHHHHHHHooPPPPPPooHHHHHHH.......PPPPo.....MWW
WWwwwwwwwwwwwwwwwwwwHHHHHHHooPPPPPPooHHHHHHH..MM...PPPP.....MMWW
WW..wwwwwwwwwwwwwwwwHHHHHHHooPPPPPPooHHHHHHH...M...PPPPo.....MWW
WW..oowwwwwwwwwwwwwwHHHHHHHooPPPPPPoooooo.......M..PPPPo......WW
WW..oooooowwwwwoooooooooooooLPPPPPPLoooooo.........PPPPoo.....WW
WW..ooooooooooooooooooooooo..PPPPPP..ooooooo.....ooPPPPoooo...WW
WW..oPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP.WW
WW...PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP.WW
WW.......oooooooooooo.......oPPPPPPo.......oooooooooo.........WW
WWB.......ooooooooo..........PPPPPP.........ooooooooo........MWW
WWBB.....................MM..PPPPPP...MM....................MMWW
WWBBBB..................MMMMMPPPPPPMMMMMM.................MMMMWW
WWWWWWWWWWWWWWWWWWWWWWWWWWWWWPPPPPPWWWWWWWWWWWWWWWWWWWWWWWWWWWWW
WWWWWWWWWWWWWWWWWWWWWWWWWWWWWPPPPPPWWWWWWWWWWWWWWWWWWWWWWWWWWWWW";

/// 대숲 깊은 곳의 암자와 샘.
const HERMITAGE: &str = "
  BBBB   BBBBBBBB
 BBBBBBBBBBBBBBBBB
 BBB..HHHHHH..BBBBB
BBB...HHHHHH..BwwBB
BB....HHHHHH..wwwwB
 .....,DDDD,..wwwww
 ..L.,,DDDD,..wwwww
....,,,DDDD,,Lwwww
,,,,,,,,DDD,,,,...,,
 ,,,,,,,DDD,,,,,,,,,
 .,,,,,,,DDD,,,,,,,
 BB..,,,,DDD,,,,.BB
BBBB...,,,DD,,..BBBB
 BB     ,,DD,    BB";

/// 대나무가 둥글게 두른 빈터와 석탑 둘.
const BAMBOO_RING: &str = "
     BBBBB ,,, BBBBB
  BBBBBBBB,,,,,BBBBBBBB
 BBBBBBB,,,,,,,,,BBBBBBB
BBBBBB,,,,,,,,,,,,,BBBBBB
BBBB,,,,,,,...,,,,,,,BBBB
BBB,,,,,,.......,,,,,,BBB
BB,,,,,,.........,,,,,,BB
 ,,,,,,...ooooo...,,,,,,
,,,,,,..LoooAoooL..,,,,,,
,,,,,,..LooAAAooL..,,,,,,
,,,,,,..LoooAoooL..,,,,,,
 ,,,,,,...ooooo...,,,,,,
BB,,,,,,.........,,,,,,BB
BBB,,,,,,.......,,,,,,BBB
BBBB,,,,,,,...,,,,,,,BBBB
BBBBBB,,,,,,,,,,,,,BBBBBB
 BBBBBBB,,,,,,,,,BBBBBBB
  BBBBBBBB,,,,,BBBBBBBB
     BBBBB ,,, BBBBB";

/// 돌을 두른 당산나무.
const GUARDIAN: &str = "
   RR    RR
 RR..,,,,..RR
 R..,,TT,,..R
 ..,,TTTT,,..
 ..,,TTTT,,..
 ..,,,TT,,,..
 R..,,oo,,..R
 RR..Looo..RR
   RR oo RR";

/// 대숲 마을과 묵은 밭.
const HAMLET: &str = "
    BBBB            BBB
  BBBBBBB   ,,    BBBBBB
 BBB       ,,,,     BBBB
 B HHHHHH ,,,,,, HHHHH BB
   HHHHHH ,,,,,, HHHHH  B
   HHHHHH ,,,,,, HHHHH
   ,DDDD,,,,,,,,,,DDD,,
  ,,,DDDDD,,,,,DDDDD,,,,
 ,,,,,,DDDDDDDDDDD,,,,,,
 ,,,,,,,,DDDDDDD,,,,,,,
   ,,,,,,,DDDD,,,,,,
 HHHHHH ,,,DDDD,,, DDDDDD
 HHHHHH ,,,,DDD,,, DDDDDD
 HHHHHH,,,,,DDD,,, DDDDDD
 ,DDD,,,,,,DDDD,,, DDDDDD
B,,,,,,,,,,DDD,,,, DDDDDD
BB   ,,,,, DDDD ,,     B
BBB        DDDD       BBB";

/// 못 가운데 정자.
const PAVILION: &str = "
     ...wwwwwwww..
   ..wwwwwwwwwwwww..
  .wwwwwwwwwwwwwwwww.
 .wwwwwwwwwwwwwwwwwww.
 .wwwwwHHHHHHHwwwwwww.
..wwwwwHHHHHHHwwwwwww..
,.wwwwwHHHHHHHwwwwwww.,,
,,bbbbb........bbbbbb,,,
,,bbbbb..ooo...bbbbbb,,,
,,bbbbb..ooo...bbbbbb,,,
,.wwwww........wwwwww.,,
..wwwwww..L..wwwwwwww..
 .wwwwwwwwwwwwwwwwww..
  ..wwwwwwwwwwwwwww..
    ...wwwwwwwww...
        ......";

/// 길손이 쌓은 돌무더기와 네 석등.
const CAIRNS: &str = "
     ....       ....
  ...RRR..,,,,...RR...
 ....RRR..,,,,,..RR.....
 ....B...,,,,,,,..B...
  ..RR...,,,,,,,..RRR..
 ...RR..,,,,,,,,..RRR...
 ,,,,,,,,,L,,,L,,,,,,,,
,,,,,,,,,,,,,,,,,,,,,,,
,,,,,,,,,,,,,,,,,,,,,,,
 ,,,,,,,,,L,,,L,,,,,,,,
  ......,,,,,,,,,......
 ..RRR...,,,,,,,...RR..
 ..RRR...,,,,,,....RR..
 ....B....,,,,.........
  ...RR...,,,,..RRR...
    ....  ,,,   ...";

/// 남쪽 대숲의 사당.
const DEEP_SHRINE: &str = "
    BBBBBB   BBBBBBB
  BBBBBBBBBBBBBBBBBBB
 BBBBBBBBHHHHHBBBBBBBB
 BBBBBBBBHHHHHBBBBBBBB
BBBB...LBHHHHHBL...BBBB
BBB.....ooooooo.....BBB
BB....,,,ooooo,,,....BB
 ....,,,,oPPPo,,,,....
....,,,,,oPPPo,,,,,....
....,,,,LoPPPoL,,,,....
 ....,,,,oPPPo,,,,....
BB....,,,oPPPo,,,....BB
BBB.....,oPPPo,.....BBB
BBBB...  oPPPo   ..BBBB
 BBB     ooooo    BBBB";

/// 석등을 쌓은 석탑.
const STONE_PAGODA: &str = "
  ooooo
 ooPLPoo
ooPPLPPoo
ooPPLPPoR
 ooPPPooR
  oooRo";

/// 매화 암자.
const PLUM_HERMITAGE: &str = "
      QQ         QQQ
    QQQQQ  ..  QQQQQQ
   QQQQQ .....  QQQQ
  QQQoo HHHHHHHHH oQQQ
 QQQooo HHHHHHHHH ooQQ
  QQooo HHHHHHHHH oooQQ
   oooo HHHHHHHHH oooo
  ooooooooPPPooooooooo
 ooooooooPPPoooooooooo
ooooLoooooPPPoooLooooooo
oooooooooPPPPoooooooooo
 oooooooooPPPoooooooo
 QQoooooooPPPooooooQQ
QQQQoooooPPPooooooQQQQ
 QQQQooooPPPooooQQQQQ
  QQQ ooooPPPoo  QQQ
       ooPPPoo";

/// 스님들의 부도밭.
const STUPAS: &str = "
   WWWWWWWW    WWWWWWW
 WWWBBBB..oo ooo..MMMWWW
WWBBMM....oPPo....MMMMWW
W....L..L.oPPo.L..L....W
W.........oPPo.........W
  ........oPPo.........
  ...L..L.oPPo.L..L....
  ........oPPo.........
 oooooooooPPPPooooooooo
 ooPPPPPPPPPPPPPPPPPooo
 oooooooooPPPPooooooooo
  ........oPPo.........
  ...L..L.oPPo.L..L....
  ........oPPo.........
W.........oPPo.........W
WWM..L..L.oPPo.L..L..BWW
 WWWMM....oPPo....BBWWW
   WWWWW   oo   WWWWW";

/// 절집 터.
const HALL_SITE: &str = "
 WWWW WWW  WWW
WWoooooDDooooW
W.oPPPPPPPPo.
  ooPPPDDPPPoW
W.oPPPPPDPPooW
WooPPPPPPPPo
 oooRRooooooW
 WWW  oooo WWW
      oooo";

/// 큰 절터. 대웅전은 오른쪽이 무너졌고 마당에 쌍탑이 섰다.
const GREAT_TEMPLE: &str = "
WWWW WWWWWWWWWooPPPPooWWWWWWWWW WWWW
W.ooooooooooooooPPPPoooooooooooooooW
o.oooooooooooooPPPPPPooooooooooooo.W
 ooWWWW WWWWoooPPPPPPoooWWWW WWWWoo
 ooWDDDDDDDWoooPPPPPPoooWDDDDDDDWoo
 oooDPPPPPDDoooPPPPPPoooDDPPPPPDooo
 oooDPPPPPPDoooPPPPPPoooDPPPPPPDooo
 ooWDDPPPDD.oooPPPPPPooo.DDPPPDDWoo
 ooWWoooooWWoooPPPPPPoooWWoooooWWooo
 .oooooooooooooPPPPPPooooooooooooo.o
W.ooooooooPPPPPPPPPPPPPPPPoooooooo.W
W.oooooooPPPPPPPPPPPPPPPPPPooooooo.W
WooooooHHHHHHHHHHHHHHHHWWWWWWooooooW
WooooooHHHHHHHHHHHHHHHHWRDDoWooooooW
 oooooPHHHHHHHHHHHHHHHHQRDDDWPooooo
 oooooPHHHHHHHHHHHHHHHHRoDDoQPooooo
 oooooPHHHHHHHHHHHHHHHHoDDooWPooooo
 oooooPHHHHHHHHHHHHHHHHooRoooPooooo
WoooooPPPPPPPPPPPPPPPPPPPPPPPPoooooW
WoooooPPPPPPPPPPPPPPPPPPPPPPPPoooooW
WooooLoooooooooPPPPPPoooooooooLooooW
W.oooooooooooooPPPPPPooooooooooooo.W
W..ooooooooooooPPPPPPoooooooooooo..W
W..oWWPPPWWooooPPPPPPooooWWPPPWWo..W
W..oWPPPPPWoooLPPPPPPLoooWPPPPPWo..W
W.ooPPPLPPPooooPPPPPPooooPPPPPPPoo.W
 oooPPPLPPPooooPPPPPPooooPPPLPPPooo
 oooPPPLPPPooooPPPPPPooooPPPPPPPooo
 oooWPPPPPWooooPPPPPPooooWPPPPPWooo
 oooWWPPPWWoooLPPPPPPLoooWWPPPWRooo
 ooooooooooooooPPPPPPoooooooooQRooo
W.oooooooooooooPPPPPPoooooooooRooo.W
W..ooooooooooooPPPPPPoooooooooooo..W
W...oooooooooooPPPPPPooooooooooo...W
WW...oooooooooLPPPPPPLooooooooo...WW
 WW...oooooWWQoPPPPPPoQWWooooo...WW
  WWWWWW WWWWWooPPPPooWWWWW WWWWWW
     WW   WWWWooPPPPooWWWW   WW";

/// 참배길의 문. 가운데 여덟 칸으로 지나간다.
const GATE: &str = "
   ....oooooo....
HHHHHHooooooooHHHHHH
HHHHHHoPPPPPPoHHHHHH
HHHHHHoPPPPPPoHHHHHH
.ooooooPPPPPPoooooo.
....oooPPPPPPooo....
 L....ooPPPPoo....L";

/// 무너진 회랑과 네모난 못.
const CLOISTER: &str = "
HHHHHHHHHHHH  oPPPPPPo   WWWWWW WWWW
HHHHHHHHHHHH oooPPPPooo WWooooooooWW
HHHHHHHHHHHH  ooPPPPoo   ooDDooooooW
HHHoooooooooooooooPPoooooooDDDooooo
HHH.......oooooooooooooooooooooRoooW
HHH....Q...oooooooooooooo......RRooW
HHH..QQQ...oooooooooooooo...QQM..ooW
HHH..QQ...oooooooooooooooo..QQQ..oo
ooo......ooLooooooooooooLoo.......oW
ooo.....ooooooPPPPPPPPoooooo.......
oooo...ooooPPPwwwwwwwwPPPoooo...ooo
oooooooooooPPwwwwwwwwwwPPoooooooooo
ooooooooooPPwwwwwwwwwwwwPPooooooooo
PPPPPPPPPPPPwwwwwwwwwwwwPPPPPPPPPPPP
PPPPPPPPPPPPwwwwwwwwwwwwPPPPPPPPPPPP
ooooooooooPPwwwwwwwwwwwwPPooooooooo
oooooooooooPPwwwwwwwwwwPPoooooooooo
oooo...ooooPPPwwwwwwwwPPPoooo...ooo
 oo.....ooooooPPPPPPPPoooooo.....ooo
Woo......ooLooooooooooooLoo......HHH
 oo..QQ...oooooooooooooooo...QQ..HHH
Wooo.QQQ...oooooooooooooo...QQQ..HHH
WWRoo......oooooooooooooo........HHH
 WRRooooo.ooooooooooooooooooo....HHH
  oooDDoooooooooooPPoooooooooooooHHH
WoooDDDDooo   ooPPPPoo  HHHHHHHHHHHH
WWWooooo WWW oooPPPPooo HHHHHHHHHHHH
  WWWW  WWW   oPPPPPPo  HHHHHHHHHHHH";

/// 오층석탑.
const PAGODA_SITE: &str = "
  ooooooooooooooo
 oWWWoooPPPoooWWWo
ooWooooPPPPPooooWoo
ooWoPPPPPPPPPPPoWoo
ooooPPPPPPPPPPPoooo
ooooPPWWoooWWPPoooo
oooPPPWooLoooPPPooo
ooPPPPoocLcooPPPPoo
ooPPPPooALAooPPPPoo
ooPPPPooALAooPPPPoo
oooPPPWooooooPPPooo
ooooPPWWoooWWPPoooo
ooooPPPPPPPPPPPoooo
ooWoPPPPPPPPPPPoooo
ooWooooPPPPPooooRoo
 oWWWoooPPPoooWRRo
  ooooooooooooooo";

/// 널다리가 놓인 쌍못.
const TWIN_PONDS: &str = "
     ....wwwwww   ooPPoo    wwwww
   ..wwwwwwwwwww.  oPPo  .wwwwwwwww
  .wwwwwwwwwwwwww. oPPo .wwwwwwwwwwww
 ..wwwwwwwwwwwwww.ooPPoo.wwwwwwwwwwww.
 .wwwwwwwwwwwwwww.oLPPLo.wwwwwwwwwwww.
 .wwwwwwwwwwwwwww.ooPPoo.wwwwwwwwwwww.
 .bbbbbb.M..bbbbbooPPPPoobbbbbbbbbbbb.
 .bbbbbb....bbbbbooPPPPoobbbbbbbbbbbb.
 .bbbbbb....bbbbbooPPPPoobbbbbbbbbbbb.
 .wwwwwww..wwwwww.ooPPoo.wwwwwwwwwwww.
 .wwwwwwwwwwwwwww.oLPPLo.wwwwwwwwwwww.
  ..wwwwwwwwwwww..ooPPoo..wwwwwwwwww.
   ..wwwwwwwwww..  oPPo  ..wwwwwwww..
     ...wwwww..    oPPo    ..www...
         ...      ooPPoo      ..";

/// 단풍 절.
const MAPLE_TEMPLE: &str = "
    MMM            MMMM
  MMMMM..        ..MMMMMM
 MMMMM....MMMMM.....MMMMM
 MMMM....MMMMMMM....MMMMMM
  MM...HHHHHHHHWWWWM..MMM
 .....oHHHHHHHHQQQWM....M
 M....oHHHHHHHHQQQW.....M.
MM....oHHHHHHHHooRR.....M
MMM...oooPPPooooooWW...MMM
MM.....ooPPPooooooQo...MMMM
 ......LoPPPooooooL....MMM
  .....ooPPPoooooo.....M
  M.....ooPPPPoooo......
 MMM.....ooPPPPoo.....M
 MMMM.....ooPPPo.....MMMM
MMMMM..M...oPPPo..M..MMMMM
 MMM..MMM..oPPo..MMM..MMM
  M...MM....PPo...MM...M";

/// 북쪽 현무의 제단. 못에 둘러싸인 거북 등딱지.
const TORTOISE: &str = "
             bbbbb
            wbbbbbw
         wwwwbbbbbwwww
      LwwwwwwbbbbbwwwwwwL
     wwwwwwPPbbbbbPPwwwwww
    wwwwPPPPAAAAAAAPPPPwwww
   wwwPPPAAPAAAAAAAPAAPPPwww
   wwPPPAAAAPAAAAAPAAAAPPPww
  wwwPPAAAAAALPPPLAAAAAAPPwww
  wwPPPAAAAAPAAAAAPAAAAAPPPww
bbbbbbPPAAAPAAAAAAAPAAAPPbbbbbb
bbbbbbAAPPPAAAAcAAAAPPPAAbbbbbb
bbbbbbAAAAPAAAcccAAAPAAAAbbbbbb
bbbbbbAAPPPAAAAcAAAAPPPAAbbbbbb
bbbbbbPPAAAPAAAAAAAPAAAPPbbbbbb
  wwPPPAAAAAPAAAAAPAAAAAPPPww
  wwwPPAAAAAALPPPLAAAAAAPPwww
   wwPPPAAAAPAAAAAPAAAAPPPww
   wwwPPPAAPAAAAAAAPAAPPPwww
    wwwwPPPPAAAAAAAPPPPwwww
     wwwwwwPPbbbbbPPwwwwww
      LwwwwwwbbbbbwwwwwwL
         wwwwbbbbbwwww
            wbbbbbw
             bbbbb";

/// 벼랑 밑의 산신각.
const MOUNTAIN_SHRINE: &str = "
    RRRR      RRR
  RRRTTRRRRRRRTTRRR
 RRTTTTTTTTTTTTTTTRR
 RTTTTTTTTTTTTTTTTRR
RRTTTTHHHHHHHTTTTTR
RTTT..HHHHHHH..TTTR
 ..L..HHHHHHH..L.
  ....oooPPoo....
   :oooooPPooo::
  ::oLoooPPooLo::
   :::oooPPoo:::
     :::oPP:::";

/// 안쪽 백호의 제단. 흰 마당의 줄무늬.
const TIGER: &str = "
     WWWRoooooooooRWWW
   WWWoooooooooooooooWWW
  WWooooAAoooooooAAooooWW
 WWoooAAAAAoooooAAAAAoooWW
 WoooooooAAAoooAAAoooooooW
 oooooooooooAoAooooooooooo
 oooAAAAoooooooooooAAAAooo
oooAAAAAAAoooooooAAAAAAAooo
ooooooooAAAAoooAAAAoooooooo
oooooooooooAAoAAooooooooooo
oooLoooooooooooooooooooLooo
oooooooooooAAoAAooooooooooo
ooooooooAAAAoooAAAAoooooooo
oooAAAAAAAoooooooAAAAAAAooo
 oooAAAAoooooooooooAAAAooo
 oooooooooooAoAooooooooooo
 WoooooooAAAoooAAAoooooooW
 WWoooAAAAAoooooAAAAAoooWW
  WWooooAAoooooooAAooooWW
   WWWoooooooooooooooWWW
     WWWRoooooooooRWWW";

/// 봉수대.
const BEACON: &str = "
  :WW   WW
 :WWoooooWW:
:WWoAAAAooWW
 oooAAAAAooo
 oooARRAAooo
 oooARRAAooo
:WWooAAAooWW
 :WWoooooWW:
   W ooo R";

/// 바깥 청룡의 제단. 태극 모양으로 물이 감아 돈다.
const DRAGON: &str = "
B         ,,,,,,,        BB
BBB    ,,,,,,,,,,,,,    BBB
 BB  ,,,,,,,,,,,,,,,,,  BB
    ,,,,,,,,,,,,,,,,,,,
   ,,bbbb,,,,,,,,,,,,,,,
  ,wwbbbbww,,,,,,,,,,,,,,
  wwwbbbbwww,,,,,,,,,,,,,
 wwwwbbbb.wwww,,,,,,,,,,,,
 wwww......www,,,,ooo,,,,,
www..Looo...www,,oAAAo,,,,,
ww..oAAAo..bbbbbboAcAo,,,ww
ww..oAcAo..bbbbbboAAAo,,,ww
ww..oAAAo..bbbbbb,oooL,,,ww
.....ooo...bbbbbb,,,,,,,www
 ............www,,,,,,,,ww
 ............wwww,bbbb,www
  .............wwwbbbbwww
  ..............wwbbbbww.
   ...............bbbb..
    ...................
 BB  .................  BB
BBB    .............    BBB
BB        .......         B";

/// 남쪽 주작의 제단. 단풍 날개를 폈다.
const PHOENIX: &str = "
 M          ..o..          M
 MM        ..ooo..        MM
MMM.      ..ooooo..      .MMM
MMMM.    ..oooAooo..    .MMMM
 MMMM.  ..oooAAAooo..  .MMMM
.MMMMM...oooAAAAAooo...MMMMM.
..MMMMM.oooAAAAAAAooo.MMMMM..
 ..MMM.ooLAAAAAAAAALoo.MMM..
  ....ooooAAAAAAAAAoooo....
M..oooooooAAAAAAAAAooooooo..M
MM.ooooooooAAAAAAAoooooooo.MM
MMM..oooooooAAAAAooooooo..MMM
MMMM...ooooooAAAoooooo...MMMM
.MMMM....oooooAooooo....MMMM.
..MMM.....ooooooooo.....MMM..
 ....MMM..ooooooooo..MMM....
     MMM..oLoooooLo..MMM
    MMMM..ooooooooo..MMMM
    MMMM...ooooooo...MMMM
    MMMMMM..ooooo..MMMMMM
        MMM..ooo..MMM
       MMMM..ooo..MMMM
       MMM...ooo...MMM";
