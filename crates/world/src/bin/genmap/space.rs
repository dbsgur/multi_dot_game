//! 우주. 별가루 벌판, 일그러진 땅, 잠든 도시가 네 땅을 겹겹이 두른다.
//! 네 줄기 허공이 소용돌이치며 세 겹을 가로지르고, 회색 돌길이 문과 볼거리를 잇는다.

use crate::canvas::tile::*;
use crate::curve::Distance;
use crate::frame::fixed_places;
use crate::land::{Land, Plot};
use crate::layout::{INNER, ROADS, Rect, WORLD, distance};
use crate::noise::{chance, patches};
use crate::picture::Picture;
use crate::places::TOWN;

// 무작위 값마다 다른 시드. `patches`는 다음 번호까지 쓴다.
const BORDER: u32 = 5000;
const SOIL: u32 = 5010;
const STREAM: u32 = 5020;
const FORD: u32 = 5030;
const LAKES: u32 = 5040;
const BEND: u32 = 5050;
const RIFTS: u32 = 5060;
const RIFT_GAPS: u32 = 5070;
const SITES: u32 = 5080;
const CANALS: u32 = 5090;
const ROADSIDE: u32 = 5100;
const WEAR: u32 = 5110;
const LAMPS: u32 = 5120;
const CRATERS: u32 = 5130;
const SCRAPS: u32 = 5140;
const VEINS: u32 = 5150;
const CRAWL: u32 = 5160;
const TOWERS: u32 = 5170;
const CARPETS: u32 = 5180;
const STREETS: u32 = 5190;
const COLUMNS: u32 = 5200;
const ROOMS: u32 = 5210;
const AVENUES: u32 = 5220;
const CRUMBS: u32 = 5230;
const COAST: u32 = 5240;

/// 네 땅의 끝에서 앞의 두 겹이 끝나는 곳까지의 거리. `zones.json`과 같다.
const STARDUST_END: i32 = 70;
const WARPED_END: i32 = 140;

/// 허공의 가장 좁은 폭. 몬스터는 여섯 칸까지 쏘므로 건너편에서 맞기만 하는 일이 없다.
const VOID_WIDTH: u16 = 7;
/// 허공과 허공 사이에 남기는 땅의 가장 좁은 폭.
const LAND_WIDTH: u16 = 5;
/// 길과 볼거리 둘레에는 이만큼 허공을 두지 않는다.
const ROAD_SIDE: f32 = 4.0;
const SIGHT_SIDE: i32 = 4;

/// 세 겹을 가로지르는 허공의 줄기. 네 땅의 모서리에서 시계 방향으로 감기며 맵 끝까지 간다.
#[rustfmt::skip]
const STREAMS: &[&[(i32, i32)]] = &[
    &[(-70, -166), (-20, -196), (50, -212), (140, -222), (235, -224), (330, -262), (420, -276), (500, -262), (560, -210), (585, -140), (640, -110), (703, -120)],
    &[(424, -60), (452, 10), (470, 80), (468, 160), (492, 230), (540, 300), (560, 380), (545, 460), (500, 540), (450, 590), (420, 607)],
    &[(330, 424), (250, 452), (160, 462), (60, 474), (-40, 470), (-130, 478), (-220, 520), (-290, 500), (-330, 430), (-340, 350), (-400, 270), (-448, 250)],
    &[(-170, 330), (-200, 250), (-206, 160), (-222, 60), (-270, -30), (-300, -110), (-300, -190), (-270, -270), (-190, -300), (-110, -290), (-40, -352)],
    &[(560, -20), (560, 60), (575, 160), (640, 210), (670, 280), (660, 400), (680, 480), (703, 500)],
    &[(-300, 230), (-310, 150), (-300, 60), (-340, 0), (-410, -20), (-448, -60)],
];

/// 문에서 볼거리로, 볼거리에서 다음 볼거리로 가는 길.
#[rustfmt::skip]
const PATHS: &[&[(i32, i32)]] = &[
    // 네 문 앞
    &[(102, -156), (102, -161)],
    &[(113, 411), (113, 416)],
    &[(411, 119), (416, 119)],
    &[(-156, 134), (-161, 134)],
    // 별가루 벌판을 한 바퀴. 네 문을 모두 지난다.
    &[(102, -161), (60, -165), (10, -178), (-50, -170), (-100, -184), (-150, -164), (-166, -158)],
    &[(-166, -158), (-172, -120), (-186, -70), (-168, -20), (-184, 40), (-172, 90), (-161, 134)],
    &[(-161, 134), (-170, 180), (-188, 230), (-172, 290), (-182, 350), (-164, 412)],
    &[(-164, 412), (-120, 430), (-60, 416), (0, 432), (60, 420), (113, 416)],
    &[(113, 416), (160, 418), (220, 436), (290, 420), (350, 432), (416, 414)],
    &[(416, 414), (420, 370), (442, 310), (422, 250), (440, 190), (418, 150), (416, 119)],
    &[(416, 119), (418, 80), (442, 30), (424, -30), (442, -90), (420, -130), (415, -159)],
    &[(415, -159), (380, -172), (320, -190), (260, -168), (190, -186), (140, -166), (102, -161)],
    // 일그러진 땅을 한 바퀴
    &[(102, -235), (60, -240), (20, -236), (-60, -250), (-140, -236), (-200, -250), (-246, -228)],
    &[(-246, -228), (-236, -160), (-256, -90), (-232, -20), (-240, 60), (-250, 134)],
    &[(-250, 134), (-238, 200), (-230, 290), (-246, 370), (-236, 440), (-246, 490)],
    &[(-246, 490), (-190, 506), (-120, 494), (-20, 490), (50, 500), (113, 505)],
    &[(113, 505), (180, 497), (250, 491), (330, 506), (410, 498), (494, 508)],
    &[(494, 508), (512, 470), (498, 400), (514, 340), (486, 270), (500, 200), (505, 119)],
    &[(505, 119), (492, 60), (484, -40), (500, -110), (490, -180), (508, -235)],
    &[(508, -235), (460, -252), (390, -238), (290, -236), (200, -246), (102, -235)],
    // 잠든 도시를 한 바퀴
    &[(102, -300), (40, -312), (-60, -322), (-160, -310), (-260, -322), (-340, -300)],
    &[(-340, -300), (-368, -250), (-366, -200), (-350, -140), (-345, -80), (-347, -10), (-362, 50), (-360, 134)],
    &[(-360, 134), (-350, 210), (-366, 270), (-354, 330), (-366, 400), (-350, 460), (-362, 520), (-330, 572)],
    &[(-330, 572), (-240, 565), (-140, 580), (-30, 566), (60, 558), (128, 560)],
    &[(128, 560), (210, 562), (320, 580), (420, 566), (520, 578), (596, 560)],
    &[(596, 560), (600, 500), (612, 440), (596, 380), (590, 330), (602, 250), (590, 180), (604, 119)],
    &[(604, 119), (590, 60), (603, 0), (596, -70), (585, -150), (600, -210), (602, -270)],
    &[(602, -270), (560, -310), (470, -322), (380, -305), (280, -322), (180, -308), (102, -300)],
    // 네 문에서 바깥으로
    &[(128, -164), (134, -190), (112, -210), (102, -235), (92, -270), (102, -300)],
    &[(418, 138), (444, 142), (470, 126), (505, 119), (550, 128), (604, 119), (624, 127)],
    &[(138, 417), (146, 444), (124, 470), (113, 505), (122, 535), (128, 560)],
    &[(-163, 152), (-190, 155), (-215, 142), (-250, 134), (-300, 142), (-360, 134), (-384, 134)],
    // 네 모서리에서 바깥으로
    &[(-166, -158), (-202, -170), (-222, -204), (-246, -228), (-300, -262), (-340, -300)],
    &[(415, -159), (450, -163), (468, -186), (482, -214), (508, -235), (560, -272), (602, -270)],
    &[(416, 414), (411, 444), (440, 466), (470, 482), (494, 508), (545, 535), (596, 560)],
    &[(-164, 412), (-164, 440), (-184, 458), (-216, 468), (-246, 490), (-300, 530), (-330, 572)],
];

/// 우주의 세 겹.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Belt {
    Stardust,
    Warped,
    City,
}

/// 안쪽 겹이 바깥쪽으로만 번져 겹의 경계가 반듯하지 않다.
fn belt(x: i32, y: i32) -> Belt {
    let spill = 20.0 * patches(BORDER, x, y, 80.0) + 8.0 * patches(BORDER + 2, x, y, 22.0);
    let away = INNER.distance(x, y) - (spill + 13.0).clamp(0.0, 32.0) as i32;
    if away <= STARDUST_END {
        Belt::Stardust
    } else if away <= WARPED_END {
        Belt::Warped
    } else {
        Belt::City
    }
}

pub struct Space {
    paths: Distance,
    streams: Distance,
}

impl Space {
    pub fn new() -> Self {
        Self {
            paths: Distance::within(WORLD, PATHS),
            streams: Distance::within(WORLD, STREAMS),
        }
    }

    /// 허공이 될 곳. 좁은 것과 끊긴 것은 `Site`가 다듬는다.
    fn is_gulf(&self, x: i32, y: i32) -> bool {
        let stream = self.streams.at(x, y) < 6.5 + 2.5 * patches(STREAM, x, y, 14.0);
        if stream && patches(FORD, x, y, 28.0) < 0.42 {
            return true;
        }
        match belt(x, y) {
            Belt::Stardust => patches(LAKES, x, y, 24.0) > 0.44,
            Belt::Warped => is_rift(x, y),
            Belt::City => is_canal(x, y),
        }
    }

    /// 회색 돌길. 바깥으로 갈수록 끊긴 데가 많다.
    fn pave(&self, plot: &mut Plot, site: &Site) {
        for (x, y) in plot.cells().filter(|&(x, y)| site.ours[at(x, y)]) {
            let worn = match belt(x, y) {
                Belt::Stardust => 0.6,
                _ => 0.4,
            };
            let edge = 1.9 + 0.7 * patches(ROADSIDE, x, y, 6.0);
            if self.paths.at(x, y) < edge && patches(WEAR, x, y, 9.0) < worn {
                plot.set(x, y, CRACKED);
            }
        }
    }

    /// 돌길 옆의 등불. 길이 끊긴 데서도 다음 등불이 보인다.
    fn lamps(&self, plot: &mut Plot, site: &Site) {
        for (x, y, _) in scattered(LAMPS, 7) {
            let beside = (2.9..4.0).contains(&self.paths.at(x, y));
            if !beside || !site.ours[at(x, y)] || !site.land[at(x, y)] {
                continue;
            }
            let lamp = match belt(x, y) {
                Belt::Stardust => LOTUS_LANTERN,
                _ => WISP_LANTERN,
            };
            plot.set(x, y, lamp);
        }
    }

    /// 별가루 벌판의 달 같은 구덩이.
    fn craters(&self, plot: &mut Plot, site: &mut Site) {
        for (cx, cy, roll) in scattered(CRATERS, 30) {
            let radius = 3.0 + 5.0 * roll;
            let place = Rect::around(cx, cy, radius as i32 + 2);
            if !site.fits(place) || belt(cx, cy) != Belt::Stardust {
                continue;
            }
            for (x, y) in place.cells() {
                let from = distance((cx, cy), (x, y)) + 1.2 * patches(CRATERS + 5, x, y, 5.0);
                if from < radius * 0.55 {
                    plot.set(x, y, CRACKED);
                } else if from < radius + 1.3 {
                    plot.set(x, y, ASH);
                    if from > radius && chance(CRATERS + 7, x, y) < 0.45 {
                        plot.set(x, y, ROCK);
                    }
                }
            }
            site.take(place);
        }
    }

    /// 볼거리 사이를 채우는 작은 조각들. 바깥으로 갈수록 낯선 것이 나온다.
    fn scraps(&self, plot: &mut Plot, site: &mut Site) {
        const EVERY: i32 = 29;
        for (x, y, _) in scattered(SCRAPS, EVERY) {
            let scraps = match belt(x, y) {
                Belt::Stardust => STARDUST_SCRAPS,
                Belt::Warped => WARPED_SCRAPS,
                Belt::City => CITY_SCRAPS,
            };
            let picture = Picture::new(x, y, in_turn(scraps, EVERY, 3, x, y));
            if !site.fits(picture.rect.grown(1)) {
                continue;
            }
            stamp(plot, &picture, chance(SCRAPS + 5, x, y) < 0.5);
            site.take(picture.rect.grown(2));
        }
    }

    /// 조각과 조각 사이의 부스러기. 몰린 데와 빈 데가 있다.
    fn crumbs(&self, plot: &mut Plot, site: &mut Site) {
        for (x, y, _) in scattered(CRUMBS, CRUMBS_EVERY) {
            let picture = Picture::new(x, y, crumb_at(x, y));
            if patches(CRUMBS + 5, x, y, 26.0) > -0.05 && site.fits(picture.rect.grown(1)) {
                stamp(plot, &picture, chance(CRUMBS + 4, x, y) < 0.5);
                site.take(picture.rect.grown(2));
            }
        }
    }

