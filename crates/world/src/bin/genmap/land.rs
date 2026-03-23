//! 바깥 땅 하나가 갖출 모양과, 땅을 그리는 붓.

use crate::canvas::{Canvas, tile::*};
use crate::layout::{INNER, Realm, Rect, Yard};
use crate::picture::Picture;

/// 바깥 땅. 땅마다 파일 하나가 이 모양을 채운다.
/// 막는 띠, 문에서 문까지의 길, 안전지대의 담과 트임은 `frame`이 나중에 놓는다.
pub trait Land {
    /// 맨 처음 깔리는 바닥.
    fn soil(&self, x: i32, y: i32) -> u8;

    /// 물, 샛길, 나무. `plot.free`가 아닌 칸에 심은 것은 나중에 덮일 수 있다.
    fn plant(&self, plot: &mut Plot);

    /// 볼거리. 길, 안전지대, 막는 띠에 걸리지 않게 놓는다. 둘레 두 칸은 `plot.free`가 아니다.
    fn sights(&self) -> &[Picture] {
        &[]
    }

    /// 안전지대. 길 바닥을 깔고 담을 두른 다음 부른다.
    fn haven(&self, _plot: &mut Plot, _yard: &Yard) {}

    /// 안전지대의 담. 두 칸 두께 자리마다 부르고, 바깥 한 칸에는 막힌 것을 돌려준다.
    fn wall(&self, _x: i32, _y: i32) -> u8 {
        WALL
    }

    /// 이웃 땅과의 사이를 막는 것. `depth`는 제 땅 끝에서 몇 칸째인지로, 끝 칸이 1이다.
    /// 땅의 끝이 반듯해 보이지 않게 땅 밖 두어 칸까지 번질 때는 0 이하다.
    fn rim(&self, x: i32, y: i32, depth: i32) -> u8;

    /// 문에서 문까지의 길과 안전지대의 바닥.
    fn road(&self, x: i32, y: i32) -> u8;

    /// 두 칸 폭으로 닿지 않는 자리를 메우는 것.
    fn blocker(&self, _x: i32, _y: i32, ground: u8) -> u8 {
        blocker_on(ground)
    }

    /// 글자 그림의 글자 뜻. 여기 없는 글자는 옛 맵의 뜻(`canvas::tile_of`)을 따른다.
    fn legend(&self) -> &'static [(char, u8)];
}

/// 바닥마다 어울리는 막힌 것. 되도록 제 그림의 바닥이 같은 것으로 고른다.
pub fn blocker_on(ground: u8) -> u8 {
    match ground {
        MOSS | BAMBOO_LITTER => BAMBOO,
        TEMPLE_YARD => STONE_LANTERN,
        CASTLE_FLOOR => BROKEN_PILLAR,
        CRAG => CRAG_SPIRE,
        CLOUD => CLOUD_PUFF,
        MARBLE => WHITE_PILLAR,
        GOLD_BRICK => LOTUS_LANTERN,
        JADE_GRASS => BODHI,
        BASALT | CRACKED_BASALT => THORN_ROCK,
        BLOOD_SOIL | SPIDER_LILY => SWORD_TREE,
        STARDUST => CRYSTAL,
        WARPED => TENTACLE,
        SUNKEN_STONE => RUINED_SPIRE,
        GRASS | FLOWERS => TREE,
        _ => ROCK,
    }
}

/// 땅 하나를 그리는 붓. 제 땅 밖의 칸은 고치지 않는다.
pub struct Plot<'a> {
    pub(crate) map: &'a mut Canvas,
    pub(crate) realm: Realm,
    /// 띠와 길, 안전지대, 볼거리와 그 둘레.
    pub(crate) kept: &'a [bool],
    pub(crate) legend: &'static [(char, u8)],
}

impl Plot<'_> {
    /// 이 땅의 모든 칸. 왼쪽 위부터 한 줄씩.
    pub fn cells(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let space = self.realm == Realm::Space;
        let cells = self.realm.area().cells();
        cells.filter(move |&(x, y)| !space || !INNER.contains(x, y))
    }

    pub fn owns(&self, x: i32, y: i32) -> bool {
        self.map.area().contains(x, y) && Realm::at(x, y) == self.realm
    }

    /// 마음대로 심어도 되는 칸인지.
    pub fn free(&self, x: i32, y: i32) -> bool {
        self.owns(x, y) && !self.kept[self.map.index(x, y)]
    }

    pub fn tile(&self, x: i32, y: i32) -> u8 {
        self.map.tile(x, y)
    }

    pub fn ground(&self, x: i32, y: i32) -> u8 {
        self.map.ground(x, y)
    }

    /// 땅과 물은 깔고 나머지는 바닥 위에 세운다.
    pub fn set(&mut self, x: i32, y: i32, tile: u8) {
        if self.owns(x, y) {
            self.map.set(x, y, tile);
        }
    }

    pub fn fill(&mut self, rect: Rect, tile: u8) {
        for (x, y) in rect.cells() {
            self.set(x, y, tile);
        }
    }

    pub fn draw(&mut self, picture: &Picture) {
        self.map.draw(picture, self.legend);
    }
}
