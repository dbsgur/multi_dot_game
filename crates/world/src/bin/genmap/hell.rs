//! 두 지옥. 위는 불타는 땅, 아래는 황천길이다. 용암 강이 경계에서 식어 검은 강이 된다.

use crate::canvas::tile::*;
use crate::curve::Distance;
use crate::land::{Land, Plot};
use crate::layout::{Realm, Rect, Yard};
use crate::noise::{chance, patches};
use crate::picture::Picture;
use crate::wild::shore;

// 무작위 값마다 다른 시드. `patches`는 다음 번호까지 쓴다.
const BORDER: u32 = 4000;
const HEAT: u32 = 4010;
const VEIN: u32 = 4015;
const MEADOW: u32 = 4020;
const BANK: u32 = 4030;
const ROADSIDE: u32 = 4035;
const THICKET: u32 = 4040;
const CLUMP: u32 = 4045;
const CRAGGY: u32 = 4050;
const GAP: u32 = 4055;
const ASHES: u32 = 4060;
const RAGGED: u32 = 4062;
const ALLEY: u32 = 4070;
const REEF: u32 = 4065;

/// 황천길의 맨 윗줄. `zones.json`과 같다.
const YELLOW_SPRINGS: i32 = 312;
/// 문에서 문까지의 길 한가운데.
const LANE: f32 = 113.5;

/// 북서쪽 용암에서 나와, 황천길을 가로질러 동쪽 끝으로 흐른다.
#[rustfmt::skip]
const RIVER: &[(i32, i32)] = &[
    (54, 256), (51, 266), (56, 275), (52, 285), (42, 292), (38, 301), (43, 311), (40, 323),
    (29, 331), (24, 341), (32, 351), (46, 354), (60, 349), (74, 346), (88, 351), (100, 360), (113, 363),
    (128, 361), (141, 355), (155, 354), (168, 358), (181, 365), (194, 362), (204, 352), (207, 341),
    (217, 332), (231, 332), (243, 338), (256, 336),
];

/// 용암 못과, 검은 강이 넓어지는 곳. 가운데와 반지름.
const PONDS: &[(i32, i32, f32)] = &[
    (18, 283, 7.5),
    (74, 302, 4.0),
    (170, 272, 4.5),
    (140, 287, 2.5),
    (237, 299, 8.5),
    (242, 271, 3.0),
    (24, 338, 6.0),
    (86, 353, 4.5),
    (174, 364, 5.0),
    (206, 355, 5.0),
];

/// 널다리. 왼쪽, 위, 오른쪽, 아래. 문에서 문까지의 길이 강을 건너는 곳이 맨 앞이다.
const BRIDGES: &[Rect] = &[
    Rect::new(111, 359, 116, 367),
    Rect::new(36, 320, 46, 323),
    Rect::new(65, 342, 68, 353),
    Rect::new(159, 349, 162, 360),
    Rect::new(200, 344, 211, 347),
    Rect::new(231, 327, 234, 338),
];

/// 사람이 다녀 난 길. 용암 강에서는 식은 바위가 되고 검은 강에서는 다리로 이어진다.
#[rustfmt::skip]
const TRAILS: &[&[(i32, i32)]] = &[
    // 불타는 땅
    &[(112, 287), (100, 290), (88, 288), (74, 289), (62, 284), (52, 281), (42, 276), (28, 270)],
    &[(40, 276), (31, 286), (28, 297), (24, 308), (26, 318), (40, 322), (54, 322), (70, 325)],
    &[(116, 287), (130, 291), (146, 291), (160, 289), (176, 285), (190, 282), (206, 279)],
    &[(213, 284), (209, 300), (205, 312), (195, 321), (178, 320)],
    // 황천길
    &[(97, 320), (84, 322), (72, 327), (67, 337), (67, 354), (61, 364), (52, 370), (25, 370), (16, 378)],
    &[(178, 320), (190, 328), (196, 338), (206, 346), (216, 350), (222, 354)],
    &[(56, 369), (70, 374), (92, 372), (111, 376)],
    &[(116, 372), (126, 369), (142, 368), (160, 372), (176, 376), (200, 376), (216, 370)],
    &[(161, 345), (161, 362), (160, 372)],
    &[(232, 326), (230, 320), (222, 313), (213, 309), (206, 306)],
    &[(232, 338), (232, 346)],
];