    /// 맥을 따라 줄지어 돋은 수정.
    fn crystals(&self, plot: &mut Plot, site: &Site) {
        for (x, y) in plot.cells().filter(|&(x, y)| site.plantable(x, y)) {
            if plot.tile(x, y) != STARDUST {
                continue;
            }
            let roll = chance(VEINS + 6, x, y);
            let vein =
                patches(VEINS, x, y, 24.0).abs() < 0.06 && patches(VEINS + 2, x, y, 12.0) > 0.12;
            let grove = patches(VEINS + 4, x, y, 6.0) > 0.66;
            if (vein && roll < 0.75) || (grove && roll < 0.7) || roll > 0.997 {
                plot.set(x, y, CRYSTAL);
            }
        }
    }

    /// 틈 가장자리로 기어 나온 촉수.
    fn tentacles(&self, plot: &mut Plot, site: &Site) {
        for (x, y) in plot.cells().filter(|&(x, y)| site.plantable(x, y)) {
            if plot.tile(x, y) != WARPED {
                continue;
            }
            let roll = chance(CRAWL + 6, x, y);
            let creeping = site.shore[at(x, y)] <= 15 && patches(CRAWL, x, y, 13.0) > 0.1;
            let grove = patches(CRAWL + 2, x, y, 7.0) > 0.6;
            if (creeping && roll < 0.55) || (grove && roll < 0.65) || roll > 0.997 {
                plot.set(x, y, TENTACLE);
            }
        }
    }

    /// 잠든 도시의 구역마다 다른 모습.
    fn quarters(&self, plot: &mut Plot, site: &mut Site) {
        let (columns, rows) = (WORLD.width() / QUARTER, WORLD.height() / QUARTER);
        let keys = Rect::new(-columns, -rows, columns, rows);
        for key in keys.cells() {
            let (x, y) = quarter_center(key);
            let center = (x as i32, y as i32);
            if !WORLD.contains(center.0, center.1) || belt(center.0, center.1) != Belt::City {
                continue;
            }
            match quarter_kind(key) {
                1 => street(plot, site, center),
                2 => colonnade(plot, site, center),
                3 => rooms(plot, site, center),
                4 => carpet(plot, site, center, 18.0, WARPED),
                5 => tower_ring(plot, site, center),
                6 => carpet(plot, site, center, 17.0, STARDUST),
                _ => {}
            }
        }
    }

    /// 구역의 한가운데에서 이웃 구역으로 건너가는 옛 큰길. 기둥과 등불이 드문드문 남았다.
    fn avenues(&self, plot: &mut Plot, site: &Site) {
        let is_old_stone = |plot: &Plot, x, y| {
            site.is_ground(x, y) && belt(x, y) == Belt::City && plot.tile(x, y) == SUNKEN_STONE
        };
        for (x, y) in WORLD.cells() {
            if !is_old_stone(plot, x, y) {
                continue;
            }
            let half = 2.2 + 0.8 * patches(AVENUES, x, y, 7.0);
            let worn = patches(AVENUES + 2, x, y, 10.0) > 0.4;
            let square = patches(AVENUES + 4, x, y, 13.0) > 0.5;
            if square || !worn && quarter(x, y).along.abs() < half {
                plot.set(x, y, CASTLE_FLOOR);
            }
        }
        let left = [PILLAR, BROKEN_PILLAR, BROKEN_PILLAR, WISP_LANTERN];
        for (x, y, roll) in scattered(AVENUES + 6, 6) {
            if is_old_stone(plot, x, y) && (3.2..5.0).contains(&quarter(x, y).along.abs()) {
                site.stand(plot, x, y, left[(roll * 4.0) as usize]);
            }
        }
    }

    /// 탑이 숲처럼 선 구역. 다른 구역에는 드문드문 선다.
    fn towers(&self, plot: &mut Plot, site: &Site) {
        for (x, y) in plot.cells().filter(|&(x, y)| site.plantable(x, y)) {
            if plot.tile(x, y) != SUNKEN_STONE {
                continue;
            }
            let roll = chance(TOWERS + 2, x, y);
            let forest = roll < 0.6
                && patches(TOWERS, x, y, 8.0) > 0.3
                && quarter_kind(quarter(x, y).key) == 0;
            if forest || roll > 0.997 {
                plot.set(x, y, RUINED_SPIRE);
            }
        }
    }
}

/// 글자 그림을 찍는다. 좌우로 뒤집으면 같은 그림도 달라 보인다.
fn stamp(plot: &mut Plot, picture: &Picture, flipped: bool) {
    let Rect { left, right, .. } = picture.rect;
    for (x, y, symbol) in picture.symbols() {
        let x = if flipped { left + right - x } else { x };
        let meaning = LEGEND.iter().find(|(key, _)| *key == symbol);
        plot.set(x, y, meaning.expect("a symbol in the legend").1);
    }
}

/// 격자를 따라 차례로 돌려 골라, 가까이에 같은 것이 둘 있지 않게 한다.
/// `every`는 격자 한 칸의 크기, `down`은 한 줄 내려갈 때 건너뛰는 차례다.
fn in_turn(arts: &[&'static str], every: i32, down: i32, x: i32, y: i32) -> &'static str {
    let turn = (x - WORLD.left) / every + down * ((y - WORLD.top) / every);
    arts[turn as usize % arts.len()]
}

const CRUMBS_EVERY: i32 = 11;

fn crumb_at(x: i32, y: i32) -> &'static str {
    let crumbs = match belt(x, y) {
        Belt::Stardust => STARDUST_CRUMBS,
        Belt::Warped => WARPED_CRUMBS,
        Belt::City => CITY_CRUMBS,
    };
    in_turn(crumbs, CRUMBS_EVERY, 4, x, y)
}

/// 네 땅과 맵 끝을 두른 허공. 틀의 띠가 가장 깊은 데까지는 늘 허공이고,
/// 물가가 자로 그은 듯 곧지 않게 그 너머로 들쭉날쭉 번진다. 길과 볼거리 둘레(`clear`)로는 번지지 않는다.
fn is_rim(x: i32, y: i32, clear: bool) -> bool {
    let beyond = (INNER.distance(x, y) - 8).min(WORLD.depth(x, y) - 5);
    let bay = (1.5 + 6.0 * patches(COAST, x, y, 18.0)).max(0.0);
    let ripple = 1.5 + 3.0 * patches(COAST + 2, x, y, 9.0);
    beyond <= 0 || !clear && beyond as f32 <= bay + ripple
}

/// 지문처럼 겹겹이 휜 틈. 매끄러운 언덕의 등고선 자리다.
fn is_rift(x: i32, y: i32) -> bool {
    if patches(RIFT_GAPS, x, y, 24.0) > 0.35 {
        return false;
    }
    let hill = |x: i32, y: i32| {
        let bend = |seed| (14.0 * patches(seed, x, y, 40.0)) as i32;
        2.3 * patches(RIFTS, x + bend(BEND), y + bend(BEND + 2), 76.0)
    };
    let here = hill(x, y);
    let (dx, dy) = (hill(x + 3, y) - here, hill(x, y + 3) - here);
    let steep = (dx * dx + dy * dy).sqrt() / 3.0;
    let away = (here - (here + 0.5).floor()).abs();
    away < 4.3 * steep.max(0.02)
}

/// 잠든 도시는 흩어진 점마다 그 점이 가장 가까운 자리들로 나뉜다.
struct Quarter {
    key: (i32, i32),
    /// 가장 가까운 이웃 구역과, 그 경계까지의 거리.
    beyond: (i32, i32),
    edge: f32,
    /// 경계의 한가운데에서 경계를 따라 잰 거리.
    along: f32,
}

const QUARTER: i32 = 58;

/// 이웃한 구역끼리는 늘 다르다.
fn quarter_kind((i, j): (i32, i32)) -> i32 {
    (i + 3 * j).rem_euclid(7)
}

fn quarter_center((i, j): (i32, i32)) -> (f32, f32) {
    let place = |seed, at: i32| (at as f32 + 0.2 + 0.6 * chance(seed, i, j)) * QUARTER as f32;
    (place(SITES, i), place(SITES + 1, j))
}

fn quarter(x: i32, y: i32) -> Quarter {
    let (px, py) = (x as f32, y as f32);
    let away = |(cx, cy): (f32, f32)| (px - cx) * (px - cx) + (py - cy) * (py - cy);
    let home = Rect::around(x.div_euclid(QUARTER), y.div_euclid(QUARTER), 2);
    let near = home.cells().map(|key| (key, quarter_center(key)));
    let nearest = near.clone().min_by(|a, b| away(a.1).total_cmp(&away(b.1)));
    let (key, (cx, cy)) = nearest.expect("some quarters");
    let mut found = Quarter {
        key,
        beyond: key,
        edge: f32::INFINITY,
        along: 0.0,
    };
    for (beyond, (ox, oy)) in near.filter(|(other, _)| *other != key) {
        let (dx, dy) = (ox - cx, oy - cy);
        let long = (dx * dx + dy * dy).sqrt();
        let (mx, my) = (px - (ox + cx) / 2.0, py - (oy + cy) / 2.0);
        let edge = -(mx * dx + my * dy) / long;
        if edge < found.edge {
            let along = (my * dx - mx * dy) / long;
            found = Quarter {
                key,
                beyond,
                edge,
                along,
            };
        }
    }
    found
}

/// 구역 사이의 물길. 변마다 한가운데에 둑이 있고, 몇은 메워졌다.
fn is_canal(x: i32, y: i32) -> bool {
    let Quarter {
        key: (a, b),
        beyond: (c, d),
        edge,
        along,
    } = quarter(x, y);
    let wobble = patches(CANALS + 1, x, y, 16.0);
    edge < 4.6 + 1.6 * wobble && along.abs() > 4.0 && chance(CANALS, a + c, b + d) < 0.75
}

/// 둥글게 깐 바닥. 돌길은 덮지 않는다.
fn carpet(plot: &mut Plot, site: &Site, center: (i32, i32), radius: f32, tile: u8) {
    for (x, y) in Rect::around(center.0, center.1, radius as i32 + 4).cells() {
        let from = distance(center, (x, y)) + 4.0 * patches(CARPETS, x, y, 8.0);
        if from < radius && site.is_ground(x, y) && plot.tile(x, y) != CRACKED {
            plot.set(x, y, tile);
        }
    }
}

/// 네 땅의 집이 줄지어 가라앉은 거리.
fn street(plot: &mut Plot, site: &mut Site, (cx, cy): (i32, i32)) {
    let homes = [HOUSE, GIWA_HOUSE, GABLE_HOUSE, WHITE_TEMPLE, DARK_SHRINE];
    for (x, y) in Rect::new(cx - 24, cy - 2, cx + 24, cy + 2).cells() {
        let bare = patches(STREETS, x, y, 6.0) > 0.35;
        if !bare && site.is_ground(x, y) {
            plot.set(x, y, CASTLE_FLOOR);
        }
    }
    for (row, top) in [-18, -9, 5, 14].into_iter().enumerate() {
        for column in 0..4 {
            let roll = |seed| chance(STREETS + seed, cx + column, cy + row as i32);
            let (left, top) = (cx - 23 + 12 * column, cy + top);
            let (width, height) = (5 + (4.0 * roll(2)) as i32, 3 + (3.0 * roll(3)) as i32);
            let home = Rect::new(left, top, left + width - 1, top + height - 1);
            if roll(4) < 0.8 && site.fits(home.grown(2)) {
                plot.fill(home, homes[(5.0 * roll(5)) as usize]);
                site.take(home.grown(2));
            }
        }
    }
    for x in [-18, -6, 6, 18] {
        site.stand(plot, cx + x, cy - 3, WISP_LANTERN);
    }
}

/// 기둥이 둘러선 광장.
fn colonnade(plot: &mut Plot, site: &mut Site, (cx, cy): (i32, i32)) {
    carpet(plot, site, (cx, cy), 14.0, CASTLE_FLOOR);
    carpet(plot, site, (cx, cy), 5.0, ALTAR);
    let columns = [-12, -8, -4, 4, 8, 12].map(|x| [(x, -9), (x, 9)]);
    let sides = [-5, 5].map(|y| [(-12, y), (12, y)]);
    for (x, y) in columns.into_iter().chain(sides).flatten() {
        let roll = chance(COLUMNS, cx + x, cy + y);
        if roll < 0.85 {
            let pillar = if roll < 0.3 { BROKEN_PILLAR } else { PILLAR };
            site.stand(plot, cx + x, cy + y, pillar);
        }
    }
    let hearts = [CRYSTAL, WISP_LANTERN, RUINED_SPIRE, LOTUS_LANTERN];
    let heart = hearts[(4.0 * chance(COLUMNS + 1, cx, cy)) as usize];
    site.stand(plot, cx, cy, heart);
    site.take(Rect::around(cx, cy, 14));
}

/// 벽만 남은 방들. 네 벽마다 가운데가 트여 있다.
fn rooms(plot: &mut Plot, site: &mut Site, (cx, cy): (i32, i32)) {
    for (x, y) in [(-17, -14), (2, -16), (-20, 3), (0, 1), (14, 6)] {
        let roll = |seed| chance(ROOMS + seed, cx + x, cy + y);
        let (width, height) = (10 + (5.0 * roll(0)) as i32, 9 + (3.0 * roll(1)) as i32);
        let (left, top) = (cx + x, cy + y);
        let room = Rect::new(left, top, left + width - 1, top + height - 1);
        if !site.fits(room.grown(1)) {
            continue;
        }
        let (mx, my) = room.center();
        for (x, y) in room.cells() {
            let gone = chance(ROOMS + 2, x.div_euclid(2), y.div_euclid(2));
            let door = (x - mx).abs() < 3 || (y - my).abs() < 3;
            if room.depth(x, y) == 1 && !door && gone > 0.25 {
                plot.set(x, y, CASTLE_WALL);
            } else if patches(ROOMS + 3, x, y, 5.0) < 0.3 {
                plot.set(x, y, CASTLE_FLOOR);
            }
        }
        site.take(room.grown(2));
    }
}

/// 탑 열둘이 빈터를 둘러섰다.
fn tower_ring(plot: &mut Plot, site: &mut Site, (cx, cy): (i32, i32)) {
    carpet(plot, site, (cx, cy), 6.0, ALTAR);
    for (x, y) in [(10, 3), (7, 7), (3, 10)] {
        for (x, y) in [(x, y), (-x, y), (x, -y), (-x, -y)] {
            site.stand(plot, cx + x, cy + y, RUINED_SPIRE);
        }
    }
    site.take(Rect::around(cx, cy, 11));
}

/// 좌우가 뒤집힌 초보자 마을. 상인이 서 있던 자리에는 다른 것이 서 있다.
const MIRROR_TOWN: Rect = Rect::new(-431, 110, -384, 157);

fn mirror_town(plot: &mut Plot, site: &mut Site) {
    for (y, row) in (MIRROR_TOWN.top..).zip(TOWN.rows()) {
        for (x, symbol) in (MIRROR_TOWN.left..=MIRROR_TOWN.right)
            .rev()
            .zip(row.chars())
        {
            let tile = match symbol {
                'W' => CASTLE_WALL,
                'H' => DARK_SHRINE,
                'P' => CASTLE_FLOOR,
                'p' => CRACKED,
                'D' => BLOOD_SOIL,
                'T' => RUINED_SPIRE,
                'F' => IRON_FENCE,
                'w' => VOID,
                's' | 'm' => TENTACLE,
                _ => SUNKEN_STONE,
            };
            plot.set(x, y, tile);
            site.ours[at(x, y)] = false;
        }
    }
}

impl Land for Space {
    fn soil(&self, x: i32, y: i32) -> u8 {
        // 문에서 첫 갈림길까지. 문 둘레에는 심지 못하니 바닥으로 깐다.
        if INNER.distance(x, y) < 20 && self.paths.at(x, y) < 2.0 {
            return CRACKED;
        }
        let patch = patches(SOIL, x, y, 15.0);
        match belt(x, y) {
            Belt::Warped if patch > 0.45 => STARDUST,
            Belt::City if patch > 0.55 => WARPED,
            Belt::Stardust => STARDUST,
            Belt::Warped => WARPED,
            Belt::City => SUNKEN_STONE,
        }
    }

    fn plant(&self, plot: &mut Plot) {
        let mut site = Site::new(self, plot);
        for (x, y) in plot.cells() {
            if site.ours[at(x, y)] && !site.land[at(x, y)] {
                plot.set(x, y, VOID);
            }
        }
        self.pave(plot, &site);
        mirror_town(plot, &mut site);
        self.craters(plot, &mut site);
        self.quarters(plot, &mut site);
        self.scraps(plot, &mut site);
        self.crumbs(plot, &mut site);
        self.avenues(plot, &site);
        self.crystals(plot, &site);
        self.tentacles(plot, &site);
        self.towers(plot, &site);
        self.lamps(plot, &site);
    }

    fn sights(&self) -> &[Picture] {
        SIGHTS
    }

    fn rim(&self, _x: i32, _y: i32, _depth: i32) -> u8 {
        VOID
    }

    fn road(&self, _x: i32, _y: i32) -> u8 {
        CRACKED
    }

    fn legend(&self) -> &'static [(char, u8)] {
        LEGEND
    }
}

