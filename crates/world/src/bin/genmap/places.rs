//! 손으로 그린 자리. 글자의 뜻은 `canvas::tile_of`에 있고, 빈칸은 원래 땅을 남긴다.

pub struct Place {
    pub left: i32,
    pub top: i32,
    /// 첫 줄은 비어 있다.
    art: &'static str,
}

impl Place {
    const fn new(left: i32, top: i32, art: &'static str) -> Self {
        Self { left, top, art }
    }

    pub fn rows(&self) -> impl Iterator<Item = &'static str> {
        self.art.lines().skip(1)
    }

    /// 이 자리와 그 둘레 두 칸.
    pub fn is_near(&self, x: i32, y: i32) -> bool {
        let width = self.rows().map(str::len).max().unwrap_or(0) as i32;
        let height = self.rows().count() as i32;
        (self.left - 2..self.left + width + 2).contains(&x)
            && (self.top - 2..self.top + height + 2).contains(&y)
    }
}

/// 마을. 가운데 광장, 북쪽 길 양옆이 상점과 대장간.
pub const TOWN: Place = Place {
    left: 104,
    top: 104,
    art: "
WWWWWWWWWWWWWWWWWWWWWPPPPPPWWWWWWWWWWWWWWWWWWWWW
WWWWWWWWWWWWWWWWWWWWWPPPPPPWWWWWWWWWWWWWWWWWWWWW
WWTT.......f....TTWWWPPPPPPWWWTT.....TTTTTTTTTWW
WWTT.....f.........T..pppp..T..f.....HHHHHHH..WW
WWT..HHHHHH.....f....ppppp....fff....HHHHHHH..WW
WWT..HHHHHH....fff...ppppp.....f.....HHHHHHH.fWW
WWT..HHHHHH....f......pppp...........HHHHHHH..WW
WWT..HHHHHH..HHHHHHH..pppp..HHHHHHH.ppppppp..fWW
WWf..ppppppp.HHHHHHH..ppppp.HHHHHHH.ppppppp.ffWW
WWff.ppppppp.HHHHHHH..ppppp.HHHHHHH.pp......f.WW
WWFFFFFFF.pp.HHHHHHH.ppppp..HHHHHHH.pp.FFFFFFFWW
WWDDDDDDD.pp.PPPPPPP.PPPPPP.PPPPPPP.pp.fDffDffWW
WWfDffDff.pp.PPPPPPPPPPPPPPPPPPPPPP.pp.DDDDDDDWW
WWHHHHHHH.pp.ffPPPPPPPPPPPPPPPPPPff.pp.HHHHHHHWW
WWHHHHHHH.pp...PPsPPPPPPPPPPPPPmP...pp.HHHHHHHWW
WWHHHHHHH.pp..PPPPPPPPPPPPPPPPPPPP..pp.HHHHHHHWW
WWHHHHHHH.pp..PPPPPPPPPPPPPPPPPPPP..pp.HHHHHHHWW
WWT..ppppppp.PPPPPPPPPPPPPPPPPPPPPP.ppppppp..TWW
WWW..ppppppp.TPPPPPPPPPPPPPPPPPPPPT.ppppppp..WWW
WWWTT.....pp.PPPPPPPPPPPPPPPPPPPPPP.pp.....TTWWW
WWWTT..f..pp.PPPPPPPPPPPPPPPPPPPPPP.pp..f..TTWWW
PPP..pp..ppPPPPPPPPPPPPPPPPPPPPPPPPPPppp.....PPP
PPPppppppppPPPPPPPPPPPPPPPPPPPPPPPPPPppppppppPPP
PPPppppppppPPPPPPPPPPPPPPPPPPPPPPPPPPppppppppPPP
PPPppppppppPPPPPPPPPPPPPPPPPPPPPPPPPPppppppppPPP
PPPppppppppPPPPPPPPPPPPPPPPPPPPPPPPPPppppppppPPP
PPP......ppPPPPPPPPPPPPPPPPPPPPPPPPPPpp......PPP
WWWTT..f..pp.PPPPPPPPPPPPPPPPPPPPPP..pp..f.TTWWW
WWWT..fff.pp.PPPPPPPPPPPPPPPPPPPPPP..pp......WWW
WWWT...f..pp.TPPPPPPPPPPPPPPPPPPPPT..pp...f..WWW
WWTTwwww..pp.PPPPPPPPPPPPPPPPPPPPPP..ppHHHHHHHWW
WWTwwwwww.pp..PPPPPPPPPPPPPPPPPPPP...ppHHHHHHHWW
WWTwwwwww.pp.ffPPPPPPPPPPPPPPPPPPff..ppHHHHHHHWW
WWTTwwwww.pp.ffPPPPPPPPPPPPPPPPPPff..ppHHHHHHHWW
WWTTTwww..pp..ff.PPPPPPPPPPPPPP.ff...ppppppp..WW
WWTT...f..pp.........PPPPPP..........ppppppp..WW
WWT..ff...pp.........PPPPPP..HHHHHHH.pp.FFFFFFWW
WWT.......pp.HHHHHH..ppppp...HHHHHHH.pp.T..T..WW
WWHHHHHHH.pp.HHHHHH..ppppp...HHHHHHH.pp.f.....WW
WWHHHHHHH.pp.HHHHHH...pppp...HHHHHHH.pp....f..WW
WWHHHHHHH.pp.HHHHHH...pppp...HHHHHHH.pp.T..T..WW
WWHHHHHHH.ppppppppppppppppppppppppppppp.f.....WW
WW...pppppppppppppppppppppppppppppppppp....f..WW
WW...ppppppp.....f....pppp....f.........T..T..WW
WWTT...fff......f.....pppp...fff......f....TTTWW
WWTTTT..f.....TTTTWWWPPPPPPWWWTT......ff..TTTTWW
WWWWWWWWWWWWWWWWWWWWWPPPPPPWWWWWWWWWWWWWWWWWWWWW
WWWWWWWWWWWWWWWWWWWWWPPPPPPWWWWWWWWWWWWWWWWWWWWW",
};