/// 가시 바위 능선.
#[rustfmt::skip]
const RIDGES: &[&[(i32, i32)]] = &[
    &[(58, 296), (68, 293), (80, 295), (92, 301)],
    &[(6, 297), (14, 300), (22, 296)],
    &[(130, 272), (138, 276), (147, 274)],
    &[(181, 271), (187, 274), (188, 279)],
    &[(222, 311), (232, 314), (246, 311)],
    &[(28, 262), (32, 266), (40, 268)],
];

/// 숲. 가운데, 반지름, 우거진 정도. 바닥에 따라 붉은 고목이나 칼나무가 선다.
#[rustfmt::skip]
const GROVES: &[(i32, i32, f32, f32)] = &[
    // 불타는 땅
    (155, 279, 14.0, 1.1), (14, 306, 13.0, 1.0), (88, 306, 10.0, 1.1), (60, 305, 9.0, 1.0),
    (224, 302, 10.0, 1.0), (188, 310, 10.0, 1.0), (36, 284, 7.0, 0.9), (246, 284, 7.0, 0.9),
    // 황천길
    (16, 388, 20.0, 1.1), (82, 387, 21.0, 1.2), (180, 386, 25.0, 1.2), (239, 386, 15.0, 1.1), (140, 392, 10.0, 0.9),
    (13, 336, 10.0, 1.1), (52, 337, 11.0, 1.1), (88, 366, 10.0, 1.0), (186, 346, 9.0, 1.0), (244, 322, 9.0, 1.0),
    (142, 350, 9.0, 0.9), (190, 326, 8.0, 0.9),
];

pub struct Hell {
    river: Distance,
    trail: Distance,
    ridge: Distance,
}

impl Hell {
    pub fn new() -> Self {
        let area = Realm::Hell.area();
        Self {
            river: Distance::within(area, &[RIVER]),
            trail: Distance::within(area, TRAILS),
            ridge: Distance::within(area, RIDGES),
        }
    }

    /// 용암이나 검은 강이 닿는 곳까지의 거리. 잠긴 칸은 음수다.
    fn shore(&self, x: i32, y: i32) -> f32 {
        let wave = patches(BANK, x, y, 8.0);
        let river = self.river.at(x, y) - 2.7 - 1.3 * wave;
        // 불타는 땅의 길은 식어 굳은 바위를 밟고 강을 건넌다.
        let river = if is_far(x, y) || by_bridge(x, y, 5) {
            river
        } else {
            river.max(3.4 + wave - self.trail.at(x, y))
        };
        let ponds = PONDS.iter().map(|&pond| shore(pond, x, y) - 1.8 * wave);
        ponds.fold(river, f32::min)
    }

    /// 숲이 얼마나 우거졌는지.
    fn thicket(&self, x: i32, y: i32) -> f32 {
        let swell = |&(cx, cy, radius, amount): &(i32, i32, f32, f32)| {
            let (dx, dy) = ((x - cx) as f32, (y - cy) as f32);
            amount * (1.0 - (dx * dx + dy * dy) / (radius * radius)).max(0.0)
        };
        GROVES.iter().map(swell).sum::<f32>() + 0.35 * patches(THICKET, x, y, 14.0)
    }

    /// 숲은 작은 덤불들로 되어 있어 어디로든 빠져나갈 틈이 있다.
    fn is_wooded(&self, x: i32, y: i32) -> bool {
        const SPAN: i32 = 6;
        // 노이즈가 0인 선은 끊기지 않고 이어져, 붙어 버린 덤불 사이를 가른다.
        if patches(ALLEY, x, y, 11.0).abs() < 0.16 {
            return false;
        }
        let row = y.div_euclid(SPAN);
        let ragged = 0.6 + 0.7 * chance(RAGGED, x, y);
        (row - 1..=row + 1).any(|row| {
            // 줄마다 어긋나게 놓아 바둑판으로 보이지 않게 한다.
            let shift = (chance(CLUMP, row, 0) * SPAN as f32) as i32;
            let column = (x - shift).div_euclid(SPAN);
            (column - 1..=column + 1).any(|column| {
                let at = |seed: u32| (chance(seed, column, row) * SPAN as f32) as i32;
                let (cx, cy) = (
                    column * SPAN + shift + at(CLUMP + 1),
                    row * SPAN + at(CLUMP + 2),
                );
                let size = 0.8 + 1.6 * chance(CLUMP + 3, column, row);
                let (dx, dy) = ((x - cx) as f32, (y - cy) as f32);
                dx * dx + dy * dy < size * size * ragged && self.thicket(cx, cy) > 0.35
            })
        })
    }