/// 우주를 다듬는 동안의 밑그림. 칸의 차례는 맵과 같다.
struct Site {
    /// 고쳐도 되는 칸. 막는 띠와 문 앞은 틀의 것이다.
    ours: Vec<bool>,
    /// 허공이 아닌 칸.
    land: Vec<bool>,
    /// 넓은 땅이고 길과 볼거리에서 떨어져 있어 무엇을 심어도 되는 칸.
    roomy: Vec<bool>,
    /// 가장 가까운 허공까지의 걸음(`steps_to`).
    shore: Vec<u16>,
}

impl Site {
    fn new(space: &Space, plot: &Plot) -> Self {
        let mut ours = vec![false; WHOLE];
        for (x, y) in plot.cells() {
            ours[at(x, y)] = plot.free(x, y);
        }
        // 볼거리의 빈칸과 둘레는 볼거리의 모양을 따라 비운다.
        let mut clear = vec![false; WHOLE];
        let mut keep_clear = |rect: Rect, by: i32| {
            for (x, y) in rect.grown(by).cells() {
                clear[at(x, y)] = true;
            }
        };
        for sight in space.sights() {
            for (x, y) in sight.rect.grown(2).cells() {
                ours[at(x, y)] = true;
            }
            for (x, y, _) in sight.symbols() {
                keep_clear(Rect::around(x, y, 0), SIGHT_SIDE);
            }
        }
        keep_clear(MIRROR_TOWN, SIGHT_SIDE);
        for rect in fixed_places() {
            keep_clear(rect, 2);
            for (x, y) in rect.cells() {
                ours[at(x, y)] = false;
            }
        }

        let mut rim = vec![false; WHOLE];
        let mut void = vec![true; WHOLE];
        for (x, y) in plot.cells() {
            let porch = ROADS.iter().any(|road| road.porch.contains(x, y));
            let clear = &mut clear[at(x, y)];
            *clear |= space.paths.at(x, y) < ROAD_SIDE;
            rim[at(x, y)] = !porch && is_rim(x, y, *clear);
            void[at(x, y)] = rim[at(x, y)] || !*clear && space.is_gulf(x, y);
        }
        let mut void = without_thin(&void, VOID_WIDTH);
        // 띠에서 비어져 나온 것은 좁아도 남긴다. 뒤가 넓어 건너편이 없다.
        for (void, rim) in void.iter_mut().zip(&rim) {
            *void |= rim;
        }
        let mut land = without_thin(&not(&void), LAND_WIDTH);
        join_islands(&mut land, &mut clear);

        let mut roomy = without_thin(&land, 9);
        for (roomy, clear) in roomy.iter_mut().zip(&clear) {
            *roomy &= !clear;
        }
        let shore = steps_to(&not(&land));
        Self {
            ours,
            land,
            roomy,
            shore,
        }
    }

    fn is_ground(&self, x: i32, y: i32) -> bool {
        WORLD.contains(x, y) && self.ours[at(x, y)] && self.land[at(x, y)]
    }

    fn plantable(&self, x: i32, y: i32) -> bool {
        WORLD.contains(x, y) && self.ours[at(x, y)] && self.roomy[at(x, y)]
    }

    fn fits(&self, rect: Rect) -> bool {
        rect.cells().all(|(x, y)| self.plantable(x, y))
    }

    /// 허공에서 조금 떨어뜨린다. 사이가 한두 칸뿐이면 틀이 그 틈을 메운다.
    fn stand(&self, plot: &mut Plot, x: i32, y: i32, tile: u8) {
        if self.plantable(x, y) && self.shore[at(x, y)] >= 20 {
            plot.set(x, y, tile);
        }
    }

    /// 다른 것을 더 심지 않게 한다.
    fn take(&mut self, rect: Rect) {
        for (x, y) in rect.cells().filter(|&(x, y)| WORLD.contains(x, y)) {
            self.roomy[at(x, y)] = false;
        }
    }
}

const WHOLE: usize = (WORLD.width() * WORLD.height()) as usize;

fn at(x: i32, y: i32) -> usize {
    WORLD.index(x, y)
}

fn not(mask: &[bool]) -> Vec<bool> {
    mask.iter().map(|on| !on).collect()
}

/// `every`칸마다 하나쯤, 줄이 맞지 않게 흩어진 자리들. 셋째는 0~1의 무작위 값.
fn scattered(seed: u32, every: i32) -> impl Iterator<Item = (i32, i32, f32)> {
    let (columns, rows) = (WORLD.width() / every, WORLD.height() / every);
    let grid = Rect::new(0, 0, columns - 1, rows - 1);
    grid.cells().map(move |(i, j)| {
        let place = |seed, at| ((at as f32 + chance(seed, i, j)) * every as f32) as i32;
        let (x, y) = (WORLD.left + place(seed, i), WORLD.top + place(seed + 1, j));
        (x, y, chance(seed + 2, i, j))
    })
}

/// 켜진 칸까지의 걸음. 곧은 한 걸음이 5, 비스듬한 한 걸음이 7이다.
fn steps_to(targets: &[bool]) -> Vec<u16> {
    const STRAIGHT: u16 = 5;
    const SLANTED: u16 = 7;
    const FAR: u16 = u16::MAX / 2;
    let (width, height) = (WORLD.width(), WORLD.height());
    let mut steps: Vec<u16> = targets.iter().map(|&on| if on { 0 } else { FAR }).collect();
    let mut sweep = |x: i32, y: i32, way: i32| {
        let here = (y * width + x) as usize;
        for (dx, dy, step) in [
            (-1, 0, STRAIGHT),
            (-1, -1, SLANTED),
            (0, -1, STRAIGHT),
            (1, -1, SLANTED),
        ] {
            let (x, y) = (x + dx * way, y + dy * way);
            if (0..width).contains(&x) && (0..height).contains(&y) {
                steps[here] = steps[here].min(steps[(y * width + x) as usize] + step);
            }
        }
    };
    let cells = Rect::new(0, 0, width - 1, height - 1);
    cells.cells().for_each(|(x, y)| sweep(x, y, 1));
    let backward = cells.cells().map(|(x, y)| (width - 1 - x, height - 1 - y));
    backward.for_each(|(x, y)| sweep(x, y, -1));
    steps
}

/// 폭이 `width`칸보다 좁은 데를 지운다. 남은 것의 모서리는 둥글어진다.
fn without_thin(mask: &[bool], width: u16) -> Vec<bool> {
    let deep = 5 * width.div_ceil(2);
    let core: Vec<bool> = steps_to(&not(mask)).iter().map(|&s| s >= deep).collect();
    let reach = steps_to(&core).into_iter().zip(mask);
    reach.map(|(steps, &on)| on && steps < deep).collect()
}

/// 사람이 다니는 셈으로 치는 몸의 크기. 이보다 좁은 이음은 끊긴 것으로 본다.
const BODY: i32 = 4;
/// 이보다 좁은 목 하나로만 드나드는 땅에는 길을 하나 더 낸다. 몰리면 빠져나갈 데가 없다.
const NECK: i32 = 6;
/// 이보다 작은 섬은 없앤다.
const ISLAND: usize = 150;
/// 둑길의 가장 긴 길이.
const CAUSEWAY: i32 = 60;
/// 섬끼리 먼저 이어진 것을 다시 큰 땅에 잇는 데 드는 되풀이.
const MOST_ROUNDS: usize = 5;

const fn body(x: i32, y: i32, size: i32) -> Rect {
    Rect::new(x, y, x + size - 1, y + size - 1)
}

/// 섬마다 서로 떨어진 두 곳에 둑길을 놓는다. 하나뿐이면 들어갔다가 갇힌다.
fn join_islands(land: &mut [bool], clear: &mut [bool]) {
    let mut lay = |rect: Rect, land: &mut [bool], solid: bool| {
        for (x, y) in rect.cells() {
            land[at(x, y)] = solid;
            clear[at(x, y)] |= solid;
        }
    };
    for (size, mut ways) in [(BODY, 2), (NECK, 1)] {
        for _ in 0..MOST_ROUNDS {
            let islands = islands(land, size);
            let sizes = islands.cells.iter().map(Vec::len).enumerate();
            let main = sizes.max_by_key(|(_, size)| *size).map(|(index, _)| index);
            for (index, cells) in islands.cells.iter().enumerate() {
                let small = cells.len() < ISLAND;
                if Some(index) == main || small && size == NECK {
                    continue;
                }
                let found = if small {
                    Vec::new()
                } else {
                    ways_out(&islands, index, ways)
                };
                if found.is_empty() && size == BODY {
                    let cells = cells.iter().map(|&(x, y)| body(x, y, size));
                    cells.for_each(|cell| lay(cell, land, false));
                }
                found.into_iter().for_each(|way| lay(way, land, true));
            }
            ways = 1;
        }
    }
    // 몸이 들어가지 않는 부스러기도 없앤다.
    let mut kept = vec![false; WHOLE];
    for &(x, y) in islands(land, BODY).cells.iter().flatten() {
        for (x, y) in body(x, y, BODY).cells() {
            kept[at(x, y)] = true;
        }
    }
    land.copy_from_slice(&kept);
}