/// 보스가 나오는 제단. 서쪽에서 돌기둥 길로 들어온다.
pub const BOSS_ALTAR: Place = Place {
    left: 195,
    top: 222,
    art: "
                K       aaaaaaaaaaaaaaaaaaa
    KK                 aaaaaWWaaaaaaaWWaaaaa
     KR               aaaaaaWWaccaaacWWcccaaa
                     aaaccaacacaccaccaacacaaaa
            R       aaaWWaAAAAAAAAAAAAAAAaWWaaa
                   aaacWWAAAAAAAAAAAAAAAAAWWaaaKK
                   aacacAAAAAAAAAAAAAAAAAAAcacaaK
                   aaccAAAAAAAAAAAAAAAAAAAAAacaa R
WW                 aaacAAAAAAAccccccAAAAAAAAaaaa
WW     WR     WW   aWWaAAAAAAcAAAAAAAAAAAAAAcWWa
WW     WW     WW   aWWcAAAAAAAAAAAAAAAcAAAAAcWWa
aaaaaaaaaaaaaaaaaaaaacaAAAAcAAAAAAAAAAAcAAAAaaaa
AAcAAAcAcAAcAAAccAAAAAAAAAAcAAAAAAAAAAAAAAAAcaaa
AAAAAAAcAAAAAAAAAAAAAAAAAAAcAAAAAAAAAAAcAAAAaaaa
AAAAAcAcAccAcAAAAAAAAAAAAAAcAAAAAAAAAAAcAAAAccaa
AAcAAcAAAAAcAAAAAAAAAAAAAAAcAAAAAAAAAAAcAAAAcaaa
AAAcAAAAAAcAAAAAAAAAAAAAAAAcAAAAAAAAAAAcAAAAccaa
aaaaaaaaaaaaaaaaaaaaaccAAAAcAAAAAAAAAAAcAAAAaaaa
RW     WW     WW   aWWcAAAAAcAAAAAAAAAcAAAAAaWWa
WW     WW     Wa   aWWcAAAAAAcAAAAAAAcAAAAAAcWWa
WW                 aaccAAAAAAAcccccccAAAAAAAcaaa
                   aaccAAAAAAAAAAAAAAAAAAAAAacaa
                   aaaaaAAAAAAAAAAAAAAAAAAAaccaa
         R         aaacWWAAAAAAAAAAAAAAAAAWWaaaa
                 R  aaaWWcAAAAAAAAAAAAAAAaWWaaa KK
    KK               aaacccaaaccccaacaaaaacaaa KK
   RK         KK      aaaaccWWcaaccccWWaaaaaa
               K       aaaaaWWaaaaaaaWWaaaaa
                        aaaaaaaaaaaaaaaaaaa",
};