    /// 황천길의 길가에 혼불 등을 줄지어 세운다.
    fn light_the_way(&self, plot: &mut Plot) {
        const APART: i32 = 7;
        let mut lamps: Vec<Rect> = Vec::new();
        for y in (348..=384)
            .step_by(6)
            .filter(|&y| BRIDGES[0].distance(113, y) > 1)
        {
            lamps.extend([109, 118].map(|x| Rect::new(x, y, x, y)));
        }
        for (x, y) in plot.cells().filter(|&(x, y)| is_far(x, y)) {
            let beside = (2.4..3.4).contains(&self.trail.at(x, y));
            let clear = plot.free(x, y) && self.shore(x, y) > 2.0 && !by_bridge(x, y, 1);
            if beside && clear && lamps.iter().all(|lamp| lamp.distance(x, y) >= APART) {
                lamps.push(Rect::new(x, y, x, y));
            }
        }
        for lamp in lamps {
            plot.fill(lamp, WISP_LANTERN);
        }
    }
}

/// 황천길의 바닥이 깔리는지. 불타는 땅이 바깥쪽으로만 번진다.
fn is_far(x: i32, y: i32) -> bool {
    y - ((patches(BORDER, x, y, 18.0) + 1.0) * 5.0) as i32 >= YELLOW_SPRINGS
}

fn by_bridge(x: i32, y: i32, reach: i32) -> bool {
    BRIDGES.iter().any(|bridge| bridge.distance(x, y) <= reach)
}

fn pool_at(x: i32, y: i32) -> u8 {
    if is_far(x, y) { BLACK_RIVER } else { LAVA }
}

impl Land for Hell {
    fn soil(&self, x: i32, y: i32) -> u8 {
        let edge = 0.8 * patches(ROADSIDE, x, y, 4.0);
        let on_lane = (x as f32 - LANE).abs() < 3.6 + edge;
        let on_trail = self.trail.at(x, y) < 1.4 + edge;
        if is_far(x, y) {
            let bank = if self.shore(x, y) < 4.0 { 0.35 } else { 0.0 };
            let blooms = patches(MEADOW, x, y, 17.0) + bank > 0.0;
            return if blooms && !on_lane && !on_trail {
                SPIDER_LILY
            } else {
                BLOOD_SOIL
            };
        }
        if on_lane || on_trail {
            return DIRT;
        }
        // 막는 띠의 용암이 시작하는 곳.
        let rim = Realm::Hell.area();
        let rim = (y - rim.top - 9)
            .min(x - rim.left - 6)
            .min(rim.right - 6 - x) as f32;
        let near = self.shore(x, y).min(rim) < 2.0 + 2.0 * patches(HEAT, x, y, 5.0);
        let vein = patches(VEIN, x, y, 12.0).abs() < 0.05 || patches(ASHES, x, y, 9.0) > 0.45;
        if near || vein { CRACKED_BASALT } else { BASALT }
    }