/// 땅의 덩어리들. 칸은 몸의 왼쪽 위 모서리다.
struct Islands {
    cells: Vec<Vec<(i32, i32)>>,
    /// 칸이 든 덩어리. 몸이 들어가지 않으면 `None`.
    of: Vec<Option<usize>>,
    /// 몸의 한 변.
    size: i32,
}

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

fn islands(land: &[bool], size: i32) -> Islands {
    let fits: Vec<bool> = WORLD
        .cells()
        .map(|(x, y)| {
            let on = |(x, y)| WORLD.contains(x, y) && land[at(x, y)];
            body(x, y, size).cells().all(on)
        })
        .collect();
    let mut found = Islands {
        cells: Vec::new(),
        of: vec![None; WHOLE],
        size,
    };
    for start in WORLD.cells() {
        let mut open = |(x, y): (i32, i32), index: usize| {
            let new = WORLD.contains(x, y) && fits[at(x, y)] && found.of[at(x, y)].is_none();
            if new {
                found.of[at(x, y)] = Some(index);
            }
            new
        };
        let index = found.cells.len();
        if !open(start, index) {
            continue;
        }
        let mut cells = vec![start];
        let mut next = 0;
        while let Some(&(x, y)) = cells.get(next) {
            let beside = SIDES.map(|(dx, dy)| (x + dx, y + dy));
            cells.extend(beside.into_iter().filter(|&cell| open(cell, index)));
            next += 1;
        }
        found.cells.push(cells);
    }
    found
}

/// 섬에서 다른 땅까지 곧게 가는 짧은 둑길. 둘째부터는 앞의 것과 멀리 떨어진 것을 고른다.
fn ways_out(islands: &Islands, index: usize, wanted: usize) -> Vec<Rect> {
    let cells = &islands.cells[index];
    let mut found = Vec::new();
    for &(x, y) in cells {
        for (dx, dy) in SIDES {
            let ahead = (1..=CAUSEWAY).map(|step| (step, (x + dx * step, y + dy * step)));
            let inside =
                ahead.take_while(|&(_, (x, y))| WORLD.depth(x, y) > 8 && INNER.distance(x, y) > 8);
            let landing = inside.map(|(step, to)| (step, to, islands.of[at(to.0, to.1)]));
            let first = landing.into_iter().find(|(_, _, island)| island.is_some());
            if let Some((step, to, other)) = first
                && other != Some(index)
            {
                found.push((step, (x, y), to));
            }
        }
    }
    found.sort_unstable();
    let far = found.iter().map(|way| distance(cells[0], way.1));
    let apart = (far.fold(0.0, f32::max) * 0.5).max(10.0);
    let mut ways: Vec<((i32, i32), (i32, i32))> = Vec::new();
    for (_, from, to) in found {
        if ways.len() < wanted && ways.iter().all(|way| distance(way.0, from) >= apart) {
            ways.push((from, to));
        }
    }
    let span = |((ax, ay), (bx, by)): ((i32, i32), (i32, i32))| {
        let far = islands.size - 1;
        Rect::new(ax.min(bx), ay.min(by), ax.max(bx) + far, ay.max(by) + far)
    };
    ways.into_iter().map(span).collect()
}

/// 글자 그림에는 다른 땅에서 떨어져 나온 것도 나온다.
#[rustfmt::skip]
const LEGEND: &[(char, u8)] = &[
    ('.', STARDUST), (',', WARPED), ('o', SUNKEN_STONE), ('~', VOID),
    ('^', CRYSTAL), ('S', TENTACLE), ('I', RUINED_SPIRE),
    // 가운데 땅
    ('g', GRASS), ('H', HOUSE), ('a', ASH), ('c', CRACKED), ('A', ALTAR), ('R', ROCK), ('X', DEAD_TREE),
    // 동양
    ('J', GIWA_HOUSE), ('t', TEMPLE_YARD), ('2', BAMBOO), ('3', BAMBOO_LITTER), ('6', STONE_LANTERN),
    // 서양
    ('h', WHEAT), ('C', CASTLE_FLOOR), ('l', PILLAR), ('j', BROKEN_PILLAR), ('B', BANNER), ('#', CASTLE_WALL), ('Z', GABLE_HOUSE),
    // 천국과 극락
    ('u', CLOUD), ('U', CLOUD_PUFF), ('O', SKY_HOLE), ('M', MARBLE), ('i', WHITE_PILLAR), ('G', GOLD_GATE), ('N', WHITE_TEMPLE),
    ('y', GOLD_BRICK), ('L', LOTUS_LANTERN), ('e', JADE_GRASS), ('%', LOTUS_POND),
    // 두 지옥
    ('k', BASALT), ('x', CRACKED_BASALT), ('!', LAVA), ('v', THORN_ROCK), ('=', IRON_FENCE),
    ('r', BLOOD_SOIL), ('q', SPIDER_LILY), ('z', WISP_LANTERN), ('Q', DARK_SHRINE),
];

const SIGHTS: &[Picture] = &[
    // 천국 문 앞에 떨어진 하늘의 한 조각
    Picture::new(83, -181, FALLEN_HEAVEN),
    // 동양 문 앞의 둥근 돌 고리
    Picture::new(422, 107, STANDING_STONES),
    // 지옥 문 앞에서 아직 식지 않은 운석
    Picture::new(91, 414, METEOR),
    // 서양 문 앞에 떨어진 비행접시
    Picture::new(-204, 123, SAUCER),
    // 눈꽃 모양으로 자란 수정
    Picture::new(425, -201, SNOWFLAKE),
    // 별똥별이 땅을 긁고 간 자국
    Picture::new(419, 427, SHOOTING_STAR),
    // 먼저 온 사람들이 두고 간 야영지
    Picture::new(-204, 427, CAMP),
    // 땅에 새긴 북두칠성
    Picture::new(-195, -202, BIG_DIPPER),
    // 땅에 박힌 눈
    Picture::new(0, -262, EYE),
    // 초보자 땅에서 뜯겨 온 마을 조각
    Picture::new(273, -265, STOLEN_VILLAGE),
    // 촉수 늪
    Picture::new(490, -55, SWAMP),
    // 두 팔로 감기는 소용돌이
    Picture::new(492, 254, WHIRL),
    // 누워 있는 거인의 뼈
    Picture::new(225, 497, GIANT_BONES),
    // 이름을 잃은 신의 부서진 신전
    Picture::new(-40, 500, BROKEN_TEMPLE),
    // 두 동강 난 긴 배
    Picture::new(-276, 278, SPLIT_SHIP),
    // 낫 앞발의 알자리
    Picture::new(-271, -33, NEST),
    // 르뤼에의 문
    Picture::new(624, 100, GATE_OF_RLYEH),
    // 아무도 박수 치지 않는 원형 극장
    Picture::new(613, -288, THEATER),
    // 바다 없는 항구
    Picture::new(609, 517, HARBOR),
    // 지붕 없는 대성당
    Picture::new(-406, 502, CATHEDRAL),
    // 열 시 사 분에 멈춘 시계
    Picture::new(-413, -293, STOPPED_CLOCK),
    // 눈을 감은 얼굴
    Picture::new(187, -343, SLEEPING_FACE),
    // 온 땅의 집이 가라앉은 거리
    Picture::new(104, 565, SUNKEN_STREET),
    // 뼈처럼 휜 탑의 골짜기
    Picture::new(603, 310, BONE_TOWERS),
    // 초승달이 빠진 못
    Picture::new(-397, -91, MOON_POOL),
    // 방이 열둘인 집
    Picture::new(-402, 315, HOUSE_OF_ROOMS),
    // 하늘 없는 층층 제단
    Picture::new(608, -86, ZIGGURAT),
];

const FALLEN_HEAVEN: &str = "

              M  M    M M
          M MMNNNNNNNNNNMMM M
      MU MMMNNNNNNNNNNNNMMMMMM MM
      MM MMMNNNNNNNNNNNNNNNMMM MU
  UuuuuMMMMMNNNNNNNNNNNNNNNMuuuMMMMM
   uuuuuuuMMNNNNNNNNNNNNNNNMuuUuMMMMM
  MMMMuuuuuMMMMMMyyyyyMMMMMMMuuuuMMMM
 MMMMMMMMuuMMMMMMyyyyyMMMMMMMMuuuuMMUM
 MMMiMMMMMMMMMMMMyyyyyMMMMMMMMMuuuuM
 MMMMMMMiMMMiMMMMyyyyyMMMMMMMMiMuuuuM M
 MMMMMMMMMMMMMMMMyyyyyMMMMuuuMMMMuuuu
   MMMMMMMMMMMMMMyyyyyMMMMMMMMMMMMuuuu
  MMiMMMMMMMMMMMMyyyyyMMMMMMMMMMMMMMuu
  MM MMMiMMMiMMMMyyyyyMMMMiMMMiMMMMUM
   U MMMMMMMMMMMMyyyyyMMMMMMMMMMMMMM
      MM MMMMMMMMyyyyyMMMMMMMMMMMM
       M  MMMMMMMyyyyyMMMMMMM M M
         MUMMMMGMyyyyy GMMM U
             M MMyyyyy              uuu
      uuu        yyyyy             uuUu
    uuuuuuu                         uuu
   uuUuuuiuu                 iuuuu
    uuuuuuu                 uuuuuuu
      uuu                    uuuUu";

const STANDING_STONES: &str = "
           C C  CC
        CCCC CCCCCC C
      CCCClCCCCCCClCC C
      CCCC         CCCCC
    CCjCC           CCjCC
   CCCC               CCCC
  CCCC                  C
 CClC       ooooo        lCC
 CCC      ooooooooo      CCC
  CC    IoooooAoooooI    CC
 CC      oooAAAAAooo      CCC
CC      oooAAAAAAAooo      CC
CCC     oooAAA^AAAooo     CCC
CCC     oooAAAAAAAooo     CCC
 C       oooAAAAAooo      CCC
 CCC    IoooooAoooooI     C
  CC      ooooooooo      CCC
 CClC       ooooo       ClCC
  CCCC                 CCCC
   CCCC               CCC
    CCl C           CClCC
     CCCCCC        CCCC
      C CClCCCC CClCCC
         CCCCCCCCCCC
           C CCCC";

const METEOR: &str = "
                                 aaa
         aaaaa                  axxxa
        axxxxxa                axxvvxa
        axx!!xa                 axxxa
        axxxxxa                  aaa
         aaaaa                         aaa
    a             a    aa            aaxxxaa
  axxxa       aaa aaaaaaaaaaa        axx!!xa
 axxvvxa      aaaaaaaaaaaaaaaaaa     aaxxxaa
  axxxa   aaaaaaRaaaaaaaaaaaaaaaa      aaa
    a     aaRaaaaacccccccccaaaaaaaaa
          aaaaacccccccccccccccaaaava a
        avaaaccccccccckccxccccccaaaR
        aaaacccccckkkkkkkkkccccccaaaa
     a aRaaccccckkkxxxxxxxkkkcccccaaRaa
      aaaaccccckkxxxxxxxxxxxkkcccxcaaaa
      aaaacccxkkxxxx!!!!!xxxxkkccccaaaaa
    aaaaaacccckkxxx!!!v!!!xxxkkccccaaaaaa
    aaaaacccckkxxx!!!vvv!!!xxxkkccccaaaa
    aaaaaacccckkxxx!!!!!!!xxxkkccccaaaaa
    aaaaaacccckkxxxx!!!!!xxxxkkccccaaaa
     aaaaaccccckkxxxxxxxxxxxkkxccccaaaaa
     aaaRaaccccckkkxxxxxxxkkkcccccaaRa
      aaaaaacccccxkkkkkkkkkccccccaaaaaa
        aRaaaccccccccckcccccccccaaaaa
        aaRaaaacccccccccccccccaaaaRa
           avaaaaacccccccccaaaaaaa
          a aaRaRaaaaaaaaaaavaaaaaa
              aaa aaaaaaaaaaaaaa
               aa aaaaaa aa
                   aa     a";

const SAUCER: &str = "
 aa             ##
 aa a         =cc cc  cccc c
 aaa          ccc #CCCCC#ccccc   =
  cc aa a   ccxx##CCCCCCC####c
accccccaa   cCxCCxCCCCCCCLCC##ccc
accccxxccccxxCCCCCCCCCCCCCCCCC##cc
     cxxccCxCCCCCyyyyyyyyyCCCCC##cc
    cccccCxCCCCyyyCCCCCCCyyyCCCC##c
    a cccCCLCCyyCCCCOOOCCCCyyCCLC#cc
       cCCCCCCyCCCOOOOOOOCCCyCCCCCCcc
        CCCCCyyCCOOOOOOOOOCCyyCCCCCc
   =   cCCCCCyCCCOOOOOOOOOCCCyCCCCCc
       cCCCCCyyCCOOOOOOOOOCCyyCCCCCcc
      ccCCCCCCyCCCOOOOOOOCCCyCCCCCCcc
      = c#CLCCyyCCCCOOOCCCCyyCCLC#c
  ##   cc##CCCCyyyCCCCCCCyyyCCCC##cc^
        cc##CCCCCyyyyyyyyyCCCCC##cc
         cc##CCCCCCCCCCCCCCCCC##
      #   ccc##CCLCCCCCCCLCC##cc
           cc ####CCCCCCC####cc
        ^     cccc#CCCCC#ccccc    =
                c cc c ccccc     #
                     c";