/// 마을과 제단 밖에 흩어진 자리.
pub const LANDMARKS: &[Place] = &[
    // 초급: 농가, 구역이 바뀌는 길목의 당산나무
    Place::new(157, 107, FARM),
    Place::new(90, 139, FARM),
    Place::new(144, 73, FARM),
    Place::new(129, 75, SHRINE),
    Place::new(136, 178, SHRINE),
    Place::new(72, 119, SHRINE),
    Place::new(178, 112, SHRINE),
    // 중급: 버려진 집, 옛 집터
    Place::new(60, 101, HUT),
    Place::new(173, 209, HUT),
    Place::new(146, 45, FOUNDATION),
    Place::new(186, 101, FOUNDATION),
    Place::new(95, 210, FOUNDATION),
    // 고급: 재에 묻힌 마을
    Place::new(95, 7, LOST_VILLAGE),
    Place::new(6, 128, LOST_SHRINE),
    Place::new(232, 110, LOST_SHRINE),
    Place::new(98, 237, LOST_VILLAGE),
    Place::new(226, 30, LOST_VILLAGE),
];

const FARM: &str = "
.T.HHHHHH.T.
...HHHHHH...
f..HHHHHH..f
ff.HHHHHH.ff
....pppp....
....pppp....
FFFF.pp.FFFF
DDDD.pp.DDDD
fDff.pp.fffD
DDDD.pp.DDDD
.....pp.....";

const SHRINE: &str = "
..RR..RR..
.R..ff..R.
...fTTf...
...fTTf...
.R..ff..R.
..RR..RR..";

const HUT: &str = "
 dHHHHHd
 dHHHHHd X
 dHHHHHdd
RdDDDDDdd
 ddDDdddR
X  ddd";

const FOUNDATION: &str = "
WWW WWWW  WW
W dddDDdd  W
  dDPPDDdd
W dPPPPPDd
W dDPPPDdd W
W  dDDddd WW
WWWW   WWWWW";

const LOST_VILLAGE: &str = "
  WW WWWW   WWWW
 W  aaaaacaa   WW
 WaaPPPaaccaaRa W
   aPPPcaaaWWWa
  caPPaaaacWaa
 WaaaacPPPPW aaaW
 WaaaaPPPPPPaaaaW
    cPPPWWPPPacaa
 W aaPPPWWPPcaaa
 WaaacPPPPPaaWWaW
  WaaaaPPcaaaWaaW
 WW WWaaaaa WW  W";

const LOST_SHRINE: &str = "
 WWWWW aaaa WWWW
WWaaaaaaaaaaaaaWW
Waa WW aaaa WW aaW
 aa WWaPPPPaWW aa
 aaaaaPPPPPPaaaa
   aaPPcAAcPPaaa
 aaaaPPAAAAPPaaa W
W aaaPPAAAAPPaaa W
W  aaPPcAAcPPaa
 aaaaaPPPPPPaaaaa
 aa WWaPPPPaWW aaW
WaaaWW aaaa WWaaWW
WWaa  aaaaaa  aWW
 WWWW  aaaa  WWW";