    fn plant(&self, plot: &mut Plot) {
        for (x, y) in plot.cells() {
            if self.shore(x, y) < 0.0 {
                plot.set(x, y, pool_at(x, y));
            }
        }
        for &bridge in BRIDGES {
            plot.fill(bridge, BRIDGE);
        }
        for (x, y) in plot.cells() {
            let far = is_far(x, y);
            let kept = !plot.free(x, y) || by_bridge(x, y, 3) || far != is_far(x, y + 2);
            if kept || self.trail.at(x, y) < 3.5 || self.shore(x, y) < 2.5 {
                continue;
            }
            let gap = patches(GAP, x, y, 8.0) < -0.25;
            if self.ridge.at(x, y) < 1.2 + 0.8 * patches(CRAGGY, x, y, 6.0) && !gap {
                plot.set(x, y, if far { SWORD_TREE } else { THORN_ROCK });
                continue;
            }
            if self.is_wooded(x, y) {
                plot.set(x, y, if far { SWORD_TREE } else { CHARRED_TREE });
            }
        }
        self.light_the_way(plot);
    }

    fn sights(&self) -> &[Picture] {
        SIGHTS
    }

    fn haven(&self, plot: &mut Plot, yard: &Yard) {
        let [_, _, side, _] = yard.gates;
        for (x, y) in yard.rect.cells() {
            let on_street = (side.top..=side.bottom).contains(&y);
            if yard.rect.depth(x, y) <= Yard::WALL || (x as f32 - LANE).abs() < 3.0 {
                continue;
            }
            // 큰길은 언제나 붉은 흙이고, 그 위쪽이 불타는 땅의 바위다.
            let far = y as f32 - 1.5 * patches(BORDER, x, y, 9.0) >= 315.0;
            let soil = match far {
                true if !on_street && patches(MEADOW, x, y, 9.0) > 0.0 => SPIDER_LILY,
                true => BLOOD_SOIL,
                false if patches(VEIN, x, y, 12.0).abs() < 0.08 => CRACKED_BASALT,
                false => BASALT,
            };
            plot.set(x, y, soil);
        }
        plot.draw(&SHRINE);
    }

    /// 사당을 두른 지붕 덮인 복도.
    fn wall(&self, _x: i32, _y: i32) -> u8 {
        DARK_SHRINE
    }

    /// 용암과 검은 강 군데군데에 바위와 칼나무가 솟아 있다.
    fn rim(&self, x: i32, y: i32, _depth: i32) -> u8 {
        let reef = patches(REEF, x, y, 6.0) > 0.5;
        match is_far(x, y) {
            true if reef => SWORD_TREE,
            false if reef => THORN_ROCK,
            _ => pool_at(x, y),
        }
    }

    fn road(&self, x: i32, y: i32) -> u8 {
        if BRIDGES[0].contains(x, y) {
            BRIDGE
        } else if (y as f32) < YELLOW_SPRINGS as f32 + 2.5 * patches(BORDER, x, y, 5.0) {
            DIRT
        } else {
            BLOOD_SOIL
        }
    }

    fn legend(&self) -> &'static [(char, u8)] {
        &[
            ('.', BASALT),
            (',', CRACKED_BASALT),
            ('~', LAVA),
            ('X', CHARRED_TREE),
            ('^', THORN_ROCK),
            ('F', IRON_FENCE),
            ('r', BLOOD_SOIL),
            ('y', SPIDER_LILY),
            ('=', BLACK_RIVER),
            ('S', SWORD_TREE),
            ('L', WISP_LANTERN),
            ('H', DARK_SHRINE),
        ]
    }
}

const SIGHTS: &[Picture] = &[
    // 불타는 땅
    Picture::new(97, 268, HELL_GATE),
    Picture::new(17, 268, OFFERING),
    Picture::new(66, 268, PRISON),
    Picture::new(200, 271, DEVILS_COURT),
    Picture::new(177, 291, FIRE_POTS),
    // 황천길
    Picture::new(76, 329, CAIRNS),
    Picture::new(174, 346, FERRY),
    Picture::new(221, 346, SWORD_HILL),
    Picture::new(128, 373, SOUL_MIRROR),
    Picture::new(102, 382, SPACE_GATE),
    Picture::new(25, 362, LOST_SHRINES),
    Picture::new(53, 377, GRAVES),
    Picture::new(205, 377, GRAVES),
];

/// 불타는 땅에 들어서면 처음 보는 문.
const HELL_GATE: &str = "
      HHHHH              HHHHH
      HHHHH              HHHHH
FFFFF HHHHH              HHHHH FFFFF
      HHHHH              HHHHH
      ^   ^              ^   ^";