const SNOWFLAKE: &str = "

               ^
             ^ ^ ^
              ^^^
               ^
            ^^ ^ ^^
      ^       ^^^       ^
    ^^^  ^     ^     ^  ^^^
     ^^  ^     ^     ^  ^^
    ^  ^^^     ^     ^^^  ^
        ^^^    A    ^^^
      ^^   ^^AAAAA^^   ^^
            AAAAAAA
            AAAAAAA
            AAAAAAA
      ^^   ^^AAAAA^^   ^^
        ^^^    A    ^^^
    ^  ^^^     ^     ^^^  ^
     ^^  ^     ^     ^  ^^
    ^^^  ^     ^     ^  ^^^
      ^       ^^^       ^
            ^^ ^ ^^
               ^
              ^^^
             ^ ^ ^
               ^
";

const SHOOTING_STAR: &str = "
aaa aa
     R
 aaccc a a
aaaccc cca
   c ccccc     R
      cccc c  a
     acccc   caa
      aaccccxxcca
          c cxxxcca
         R   ccxxc      R
               c xx  caa
             a    xxxcca      R RaR R
                   cxxxcca aaaaaaaaaaaRa
                   cccxxx  aaaaacccaaaaRa
                   a cccx aaacccccccccaaaa
                      accaaacccxxxxxccca
                    R   aaacccxxxxxxxcccaR
                          accxxxxvv!xxccaaa
                        aaaccxxxvvvvxxccaaR
                        aaaccxxx!vvxxxccaaa
                        aaacccxxxxxxxcccaaa
                         RaacccxxxxxcccaaR
                         aaaacccccccccaaaa
                          aaaaaacccaaaaRa
                           aRaaaaaaaaaRa
                              R RaR  a
";

const CAMP: &str = "

              D
        D  DD HHHHHDDD
        DDDDDDHHHHHDDDDDDD
    DZZZZZDDDDHHHHHDDDDZZZZZD
    DZZZZZDDDDDDDDDDDDDZZZZZD
  D DZZZZZDDBDDDDDDDDDDZZZZZDD
   DDDDDDDDDDDDDDDDDDDDDDDDDDD
  DDDDDDDDDDDRDaaaDDRDDDDDDDDDDD
  DDDDDDDDDDDDaaaaaDDDDDDDDDDDD
 XDDDDDDDDDDDaaa!!aaDDDDDDDDDDDD
 DDDDDDDDDDDDDaaaaaDDDDDDwwDDD
  DDDDDDDDDDDRDaaaDDRDDDDwwDDDD
   DDDDDDDDDDDDDDDDDDDBDDDDDDD
   DDDHHHHHDDDDDDDDDDDDDDDDDDDX
    DDHHHHHDDDDDDDDDDDDDDDDDD=
    DDHHHHHDDDDDDDDDDDDDDDD =
   =   DDDDDDDDDDDDDDD====
    ==  D  DDD DDDDDDD D
         ==    D DD
";

const BIG_DIPPER: &str = "

         PPPPPP^
         PPPPPPP
^PPPPPPyyPPPLPPP
PPPPPPPyyPPPPPPPy
PPPLPPPyyPPPPPPPPPPPPP^
PPPPPPP        yPPPPPPP
^PPPPPP         PPPLPPP
                PPPPPPPy
                ^PPPPPPyPPPPPPP         PPPPPP^
                       yPPPPPPP         PPPPPPP
                        PPPLPPPyyyyyyyyyPPPLPPP
                        PPPPPPPyyyyyyyyyPPPPPPP
                        ^PPPPPP         PPPPPP^
                           yy             yy
                           yyy            yy
                           yyy            yy
                            yy            yy
                          PPPPPPP         yy
                          PPPPPPP      PPPPPPP
                          PPPLPPPyyyyyyPPPPPPP
                          PPPPPPPyyyyyyPPPLPPP
                          ^PPPPPP      PPPPPPP
                                       PPPPPP^
";

const EYE: &str = "
              S           S
          S     MMMMMMMMM     S
             MMMMMyyyyyMMMMM
      S   MMMMMMyyyyyyyyyMMMMMr   S
        MMMMMMyyyeeeeeeeyyyMrMMMM
      MMMMMMMyyeeee~~~eeeeyyMMMMMMM
  S  MrMrMMMMyyeee~~~~~eeeyyMMMMMrMM  S
   rMMMMMMMMyyeee~~~~~~~eeeyyMMMMMMrrM
  MMMMMMrMMryyeee~~~~~~~eeeyyMMMMrMMMMM
MrMrMMMMMMMMyeeee~~~~~~~eeeeyMMMrMMMMMrMM
  rMMMMMMMMMyyeee~~~~~~~eeeyyMMMrMMMMrM
   MMMMMMMMMyyeee~~~~~~~eeeyyrrMMMMMMM
     MrMMMMMMyyeee~~~~~eeeyyMMMMMMMM
      MMMMMMMyyeeee~~~eeeeyyMMMMrMM
        MMMMMMyyyeeeeeeeyyyrrMMMM
          MMMMMMyyyyyyyyyMMMMMM
        S    MMMMMyyyyyMMMMM    S
                MMMMMMMMM
";

const STOLEN_VILLAGE: &str = "

           D DD  D   D
        D DDDDggfggTfD DD
       DDDgggffTggggffgggDDD
      HHHHHHHggggppggfgggggD  D
    DDHHHHHHHggggppggHHHHHHHgDDD
   DDgHHHHHHHggggpgggHHHHHHHggDD
  DDfgHHHHHHHffggpgggHHHHHHHgggDD
 DDgTgggggggggggggpggHHHHHHHggggDD
 DDgggggggggffgggppgfgggggffgTggDD
DDDgggFFFFgfgggggppgggggggggggggDD
 DgggggggggfgggggppggfggfFFFfggggDD
Dppppppppgpgppppppppgppppppggpppppp
 gppppppppgppgppgpppppppgpppppppppp
  DggggfggggggggggfgwwwwwfggggTfD
   DgTgggHHHHHHfffggwwwwwggggggDDD
  DDDggfgHHHHHHgggggwwwwwggTggDDD
   DDDfggHHHHHHggggTgggfggffgDD
     DDDggggggggfTggggggTfgDD
      D D gggggfgggggggggDDD
          DDDDfgggfggDDDDD
          D DDD DDDDD
";

const SWAMP: &str = "

              ,,,    ,
            , ,,, , ,,,,,S
           ,,,,,,,,,,,,,,,%%%
      ,%%%%%,,,,,,,,,,,,%%%%%%%
    ,%%%%%%%%%,,,,,,,,,%%%%%%%%%
     %%%S%%%%%,,,,,,,,,%%%%S%%%% ,
   ,%%%%%SS%%%%,,,,,,,,%%%%%S%%%,
   ,,%%%%%%%%%,,,,,,,,,,%%%%%%%,,,
  ,,,%%%%%%%%%,,,,,,,,,,S,%%%,,,,,,,
 ,,,,S,%%%%%,,,,,,,,,,,,,,,,S,,,,,,,
  ,,,,,,,,,,,,,,,%%%,,,,,,,,,,,,,,,,
 ,,,,,,,,,,,,,,,%%S%%,,,,,,,,,,,,,,
 ,,,,,,,,,,,,,,%%SSS%%,,,,,,,,,,,,,
 ,,,,,,,,,,,,,,,%%%%%,,,,,,,,,,,,,,,
  ,,,,,,,S,,,,,,,%%%,,,,,,,,%,,,,,,
 ,,,,,%%%%%,,,,,,,S,,,,,,%%%%%%%,,,,
  ,,,%%%%%%%,,,,,,,,,,,,%%%%%%%%%,,,
  ,,%%%S%%%%%,,,,,,,,,,%%%%%%%S%%%,
   ,%%%%S%%%%,,,,,,,,,,%%%%%SS%%%%
    %%%%%%%%%,,,,,,,,,,%%%%S%%%%%%
     %%%%%%%,,,,,,,,,,,,%%%%%%%%%
      %%%%%,,,,,,,,,,,,,,%%%%%%%
       ,  ,,,,,,,,,,,,,,,  ,%
           ,,,,,,,,, , ,,
            ,,  , ,, ,
";

const WHIRL: &str = "
                AAA AA AAA
            A A AAAAAA AAAAAA
            AAAAAAAAAAAAAAAAAAA
         AAAAAAAAAA~~~~~~~~AAAA
      AAAAAAAAAA~~~~~~~~~~~~~~~AAAA
      AAAAAAAAAA~~~~~~~~~~~~~~~~~AA
    AAAAAAAAAAA..............~~~~~A
   AAAAAAAAAAA.................~~~~A A
   AAAAAAAAAA....................~~~AA
    AAAAAAAA......................~~~A
  AAAAAAAAA.........~~~~~..........~~
  AAAAAAAAA.........~~~~~~~.........~.AA
 AAAAAAAAA...........AAA~~~~...........A
 AAAAAAAAA.........AcAAAA~~~~..........
 AAAAAAAAA........cccccAAA~~~..........AA
 AAAAAAAAA.......cccccccAA~~~A..........
 AAAAAAAAAA.~~...ccczcccAAA~~A..........A
 AAAAAAAAAA.~~~..cccccccAAAAAAA.........
  AAAAAAAAAA~~~...cccccAAAAAAAA.........
  AAAAAAAAAA~~~~....c.AAAAAAAAA.........
 .AAAAAAAAAAA~~~~...AAAAAAAAAAA.......
   A~AAAAAAAAA~~~~~~~AAAAAAAAA.........
   ~~~AAAAAAAAAA~~~~~AAAAAAAAA.........
  ..~~~AAAAAAAAAAAAAAAAAAAAAA.........
   ..~~~AAAAAAAAAAAAAAAAAAAA..........
    ..~~~~AAAAAAAAAAAAAAAAA..........
    ...~~~~~AAAAAAAAAAAAAA...........
       .~~~~~~~~~~~~~~~~~...........
        . ~~~~~~~~~~~~~~~........ .
        . ....~~~~~~~~.........
            ..................
            .. ......... . .
               . .. .. . .";

const GIANT_BONES: &str = "
                              MM
                            iMM   MM
                    i MM     MM  MM   MM
                     MM     MM   MM  MM
    MMMMMMM          MM MM  MM  MM   MM   MM
  MMMMMMMMMMM       MM  MM  MM  MM  MM   MM
 MMM~~MM~~~MMM      MM MM  MM  MM   MM  MM
 MM~~~~M~~~MMM     MM  MM  MM  MM  MM  MM        M
MMMM~~MM~~~MMMM    MM  MM  MM  MM  MM  MM       M
MMMMMMMMMMMMMMM    MM  MM  MM  MM  MM  MM      M
MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM
MMMMMM~~MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM
 MMMMMMMMMMMMM     MM  MM  MM  MM  MM  MM       MM
 MMMMMMMMMMMMM      MM MM  MM  MM   MM  MM        M
  MMMMMMMMMMM       MM  MM  MM  MM  MM   MM
  i MMMMMMM i        MM MM  MM       MM   MM
    i i i i          MM MM  MM       MM
                      MM MM  MM       MM
                         MM  MM
                        i MM  MM    i
";

const BROKEN_TEMPLE: &str = "

      ####       ###     ~~   ##
      C  C  C C CC CC CC ~~  C C C
    C CCCCCCCCC CCCCCCCCC~~~CCCCCCCCCC
    CClCCClCCCjCCClCCCjCC~~~CClCCClCC
    CCCCCCCCCCCCCCCCCCCCCC~~~CCCCCCCC
   #CCCCCCCCCCCCCCCCCSCCCC~~~CCCCCCCC
   # CABAAAAACCCCCCCCCCCCCC~~CCCCCCCCC
   #CCAAAAAAACjCCCjCCCjCCCj~~~lCCClCC
    CCAAALAAAPPPPPPPPPPPCCPoooPPCPPPCC
    CCAAAAAAACPPPPPPPCPCCPPoooPPPCPPCC
   CCCAAAAAAAPPCPPPPPPCPCPoooPPPPCPPCC
   CCCAAALAAAPPPPPPPPPPPPPoooPPPPPPPC
   #CCAAAAAAACjCCClCCClCCCooCCjCCCjCCC
   # CABAAAAACCCCCCCCCCCCCooCCCCCCCCC
   #CCCCCCCCCCCCCCCCCCCCCC~~CCCCSCCCCC
    CCCCCCCCCCCCCCCCCCCCCC~~CCCCCCCC
   CCCCCCCCCCCCCCCCCCCCCCC~~~CCCCCCCC
    CCjCCCjCCCjCCClCCClCCC~~~CjCCCjCCC
   CCCC CCCCCCCCCCCCCCCCCCC~~~CCCCC CC
   C C   CC CCC C C   C  C ~~~C      C
        ###         ###     ~~   ##
                            ~~~";