/// 제물을 올리던 바위 마당.
const OFFERING: &str = "
 ^          ^
   AAAAAAA
  AAAAAAAAA
  AAAAAAAAA
   AAAAAAA
 ^          ^";

/// 쇠 울타리 감옥. 방마다 부서진 데가 둘이라 갇히지 않는다.
const PRISON: &str = "
FFFF...FFFFFF....FFFFFF...FF
FX.......F........F.......^F
F........F........F........F
F........F..~~~~..F........F
F........F..~~~~..F........F
F........F........F.......XF
FFF....FFF........FFF....FFF
............................
.,,.........................
.....................,,.....
............................
FFFFF....FFFFF...FFFF....FFF
F........F^.......F........F
F........F........F...,....F
F........F........F..,,,...F
F^X......F........F.......XF
FFF....FFFFFF....FFFFFF...FF";

/// 악마들의 뜰.
const DEVILS_COURT: &str = "
   ^^^^^^^        ^^^^^^^
  ^^,,.................,,^^
 ^^,,X................X,,^^
 ^......AAAAAAAAAAAA.......^
 ^....AAAAAAAAAAAAAAAA.....^
      AAAAHHHHHHHAAAAA
      AAAAHHHHHHHAAAAA
      AAAAHHHHHHHAAAAA
      AAAAHHHHHHHAAAAA
      AAAAAAAAAAAAAAAA
      AAAAAAAAAAAAAAAA
      AAAAAAAAAAAAAAAA
 ^....AAAAAAAAAAAAAAAA.....^
 ^......AAAAAAAAAAAA.......^
 ^^,,X.....      .....X,,^^
  ^^,,.....      .....,,^^
   ^^^^^^^        ^^^^^^^";

/// 용암이 끓는 솥.
const FIRE_POTS: &str = "
 FFFFFF           FFFFFF
 F~~~~F           F~~~~F
 F~~~~F           F~~~~F
 ,~~~~,           ,~~~~,
  ,,,,    FFFFFF   ,,,,
          F~~~~F
          F~~~~F
          ,~~~~,
 FFFFFF    ,,,,   FFFFFF
 F~~~~F           F~~~~F
 F~~~~F           F~~~~F
 ,~~~~,           ,~~~~,
  ,,,,             ,,,,";

/// 강가에 쌓아 둔 돌무지.
const CAIRNS: &str = "
       RR        L
        RR
         R
  L              RR
               RRR
        RR
RR     RR
 RR             RRR
 R         L     R


    RR      RR
   RR      RR
    R";

/// 저승으로 건너는 나루.
const FERRY: &str = "
   HHHHHHHH
   HHHHHHHH
   HHHHHHHH
   HHHHHHHH

 L          L



      rr
     rrrr
 L   rrrr   L
     bbbb
     bbbb
     bbbb
     bbbb
     bbbb
     bbbb";

/// 칼나무가 빽빽한 언덕.
const SWORD_HILL: &str = "
        SSrrrrrSS
     SSSSSyyyyySSSSS
    SSSyyyyyyyyyyySSS
   SSyyyyyyyyyyyyyyySS
  SSyyyyyyyyyyyyyyyyySS
 SSyyyyyyyyrrryyyyyyyySS
 SSyyyyyyrrSSSrryyyyyySS
rrryyyyyrrSSSSSrryyyyyrrr
rryyyyyrrSSSSSSSrryyyyyrr
rryyyyyrrSSSSSSSrryyyyyrr
rryyyyyrrSSSSSSSrryyyyyrr
rrryyyyyrrSSSSSrryyyyyrrr
 SSyyyyyyrrSSSrryyyyyySS
 SSyyyyyyyyrrryyyyyyyySS
  SSyyyyyyyyyyyyyyyyySS
   SSyyyyyyyyyyyyyyySS
    SSSyyyyyyyyyyySSS
     SSSSSyyyyySSSSS
        SSrrrrrSS";

/// 저승의 거울이라는 둥근 못.
const SOUL_MIRROR: &str = "
         L
    L         L

        rrrr
 L    rrr==rrr    L
     rr======rr
    rr========rr
    r==========r