const SPLIT_SHIP: &str = "

                    a  a a a
              aaaaaaaaaa aaaa a a
      #############acaaaaacaaaaaa aa
     #CCCCCCCCCCCCCaaaacccacacacaaca
    #CCCCLCCCCCCCCCca#aaaaaaaaRaaaaaaa
    #CACCCCC===CCCCxaaaaaccaacaaaaaaac a
    #CACCCCCCCCCCCCaxaaaaaacaccaacaaRacaa
   a#CACCCCCCCCCCCCaxxa=acaca#caaaaacaaaaa
  aa#CCCCLCCCCCCCCCccxxaaaaaaacacaaaaccaaa
   aa#CCCCCCCCCCCCC#a=xaaacaaaaaacaaaaccaaa
   aaa####CCCC#####acaaxcaaaccaaaaaaaaaaaaa
  accaaaaaccaaaaccaaacaaa#####CCCC#####aaa
    aacacaaaaacaaaacaaaa#CCCCCCCCCCCCC#axa
   aaacaaaaaccaaccacaa=aaCCCCCCCCCLCCC#xxaa
   aaaaacaaaacac##acaaaaaCCCCCCCCCCCCC#!xxa
   a aaaaaaaaccaaaac=ccaaCCCCCCCCCCCCC#!x
     aaaaaaaaaaaacacaa#aaCCCC==CCCCCCC#!xx
      acaaaaccRccaaccacaaCCCCCCCCCLCCC#xx
      a caaacaacaaacaaaaa#CCCCCCCCCCCC# x
         aaaaaaaacaacacaa######CCCC####
            aaaaaaaaaaaaaaaaaaaaaaaa
            a    a aaaaaaaaaaaaa
                     a      a
";

const NEST: &str = "
               ,  ,
            %  ,,,,,,%
          %%%%,,,,,,,%%
        %%%%SS,,,,,,,SS%% %
     %  %,,,,,,,,,,,,,,,,,%%%  S
  SS%% %uuuuu,,,,,,,,,,uuuuu
     %uuuuuuuuu,,,,,,uuuuuuuu
    %uuUuuUuuUuu,,,,uuUuuUuuUu  %
    %uuuuuuuuuuu,,,,uuuuuuuuuu %
  % ,uuuuuuuuuuu,,,,uuuuuuuuuuu%%
  ,,,,uuUuuUuuuuuuuu,uuUuuuuuu,,, ,
,,SS,,,,uuuuuuuuuuuuuu,uuuuu,,,SS,
 ,,,,,,,,,,,uuUuuUuuuuu,,,,,,,,,,,
 ,,,,,,,,,,,uuuuuuuuuuu,,,,,,,,,,,,
,,,,,,,,,,,,uuuuuuuuuuu,,,,,,,,,,,
,SS,,,,uuuuu,uuuuuuuuuuuuuu,,,,SS,
,,,,,uuuuuuuuu,uuuuuuuuuuuuuu,,,,,,
  % uuUuuUuuUuu,,,,uuUuuUuuUuu,%%
     uuuuuuuuuu,,,,uuuuuuuuuuu%%
    uuuuuuuuuuu,,,,uuuuuuuuuuu% %
     u  uuuuuu,,,,,,uuUuuUuuu%
     % uuuuu,,,,,,,,,,uuuuu%%% SS
     % %%,,,,,,,,,,,,,,,,,%%%%
       %% %%SS,,,,,,SS,%%%
              ,,,,,,,%%%
              ,,,,,,,%
               , ,,,";

const GATE_OF_RLYEH: &str = "
       QQQQQQQQQQQQQQQQQQQQQQQQQQQQQ
       QQQQQQQQQQQQQQQQQQQQQQQQQQQQQ
       QQQQQQQQQQ~~~~~~~~~QQQQQQQQQQ
     I QQQQQQQQQQ~~~~~~~~~QQQQQQQQQQ I
       QQQQQQQQ~~~~~~~~~~~~~QQQQQQQQ
       QQQQQQQQ~~~~~~~~~~~~~QQQQQQQQ
      oQQQQQQQQ~~~~~~~~~~~~~QQQQQQQQ oo
  I oooQQQQQQQQ~~~~~~~~~~~~~QQQQQQQQoo  I
      oQQQQQQQQ~~~~~~~~~~~~~QQQQQQQQoo
    oooQQQQQQQQ~~~~~~~~~~~~~QQQQQQQQooo
    oooQQQQQQQQ~~~~~~~~~~~~~QQQQQQQQooo
     ooQQQQQQQQ~~~~~~~~~~~~~QQQQQQQQooo
   IoooQQQQQQQQ~~~~~~~~~~~~~QQQQQQQQoo I
     ooQQQQQQQQ~~~~~~~~~~~~~QQQQQQQQooo
    oooQQQQQQQQ~~~~~~~~~~~~~QQQQQQQQooo
    oooQQQQQQQQ~~~~~~~~~~~~~QQQQQQQQoo
    oooQQQQQQQQ~~~~~~~~~~~~~QQQQQQQQoo
    oooooooooASSAAAAAAAAAAASSAooooooooo
    ooooooIooAAASAAAAAAAAASAAAooIoooooo
     ooooooooAAAAAAAAAAAAAAAAAooooooooo
     ooooooCCSCCooCCCCCCCCCCCSCCoooooo
     ooooIoCCCCCooCCCCCCCCCCCCCCooIoooo
     ooooooCCCCCCCooCCCCCCCCCCCCooooooo
    oooooAAAAAzAAAAAAAAAAAAAzAAAAAooooo
    oooIoAAAAAAAAAAAAAAAAAAAAAAAAAoIoo
    oooooAAAAAAAAAAAAAAAAAAAAAAAAAooooo
CCooCCCCooooCCCCCCCCCCCCCCoooooooooooo
CCooCCCCooooCCCCCCCCCCCCCCoooooooooooo
CCCCCICCCCCCCCCCCCCCCCCCCCoooooooooooIo
CCCCCCCCCCCCCCCCCCCCCCCCCCoooooooooooo
     ooooooooooo CCCCCooCCooooooooooooo
    ooo ooo o zo CCCCCooCC ozoo o oooo
                 CCCCCCCCC";

const THEATER: &str = "
                 #CCCCCCCC
             #####CCCCCCCCCCCC
          ####CCCCCCCCCCCCCCC####
        C##CCCCCCCCCCCCCCCCCCCCC##C
       CCCCCCCCCCoooooooooCCCCCCCCCC
      CCCCCCCCoooooooooooooooCCCCCCCC
     CCCCCCCoooooooooCoooooooooCCCCCCC
    CCCCCCooolooCCCCCCCCCCCooloooCCCCCC
   #CCCCCooooCCCCCCCCCCCCCCCCCooooCCCCC#
  ##CCCCooooCCCCCCoooooooCCCCCCooooCCCC##
  #CCCCoojoCCCCoooooooooooooCCCColooCCCCC
 ##CCCooooCCCCoooooAAAAAoooooCCCCooooCCCCC
 #CCCCoooCCCCooooAAAAAAAAAooooCCCCoooCCCC#
##CCCooooCCCoooozAAAAAAAAAzooooCCCooooCCC##
CCCCCoooCCCCoooAAAAAAAAAAAAAoooCCCCoooCCCCC
CCCCCoooCCCoooAAAAAA~~~AAAAAAoooCCCoooCCCCC
CCCCCoooCCCoooAAAAA~~~~~AAAAAoooCCCoooCCCCC
CCCCCoooCCCoooAAAAAA~~~AAAAAAoooCCCoooCCCCC
CCCCCoooCCCCoooAAAAAAAAAAAAAoooCCCCoooCCCCC
##CCCooooCCCoooozAAAAAAAAAzooooCCCooooCCC##
 #CCCCoooCCCCooooAAAAAAAAAooooCCCCoooCCCC#
 ##CCCooooCCCCoooooAAAAAoooooCCCCooooCCC##
  #CCCCoojoCCCCoooooooooooooCCCColooCCCC#
  ##CCCCooooCCCCCCoooooooCCCCCCooooCCCCC#
   #CCCCCooooCCCCCCCCCCCCCCCCCooooCCCCC#
    CCCCCCooolooCCCCCCCCCCCooloooCCCCCC
     CCCCCCCoooooooooCoooooooooCCCCCCC
      CCCCCCCCoooooooooooooooCCCCCCCC
       CCCCCCCCCCoooooooooCCCCCCCCCC
        C##CCCCCCCCCCCCCCCCCCCCC##C
          ####CCCCCCCCCCCCCCCCCC#
             ######CCCCC####CC
                 C#CCCCC##";

const HARBOR: &str = "
 C CC CC CCCCC CC CC  C CC CC  C CC C CCC  C
  CCCCCCCCCCCQQQQQQQCCCCCCCCCCCCCZZZZZZZCCCCCCC
CCCJJJJJJJCCCQQQQQQQCCCJJJJJJJCCCZZZZZZZCCCCCCC
CCCJJJJJJJCCCQQQQQQQCCCJJJJJJJCCCZZZZZZZCCCCCC
CCCJJJJJJJCCCQQQQQQQCCCJJJJJJJCCCZZZZZZZCCCCC
 CCJJJJJJJCCCCCCCCCCCCCJJJJJJJCCCCCCCCCCCCCCCCC
CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC
  CCCCCCCCCzCCCCCCCCCzCCCCCCCCCzCCCCCCCCCCCCCCC
 CzCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCzC
CCCPPPCPPPPPPPPCPPPPPPPPPCPPPCPCPCCCCPPPCCPCPC
CCCCCCPCPPPCPPPPPCPCPPPCPPPCPPPPPCPPCPPPPPPPPC
 CPPbbbbbPPPPPPPPPPPPbbbbbPPPPCPPPPPPPbbbbbCP C
  ~~bbbbb~~~~~~~~~~~~bbbbb~~~~~~~~~~~~bbbbb~~~~
 ~~~bbbbb~~~~###~~~~~bbbbb~~~~###~~~~~bbbbb~~~~
~ ~~bbbbb~~#######~~~bbbbb~~#######~~~bbbbb~~~
~ ~~bbbbb~~#bbBbb#~~~bbbbb~~#bbBbb#~~~bbbbb~~
~ ~~bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb~~ ~
~~~~bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb~~ ~
 ~~~bbbbb~~#######~~~bbbbb~~#######~~~bbbbb~~ ~
  ~~bbbbb~~~~###~~~~~bbbbb~~~~###~~~~~bbbbb~~~
~ ~~bbbbb~~~~~~~~~~~~bbbbb~~~~~~~~~~~~bbbbb~~ ~
~~~~bbbbb~~~~~~~~~~~~bbbbb~~~~~~~~~~~~bbbbb~~~
~ ~~bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb~~~
  ~~bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb~~
  ~~bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb~~ ~
 ~~~bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb~~ ~
~~~~bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb~~~~
~ ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
~ ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
 ~~ ~  ~ ~  ~~~ ~~   ~  ~ ~ ~    ~~~~~~~~  ~ ~~
~~ ~~ ~~~   ~~  ~  ~~~  ~~~ ~    ~~~    ~~~~ ~~";

const CATHEDRAL: &str = "

           ###############
           #AAAAAAAAAAAAA#
           #AAALAAIAALAAA#
           #AAAAAAAAAAAAA#
           #AABAAAAAAABAA#
           #AAAAAAAAAAAAA#
           #AAAAAAAAAAAAA#
           CCCCCrrrrrCCCC#
           CCCCCrrrrrCCCC#
           CCClCrrrrrClCC#
  ####CC###CCCCCrrrrrCCCCC#########
  CCCCCCCCCCCCCCrrrrrCCCCCCCCCCCCC#
  CCCCCCCCCCCCCCrrrrrCCCCCCCCCCCCC#
 CCCCClCCCCCCClCrrrrrClCCCCCCClCCCCC
 CCCCCCCCCCCCCCCrrrrrCCCCCCCCCCCCCCC
 CCCCCCCCCCCCCCCrrrrrCCCCCCCCCCCCCCC
 CCCCCCCCCCCCCCCrrrrrCCCCCCCCCCCCCCC
 CCCCCCCCCCCCCCCrrrrrCCCCCCCCCCCCCCC
  #CCClCCCCCCCjCrrrrrClCCCCCCClCCC#
  #CCCCCCCCCCCCCrrrrrCCCCCCCCCCCCC#
  ######CC#CCCCCrrrrrCCCCCCC#######
           #CCCCrrrrrCCCC#
           #CCjCrrrrrCjCC#
           #CCCCrrrrrCCCC#
           #CCCCrrrrrCCCCCC
           #CCCCrrrrrCCCCCC
          CCCClCrrrrrClCCCC
          CCCCCCrrrrrCCCCCC
          CCCCCCrrrrrCCCC#
          CCCCCCrrrrrCCCC#
           #CClCrrrrrClCC#
           #CCCCrrrrrCCCC#
           #CCCCrrrrrCCCC#
           #CCCCrrrrrCCCC#
           ###CCrrrrrC####
               CrrrrrC";

const STOPPED_CLOCK: &str = "
                CC  C
          CCC CCCCCCCCCC
         CCCCCMMMMMMMCCCC
       CCCCMMMMMMIMMMMMMCCC
     CCCCMMMMMMMMMMMMMMMMMCC C
    CCCMMMiMMMMMMMMMyMMMiMMMCC
   CCCMMMMMMMCCCCCCCyCMMMMMMMCCC
    CMMMMMMCCCMMMMMyMCCCMMMMMMC
   CMMMMMMCCMMMMMMMyMMMCCMMMMMMCC
 CCCMiMMCCMMMMMMMMMyMMMMMCCMMiMCCC
 CCMMMMMCyyyMMMMMMyyMMMMMMCMMMMMCC
 CCMMMMCMyyyyMMMMMyMMMMMMMMCMMMMC
 CMMMMMCMMyyyyyMMMyMMMMMMMMCMMMMMCC
CCMMMMCCMMMMyyyyyMyMMMMMMMMCCMMMMC
 CMMMMCMMMMMMMyyAAAMMMMMMMMMCMMMMCC
 CMMIMCMMMMMMMMyALAMMMMMMMMMCMIMMCC
CCMMMMCMMMMMMMMMAAAMMMMMMMMMCMMMMCC
CCMMMMCCMMMMMMMMMMMMMMMMMMMCCMMMMCC
CCMMMMMCMMMMMMMMMMMMMMMMMMMCMMMMMCC
 CCMMMMCMMMMMMMMMMMMMMMMMMMCMMMMC
 CCMMMMMCMMMMMMMMMMMMMMMMMCMMMMMC
  CCMiMMCCMMMMMMMMMMMMMMMCCMMiMCCC
  CCMMMMMMCCMMMMMMMMMMMCCMMMMMMCC
    CMMMMMMCCCMMMMMMMCCCMMMMMMC
   CCCMMMMMMMCCCCCCCCCMMMMMMMCCC
     CCMMMiMMMMMMMMMMMMMiMMMC C
      CCCMMMMMMMMMMMMMMMMMCCC
       CCCCMMMMMMIMMMMMMCCC
        CC CCCMMMMMMMCCCCC
           C CCCCCCCCCC C
                C C";

const SLEEPING_FACE: &str = "
                   e
              ee   eeeeee
            eeeeeeeeeeeeeeee
  I       eeeeeoooooooooeeeeee      I
        eeeeoooooooooooooooeee e
      eeeeeoooooooooooooooooeeeee
     eeeeooooAAAAoooooAAAAooooeeee
      eeeoAAAAoooooooooooAAAAoeeee
     eeeoooooooooooooooooooooooeeee
    eeeoooooooooooooooooooooooooee
I   eeeooo~ooooo~ooooo~ooooo~oooeee   I
   eeeeooo~~ooo~~ooooo~~ooo~~oooeee
    eeeoooo~~~~~ooooooo~~~~~ooooeee
     eeooooo~~~ooooooooo~~~oooooeee
    eeeeoooooooooooooooooooooooeeee
     eeeeoooooooooooooooooooooeee
      eeeoooooooooooooooooooooeeee
        eeeoooooooooooooooooeeee
       SeeeSooooSoooSooSoooSeeS
       S eeeSeeoSooSoooSeeSee S
        S   SeeSeeeSeeSeeeSee  S
   z    S  S eeS  S  eSee  S   S   z
       S   S  S   Se   S   S   S
       S  S   S    S   S   S    S
          S    S   S   S    S
               S   S    S
                    S";

const SUNKEN_STREET: &str = "
~~~~~~~~~~            CCCCC
~~~~~~~~~~~oo ooo   ooCCCCC ooo    o o oo    ooo
~~~~~~~~~~ooooooooooooCICCCooooo~o ooooooooooo
~~~~~~~~~~ooooooooooooCCCCCoooS~~~~ooooooooooo
~~~~~~~~oooooJJJJJJJooCCCCCoo~~~~~~~ooNNNNNNNNo
~~~~~HHHHHHooJJJJJJJooCCCCCooZ~~~~~ZooNNNNNNNNo
  oHHHHHHHHooJJJJJJJooCCCCCooZZZ~SZZooNNNNNNNNo
  oHHHHHHHHooJJJJJJJooCCCCCooZZZZZZZooNNNNNNNNo
 ooHHHHHHHHooJJJJJJJooCCCCCooZZZZZZZooNNNNNNNNoo
 oooooooooooooooooooooCCCCCooooooooooooooooooooo
  oooooooooozoooooooozCCCCCozoooooooozoooooooooo
PoPoPPPPPooPPPPPPPPPPPCCCCCPPoPPPPoPoPPPPoPPPPPPP
oPPPoPoPPPPPoPPPoPPPPoCCCCCPoPPPPPPPPPPPooPPPPPPP
oPPPPPPPPoPPPPPoPPPoPPCCCCCPPPPPPPPoPPPoPPPoPPPPP
PPPPPooPPPPPPPPPPPPPPPCCCCCPPPPPoPPPoPoPPPPPPPPPP
PoPoPPPPPPPPPPPPoPPPPPCCCCCPPPPPoPPooPPPPPPPPPPPP
 oooooooooooooooooooooCCCCCoooooooooooooooooooo
   ooooooooozoooooooozCCCCCozooooooooooooooooooz
  ooZZZZZZZoooooooooooCCCCCooHHHHHHHHoooJJJJJJo
   oZZZZZZZooQQQQQQQooCCCCCooHHHHHHHHoooJJJJJJo
  ooZZZZZZZooQQQQQQQooCCCCCooHHHHHHHHoooJJJJJJo ~
  ooZZZZZZZooQQQQQQQooCCCCCooHHHHHHHHoooJJ~~~~~~~
 ooooooooooooQQQQQQQooCCCCCooHHHHHHHHooo~~~~~~~~~
  oooooooooooQQQQQQQooCCCCCoooooooooooo~~~~~~~~~~
  ooooo o  oooo ooooooCCCICooooooooooo~~~~~~~~~~~
 ooooo     o  o   ooo CCCCC o     o oS~~~~~~~~~~~
                      CCCCC          ~~~~~~~~~~~~";

const BONE_TOWERS: &str = "
                  occccc o
              oo ooccccc    o
              IIIoooccccooIII
          oIIIooooooccccoooooIII
          IIooooooocooccoooooooIIoo
       ooIIoooooooocooccooooooooIIoo
      ooIoooooooooooccccooooooooooIoo
     ooIIoooooooooooccccooooooooooIIo
     oooooooooooooooccccoooooooooooo
     oooooooooIIIoooccccooIIIooooooooo
    oooooooIIIooooooccccoooooIIIoooooooo
    ooooooIIooooooooccccoooooooIIooooo
   ooooooIIoooooooocooccooooooooIIoooooo
   oooooIoooooooooocooccooooooooooIooooo
   ooooIIoooooooooocooccooooooooooIIooooo
 ooooooIooooooooooocooccoooooooooooIooooo
 ooooooIooooooIIIoocooccooIIIooooooIoooooo
 ooooooooooIIIooooocooccoooooIIIoooooooooo
  ooooooooIIooooooocccccoooooooIIooooooooo
  oooooooIIoooooooocccccooooooooIIooooooo
 oooooooIoooooooooocccccooooooooooIoooooooo
   ooooIIoooooooooocccccooooooooooIIooooo
  oooooIooooooooooocccccoooooooooooIoooo
  oooooIooooooIIIoocccccooIIIooooooIoooooo
 ooooooIoooIIIooooocccoooooooIIIoooIoooooo
  ooooooooIIooooooocccoooooooooIIooooooo
   ooooooIIoooooooocccooooooooooIIooooooo
   oooooIoooooooooocccooooooooooooIoooooo
  oooooIIoooooooooocccooooooooooooIIoooo
    oooIooooooooooocccoooooooooooooIooo
   ooooIooooooIIIoocccccooIIIooooooIooo
     ooooooIIIooooocccccoooooIIIooooooo
      ooooIIooooooocccoooooooooIIooooo
      oooIIoooooooocccooooooooooIIooo
      ooIoooooooooocccccooooooooooIoo
        ooooooooooocccccoooooooooooo
        ooooooooooocccccooooooo oo
            ooooooocccccooooooo
            o ooooocccoooooooo
              ooooocccooooooo
                 ooooocc o";

const MOON_POOL: &str = "
                                M
                            MMMMMMMMM
                          MMMMMMAMMMMMM
                         MMMAAAAAAAAAMMM
                       LMMMAAAAAAAAAAAMMML
                       MMMAAAA~~~AAAAAAMMM
                       MMAAAA~~~AAAAAAAAMM
 l    l    j    l    lMMAAAA~~~AAAAAAAAAAMM
                      MMAAA~~~~AAAAAAAAAAMM
CCCCCCCCCoCCCCCCCoCCCoMMAA~~~~~AAAAAAAAAAMM
CoCCCCCCCCCoCCooCCCCCCMMAA~~~~~AAAAAAAAAAMM
CoCCCCCCCCCCCoCCCCCoCMMAAA~~~~~AAAAAAAAAAAM
CCCCCCCCCCCCCoCCoCCCooMMAA~~~~~AAAAAAAAAAMM
CCCoCCCCCCCoCCCCCCCoCCMMAA~~~~~~AAAAAAAAAMM
                      MMAAA~~~~~~~AAA~AAAMM
 l    l    j    l    jMMAAAA~~~~~~~~~AAAAMM
                       MMAAAA~~~~~~~AAAAMM
                       MMMAAAA~~~~~AAAAMMM
                       LMMMAAAAAAAAAAAMMML
                         MMMAAAAAAAAAMMM
                          MMMMMMAMMMMMM
                            MMMMMMMMM
                                M";

const HOUSE_OF_ROOMS: &str = "
###CCCC#######CCCC######CCCC######CCCC###
#CCCCCCCCC#CooCCCCCC#CooCCCCCC#CCCCCCCCC#
#CCCCCooCC#oCCCCCCCC#CCCCCCCCC#CCCCCooCC#
#CCCCCooCC#oCCCCCCCC#CCCCCCCCC#CCCCCooCCC
CCCCCCCCooCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC
CCCCCLCCooCCCCCCCCCCCCCCCICCCCCCCCSSCCCCC
CCCCCCCCCCCCCCCzCCCCCCCCCCCCCCCCCCCCSCCCC
CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC#
#CCCCCCCCC#CooCCCCCCCCCCCCCCCC#CCCCCCCCC#
#CCCCCCCCC#CooCCCCCCCCCCCCCCCC#CCCCCCCCC#
####CCCC#####CCCC#CCCCCCCCC######CCCC####
#oCCCCCCCC#CCCCCCCCCCCCCCCooCC#CCCCCCCCC#
#CCCCCCCCC#CCCCCCCCCCCCCCCCCCC#CCCCCCCCC#
CCCCCCCCCC#CCCCCCCCC#CCCCCCCCC#CCCCCCCCCC
CCCCCCCCCCCCCCCCooCCCCCCCCCCCCCCCCCCCCooC
CCCCCzCCCCCCCCCCooCCCCCCCCCCCCCCCCCzCCooC
CCCCCCCCCCCCCCCSCCCCCCCCCCCCCCCCCCCCCCCCC
#CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC#
#CCCooCCCC#oCCCCCCCC#oCCCCCCCCCCCCCCCCCC#
#CCCooCCCCCCCCCCCCCC#oCCCCCCCCCCCCCCCCCC#
####CCCCCCCCC#CCCC######CCCCCCCCCCCCC####
#CCCCCCCCCCCCCCCCCCC#CCCCCCCCCCCCCCCCCCC#
#CCCCCCCCC#CCCCCCCCC#CCCCCCCCC#CCCCCCCCC#
CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC#
CCCCCCCCCCCoCC~~~CCCCCCCCCCCCCCCCCCCCCCCC
CCCCC^CCCCCoC~~~~~CCCCCCCLCCCCCCCCCCCCCCC
CCCCoo^CCCCCCC~~~CCCCCCCCCCCCCCCCCCICCCCC
#CCCooCCCC#CCCCCCCCC#CCCCCCCCC#CCCCCCCCCC
#CCCCCCCCC#CCCooCCCC#CCCCCCCCC#oCCCCCCCC#
#CCCCCCCCC#CCCooCCCC#CCCCCCCCC#oCCCCCCCC#
####CCCC######CCCC######CCCC######CCCC###";

const ZIGGURAT: &str = "
ooooo     oo  o PPPPP  oo oooooo oo
ooooooooooooo ooPPPPPoooo ooooooooo
ooooooooooooooooPPPPPooooooooooooooo
ooo#########CC#CPPPPPC############ooo
 oo#CCCCCCCCCCCCPPPPPCCCCCCCCCCCCCoo
ooo#CCCCCCCCCCCCPPPPPCCCCCCCCCCCCCooo
 oo#CCIAAAAAAAAAPPPPPAAAAAAAAAICC#o
 oo#CCAAAAAAAAAAPPPPPAAAAAAAAAACC#oo
 oo#CCAAAAAAAAAAPPPPPAAAAAAAAAACC#ooo
ooo#CCAAAC#####CPPPPPC##CC##AAACC#o
 oo#CCAAA#CCCCCCPPPPPCCCCCC#AAACC#ooo