L   r==========r   L
    r==========r
    rr========rr
     rr======rr
 L    rrr==rrr    L
        rrrr

    L         L
         L";

/// 이름 없는 무덤들.
const GRAVES: &str = "
WWWW          WWWW
W                W

   R   RR   R


   RR   L    R


   R   R   RR

W                W
WWWW          WWWW";

/// 황천길이 끝나는 문.
const SPACE_GATE: &str = "
HHHHH              HHHHH
HHHHH              HHHHH
HHHHH              HHHHH
HHHHH              HHHHH";

/// 아무도 찾지 않는 사당들.
const LOST_SHRINES: &str = "
  HHHHHH      HHHHHHH
  HHHHHH      HHHHHHH     S
  HHHHHH      HHHHHHH    SS
  HHHHHH      HHHHHHH

 L         L           L



            L        L

 WWWW     W    HHHHHH
 W        W    HHHHHH    RR
 W        W    HHHHHH     R
 W     WWWW    HHHHHH
 WWW";

const SHRINE: Picture = Picture::new(99, 296, SHRINE_YARD);

/// 두 지옥의 경계에 걸친 안전지대.
const SHRINE_YARD: &str = "


  XX                      HHHHHHHHHHHHHHHHHHHHH
  X    X^                 HHHHHHHHHHHHHHHHHHHHH
                     X^   HHHHHHHHHHHHHHHHHHHHH   X^     FFFFFFFFFFF
                          HHHHHHHHHHHHHHHHHHHHH          F         F
                          HHHHHHHHHHHHHHHHHHHHH          F         F
    HHHHHHH               HHHHHHHHHHHHHHHHHHHHH          F ,~~~~,  F
    HHHHHHH               HHHHHHHHHHHHHHHHHHHHH            ~~~~~~  F
    HHHHHHH                  AAAAAAAAAAAAAAA               ~~~~~~  F
    HHHHHHH        HHHHHHH  AAAAAAAAAAAAAAAAA  HHHHHHH     ~~~~~~  F
                   HHHHHHH AAAAAAAAAAAAAAAAAAA HHHHHHH     ,~~~~,  F
                   HHHHHHH AAAAAAAAAAAAAAAAAAA HHHHHHH   F         F
                   HHHHHHH AAAAAAAAAAAAAAAAAAA HHHHHHH   F         F
  ^                       sAAAAAAAAAAAAAAAAAAAm          FFF     FFF
  ^^    X                  AAAAAAAAAAAAAAAAAAA
                      X    AAAAAAAAAAAAAAAAAAA
                           AAAAAArrrrrrrAAAAAA              ^X
                           AAAAAryyrrryyrAAAAA
                           AAAAryyrrrrryyrAAAA
    L   L              L   AAAArrrrrrrrrrrAAAA    L    L    L    L
                           AAAArrrrrrrrrrrAAAA
                           AAAArrrrrrrrrrrAAAA
                           AAAArrrrrrrrrrrAAAA
                           AAAArrrrrrrrrrrAAAA
                           AAAArrrrrrrrrrrAAAA
                           AAAArrrrrrrrrrrAAAA
    L   L              L   AAAArrrrrrrrrrrAAAA    L    L    L    L
                           AAAArrrrrrrrrrrAAAA
                           AAAAryyrrrrryyrAAAA
  S                        AAAAAryyrrryyrAAAAA
  SS      L        L       AAAAAArrrrrrrAAAAAA          L         L
                            AAAAAAAAAAAAAAAAA              bbbb
                             AAAAAAAAAAAAAAA              =bbbb==
                                                        ===bbbb====
                                                        ===bbbb====
                                 L     L               ====bbbb=====
      S   L          HHHHHHHHH             HHHHHHHHH   ====bbbb=====
                     HHHHHHHHH             HHHHHHHHH   ====bbbb=====
                     HHHHHHHHH             HHHHHHHHH    ===bbbb====
                     HHHHHHHHH   L     L   HHHHHHHHH    ===bbbb====
                                                          =bbbb==
                                                           bbbb
          L        L                                    L         L
                                 L     L
  S                                              SS                  S
  SS                                             SS                 SS";