ooo#CCAAA#CCCCCCPPPPPCCCCCC#AAACC#oo
ooo#CCAAA#CCAzAAPPPPPAAzACC#AAACC#ooo
 ooCCCAAACCCAAAAPPPPPAAAACCCAAACCCoo
PPPPPPPPPPPPPPPLMMMMMLPPPPPPPPPPPPPPP
PPPPPPPPPPPPPPPMMMMMMMPPPPPPPPPPPPPPP
PPPPPPPPPPPPPPPMMM^MMMPPPPPPPPPPPPPPP
PPPPPPPPPPPPPPPMMMMMMMPPPPPPPPPPPPPPP
PPPPPPPPPPPPPPPLMMMMMLPPPPPPPPPPPPPPP
oooCCCAAACCCAAAAPPPPPAAAACCCAAACCCoo
 oo#CCAAA#CCAzAAPPPPPAAzACC#AAACC#oo
ooo#CCAAA#CCCCCCPPPPPCCCCCC#AAACC#ooo
ooo#CCAAA#CCCCCCPPPPPCCCCCC#AAACCCooo
ooo#CCAAA#####CCPPPPPC######AAACCCooo
 oo#CCAAAAAAAAAAPPPPPAAAAAAAAAACC#ooo
 oo#CCAAAAAAAAAAPPPPPAAAAAAAAAACC#ooo
 oo#CCIAAAAAAAAAPPPPPAAAAAAAAAICCCooo
ooo#CCCCCCCCCCCCPPPPPCCCCCCCCCCCCCooo
ooo#CCCCCCCCCCCCPPPPPCCCCCCCCCCCC#ooo
ooo###CCCC#####CPPPPPC##CC########oo
ooooooooooooooooPPPPPooooooooooooooo
 oooooooooooooooPPPPPoooooooooooooo
oo oo o    o o oPPPPP o ooo o oooo";

const STARDUST_SCRAPS: &[&str] = &[
    HULL,
    CRYSTAL_RING,
    FALLEN_CLOUD,
    LANTERN_YARD,
    CAIRNS,
    GOLD_STAR,
    JADE_POND,
    LOST_COURT,
];
const WARPED_SCRAPS: &[&str] = &[
    WHEAT_FIELD,
    BAMBOO_GROVE,
    LOTUS_POOL,
    EMBERS,
    WATCHING_EYE,
    HOLLOW,
    RIBS,
    LILY_BED,
];
const CITY_SCRAPS: &[&str] = &[
    EMPTY_DOOR,
    TOWER_RING,
    SUNK_HOUSE,
    STEPS,
    FALLEN_WALL,
    IDOL,
    OBELISKS,
    DRY_FOUNTAIN,
    LAST_MARKET,
];

#[rustfmt::skip]
const STARDUST_CRUMBS: &[&str] = &[
    "\nR\n RR",
    "\n aa\naRaa\n aa",
    "\n^  c\n ^cc\n  c^",
    "\n uu\nuUuu\n uuu",
    "\n cc\ncccc\n cRc",
    "\n yy\nyLyy\n yy",
    "\n#CC\nCCCC\n CC=",
    "\n^^\n ^^",
    "\nCCC\nCjCC\n CC",
];

#[rustfmt::skip]
const WARPED_CRUMBS: &[&str] = &[
    "\nSS\n S",
    "\n ..\n.^..\n ..^",
    "\n MMM\nMMMMM\n MiM",
    "\n kk\nkvkk\n kkk",
    "\n qq\nqrrq\nqrzq\n qq",
    "\n hh\nhhhh\nhhXh",
    "\n uu\nuuUu\n uu",
    "\n rrr\nrrSrr\n rr",
    "\n 33\n3223\n 33",
    "\n gg\ngggg\ngXgg\n gg",
];

#[rustfmt::skip]
const CITY_CRUMBS: &[&str] = &[
    "\n####\n   #",
    "\nCCCC\nCIICC\nCCCC",
    "\n CC\nCzCC\nCCC",
    "\n#CCC\n#CCC\n##C",
    "\n AAA\nAAAAA\nAAIAA\n AAA",
    "\nl  j\nCCCC\nCCCCC\nj  l",
    "\n ,,,\n,,S,,\n ,,,",
    "\n cccc\nccBcc\n ccc",
    "\n##  ##\n#    #",
    "\nCCjCC\nCCCC",
    "\n rr\nrIrr\n rrr",
];

const HULL: &str = "
   CC##
 =CCCCC#  =
 CCCxCCC
#CCCCxCC
#CCxCCC =
  CCCC
   ##  c";

const CRYSTAL_RING: &str = "
    ^^  ^
  ^......^
  ..cccc..^
 ^..cAAc..
 ^..cAAc..^
  ..cccc..^
  ^......
    ^  ^^";

const FALLEN_CLOUD: &str = "
   uuuuU
 uuuMMuuu
UuuMMMMuuu
 uuMiMMiMuU
  uuMMMMuu
 Uuuuuuuu
    uuU";

const LANTERN_YARD: &str = "
   t tttt
 tt6ttt6tt
 ttttttttt
tttt33tttt
 ttt33ttttt
 tt6ttt6tt
  ttttt t";

const CAIRNS: &str = "
  R      R
    aaaa
  aaRaaaa  R
 aaaaaaRaa
  aaaaaaa
R   aRaa
         R";

const GOLD_STAR: &str = "
      y
      y
     yyy
     yyy
 yyyyyyyyyyy
yyyyyyLyyyyyy
 yyyyyyyyyyy
     yyy
     yyy
      y
      y";

const JADE_POND: &str = "
    eeee
  eeeeeeee
 eee%%%%eee
eee%%%%%%eee
eeee%%%%%eee
 eeee%%%eee
  eeeeeeLe
    eee";

const LOST_COURT: &str = "
  CCCC CC
lCCCCCCCCCl
 CCCCCCCCC
jCCC CCCCCl
 CCCCCCCC
lCCCCCCCCCj
  CCC CCC";

const WHEAT_FIELD: &str = "
   hhhh hh
 hhhhhhhhhh
hhh==hhhhhhh
hhhhhhhhXhhh
 hhhhhhhhhh
 hhXhhh==hhh
  hhhhhhh
     hh";

const BAMBOO_GROVE: &str = "
   33  333
 332222333
 32222233333
 3222333322
  333333222
 33332222233
   3322233
    33 33";

const LOTUS_POOL: &str = "
   yyyyyyy
 yyyyyyyyyyy
 yLy%%%%%yLy
yyyy%%%%%yyyy
 yyy%%%%%yyy
 yLyyyyyyyLy
  yyyyyyyyy
    y yyy";

const EMBERS: &str = "
    kkkkk
 kkkkxxkkk
 kvkx!!xkkv
kkkkx!!!xkkk
  kkxx!xkkk
 kvkkxxkkvk
   kkk kk";

const WATCHING_EYE: &str = "
    MMMMMM
 MMMyyyyyyMMM
MMMyyy~~yyyMMM
MMMyyy~~yyyMMMM
 MMMyyyyyyMMM
    MMMMMM
 S          S";

const HOLLOW: &str = "
   SS    SS
  S,,,,,,,,S
 S,,AAAAAA,,S
  ,,AAAAAA,,
  ,,AAAAAA,,
  ,,AAAAAA,,
 S,,AAAAAA,,S
  S,,,,,,,,S
   SS    SS";

const RIBS: &str = "
     M   M   M
   MM  MM  MM
  MM  MM  MM
~MMMMMMMMMMMMM
MMMMMMMMMMMMMMMM
~MMMMMMMMMMMMM
  MM  MM  MM
   MM  MM  MM
     M   M   M";

const LILY_BED: &str = "
   qqqq qq
 qqqrrrrqqq
qqrrzrrzrrqq
qqrrrrrrrrq
 qrrrrrrrrqq
qqrrzrrzrrqq
 qqqrrrrqqq
   qq qqq";

const EMPTY_DOOR: &str = "
   ########
   #~~~~~~#
   #~~~~~~#
   #~~~~~~#
   #~~~~~~#
   CCCCCCCC
  zCCCCCCCCz
   CC CCC C";

const TOWER_RING: &str = "
   I  o  I
 I  ccccc  I
  cccAAAccc
 occAAAAAcco
  cccAAAccc
 I  ccccc  I
   I  o  I";

const SUNK_HOUSE: &str = "
  o~~~~~~o
 ~~~QQQQ~~~
~~QQQQQQQ~~
oQQQQQQQQo
oQQQQQQQQo
 cccccccc
 zcccccccz";

const STEPS: &str = "
CCCCCCCCCCCC
CCCCCCCCCCCC
 AAAAAAAAAA
 AAAAAAAAAA
  CCCCCCCC
  CClCClCC
    AAAA
    AAAA";

const FALLEN_WALL: &str = "
#####  ###
#CCCCCCC #
#CjCCoCCC
 CCCCCCC #
 CoCCjCCC#
#CCCCCCCC#
###  ####";

const IDOL: &str = "
  ooqqqqoo
 oqqqrrqqqo
 qqzrrrrzqq
qqqrrIIrrqqq
 qqrrrrrrqq
 oqqqrrqqqo
  ooqqqqoo";

const OBELISKS: &str = "
 CCCCCCCCCCC
CCICCCICCCICC
CCCCCCCCCCCC
 CCCCAAACCCCC
CCCCCAAACCCC
CCCCCCCCCCCCC
CCICCCICCCICC
 CCCC CCCCC";

const DRY_FOUNTAIN: &str = "
   CCCCCC
  CCCCCCCC
 C##CCCC##C
CC#,,,,,,#CC
CCC,,SS,,CCC
CCC,,SS,,CCC
CC#,,,,,,#CC
 C##CCCC##C
  CCCCCCCC
   CCCCCC";

const LAST_MARKET: &str = "
  cccccccccc
BcccccccccccB
cQQQQcccJJJJc
cQQQQcccJJJJc
cQQQQcccJJJJc
 ccccczcccccc
ccccccccccccc
cJJJJcccQQQQc
cJJJJcccQQQQc
cJJJJcccQQQQc
 cccccccccccB";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{ZONES, zone_at};

    fn zone_beyond_the_east(steps: i32) -> &'static str {
        let zone = zone_at(INNER.right + steps, 0).expect("space has zones everywhere");
        &ZONES.zones[zone].name
    }

    #[test]
    fn belts_end_where_the_zones_do() {
        assert_eq!(zone_beyond_the_east(1), "별가루 벌판");
        assert_eq!(zone_beyond_the_east(STARDUST_END), "별가루 벌판");
        assert_eq!(zone_beyond_the_east(STARDUST_END + 1), "일그러진 땅");
        assert_eq!(zone_beyond_the_east(WARPED_END), "일그러진 땅");
        assert_eq!(zone_beyond_the_east(WARPED_END + 1), "잠든 도시");
    }

    #[test]
    fn mirror_town_stands_clear() {
        let taken = SIGHTS.iter().map(|sight| sight.rect).chain(fixed_places());
        for rect in taken {
            let hit = rect.cells().find(|&(x, y)| MIRROR_TOWN.contains(x, y));
            assert_eq!(hit, None, "something stands in the mirrored town");
        }
        assert_eq!(TOWN.rows().count(), MIRROR_TOWN.height() as usize);
    }

    #[test]
    fn every_scrap_is_in_the_legend() {
        let scraps = [STARDUST_SCRAPS, WARPED_SCRAPS, CITY_SCRAPS];
        let crumbs = [STARDUST_CRUMBS, WARPED_CRUMBS, CITY_CRUMBS];
        for art in scraps.into_iter().chain(crumbs).flatten() {
            for (_, _, symbol) in Picture::new(0, 0, art).symbols() {
                let known = LEGEND.iter().any(|(key, _)| *key == symbol);
                assert!(known, "{symbol} is not in the legend:{art}");
            }
        }
    }

    /// 부스러기는 작아서 가까이에 같은 것이 있으면 베낀 티가 난다.
    #[test]
    fn the_same_crumb_is_never_half_a_screen_away() {
        let spots = scattered(CRUMBS, CRUMBS_EVERY).map(|(x, y, _)| (x, y, crumb_at(x, y)));
        let spots: Vec<_> = spots.collect();
        for (index, &(x, y, crumb)) in spots.iter().enumerate() {
            for &(ox, oy, other) in &spots[..index] {
                let near = (x - ox).abs() <= 17 && (y - oy).abs() <= 10;
                assert!(!near || crumb != other, "({x}, {y}) and ({ox}, {oy})");
            }
        }
    }

    /// 허공이 좁으면 건너편의 몬스터에게 맞기만 한다.
    #[test]
    fn the_void_is_too_wide_to_shoot_across() {
        let mut thin = vec![false; WHOLE];
        for (x, y) in Rect::new(200, -300, 203, -200).cells() {
            thin[at(x, y)] = true;
        }
        assert!(without_thin(&thin, VOID_WIDTH).iter().all(|on| !on));
        for (x, y) in Rect::new(200, -300, 220, -200).cells() {
            thin[at(x, y)] = true;
        }
        assert!(without_thin(&thin, VOID_WIDTH)[at(210, -250)]);
    }
}
