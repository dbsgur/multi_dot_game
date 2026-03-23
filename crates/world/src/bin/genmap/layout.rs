//! 넓은 맵의 배치. 구역의 네모는 `zones.json`에 있고, 여기에는 땅을 그리는 데 드는 것만 있다.

use world::{HEIGHT, LEFT, TOP, WIDTH};

/// 네모 칸 묶음. 네 끝을 모두 포함한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// 한 칸과 그 둘레 `by`칸.
    pub const fn around(x: i32, y: i32, by: i32) -> Self {
        Self::new(x - by, y - by, x + by, y + by)
    }

    pub const fn width(self) -> i32 {
        self.right - self.left + 1
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top + 1
    }

    /// 한가운데. 변의 칸 수가 짝수면 오른쪽, 아래쪽 칸이다.
    pub const fn center(self) -> (i32, i32) {
        (
            (self.left + self.right + 1) >> 1,
            (self.top + self.bottom + 1) >> 1,
        )
    }

    pub const fn contains(self, x: i32, y: i32) -> bool {
        self.left <= x && x <= self.right && self.top <= y && y <= self.bottom
    }

    /// 사방으로 `by`칸 넓힌 네모.
    pub const fn grown(self, by: i32) -> Self {
        Self::new(
            self.left - by,
            self.top - by,
            self.right + by,
            self.bottom + by,
        )
    }

    /// 네모까지 가로와 세로 가운데 먼 쪽의 거리. 안이면 0.
    pub fn distance(self, x: i32, y: i32) -> i32 {
        let across = (self.left - x).max(x - self.right);
        let down = (self.top - y).max(y - self.bottom);
        across.max(down).max(0)
    }

    /// 네모 안의 칸이 네모 끝에서 몇 칸째인지. 끝 칸이 1이고 밖이면 0 이하다.
    pub fn depth(self, x: i32, y: i32) -> i32 {
        let across = (x - self.left).min(self.right - x);
        let down = (y - self.top).min(self.bottom - y);
        across.min(down) + 1
    }

    /// `cells`가 몇 번째로 주는 칸인지.
    pub const fn index(self, x: i32, y: i32) -> usize {
        ((y - self.top) * self.width() + x - self.left) as usize
    }

    /// 왼쪽 위부터 한 줄씩.
    pub fn cells(self) -> impl Iterator<Item = (i32, i32)> + Clone {
        (self.top..=self.bottom).flat_map(move |y| (self.left..=self.right).map(move |x| (x, y)))
    }
}

/// 두 칸 사이의 곧은 거리.
pub fn distance((ax, ay): (i32, i32), (bx, by): (i32, i32)) -> f32 {
    let (dx, dy) = ((ax - bx) as f32, (ay - by) as f32);
    (dx * dx + dy * dy).sqrt()
}

/// 상하좌우 네 칸.
pub fn beside(x: i32, y: i32) -> impl Iterator<Item = (i32, i32)> {
    [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].into_iter()
}

pub const WORLD: Rect = Rect::new(
    LEFT as i32,
    TOP as i32,
    LEFT as i32 + WIDTH as i32 - 1,
    TOP as i32 + HEIGHT as i32 - 1,
);
/// 처음부터 있던 256×256. 문 네 곳 말고는 한 칸도 바꾸지 않는다.
pub const CENTER: Rect = Rect::new(0, 0, 255, 255);
/// 가운데와 네 땅. 이 밖은 모두 우주다.
pub const INNER: Rect = Rect::new(-144, -144, 399, 399);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Realm {
    Center,
    Sky,
    Hell,
    East,
    West,
    Space,
}

/// 안쪽 땅부터. 앞의 땅 색이 뒤의 땅으로 들쭉날쭉 번진다.
pub const REALMS: [Realm; 6] = [
    Realm::Center,
    Realm::Sky,
    Realm::Hell,
    Realm::East,
    Realm::West,
    Realm::Space,
];

impl Realm {
    pub fn at(x: i32, y: i32) -> Self {
        let found = REALMS.iter().find(|realm| realm.area().contains(x, y));
        *found.expect("a tile on the map")
    }

    /// 땅의 네모. 우주는 맵 전체이고 앞의 땅에 진다.
    pub const fn area(self) -> Rect {
        match self {
            Self::Center => CENTER,
            Self::Sky => Rect::new(0, -144, 255, -1),
            Self::Hell => Rect::new(0, 256, 255, 399),
            Self::East => Rect::new(256, -144, 399, 399),
            Self::West => Rect::new(-144, -144, -1, 399),
            Self::Space => WORLD,
        }
    }

    /// 이 땅의 안전지대. 가운데는 옛 맵에 이미 있고 우주에는 없다.
    pub const fn haven(self) -> Option<Rect> {
        match self {
            Self::East => Some(Rect::new(304, 81, 367, 156)),
            Self::West => Some(Rect::new(-112, 81, -49, 156)),
            Self::Sky => Some(Rect::new(87, -90, 158, -46)),
            Self::Hell => Some(Rect::new(99, 296, 170, 344)),
            Self::Center | Self::Space => None,
        }
    }
}

/// 가운데에서 땅 하나를 곧게 지나 우주까지 가는 폭 여섯 칸의 길.
pub struct Road {
    pub realm: Realm,
    /// 옛 맵의 숲을 트는 자리.
    pub gate: Rect,
    /// 문에서 문까지.
    pub lane: Rect,
    /// 우주 쪽 띠를 빠져나가는 자리.
    pub porch: Rect,
}

#[rustfmt::skip]
pub const ROADS: [Road; 4] = [
    Road {
        realm: Realm::Sky,
        gate: Rect::new(100, 0, 105, 18),
        lane: Rect::new(100, -144, 105, -1),
        porch: Rect::new(100, -156, 105, -145),
    },
    Road {
        realm: Realm::Hell,
        gate: Rect::new(111, 243, 116, 255),
        lane: Rect::new(111, 256, 116, 399),
        porch: Rect::new(111, 400, 116, 411),
    },
    Road {
        realm: Realm::East,
        gate: Rect::new(240, 117, 255, 122),
        lane: Rect::new(256, 117, 399, 122),
        porch: Rect::new(400, 117, 411, 122),
    },
    Road {
        realm: Realm::West,
        gate: Rect::new(0, 132, 20, 137),
        lane: Rect::new(-144, 132, -1, 137),
        porch: Rect::new(-156, 132, -145, 137),
    },
];

/// 제단에서 내려치는 것이 옛 맵의 아래 끝을 넘어오는 자리. 누가 서 있지 못하게 막아 둔다.
pub const ALTAR_REACH: Rect = Rect::new(200, 256, 255, 264);

/// 깨어나는 자리. 안전지대 한가운데에서 이 거리 안.
pub const WAKE_RADIUS: i32 = 8;

/// 안전지대의 네모와 네 변의 트임.
pub struct Yard {
    pub rect: Rect,
    /// 위, 아래, 왼, 오른쪽 트임. 담 두 칸을 뚫는 폭 여섯 칸의 네모다.
    pub gates: [Rect; 4],
}

impl Yard {
    pub const WALL: i32 = 2;
    /// 트임 밖으로 비워 두는 길이.
    const APRON: i32 = 8;

    /// 길이 지나는 두 변은 길에 맞추고 나머지 두 변은 가운데를 튼다.
    pub fn of(realm: Realm) -> Option<Self> {
        let rect = realm.haven()?;
        let lane = ROADS.iter().find(|road| road.realm == realm)?.lane;
        let (x, y) = rect.center();
        let upright = lane.height() > lane.width();
        let across = if upright { lane.left } else { x - 3 };
        let down = if upright { y - 3 } else { lane.top };
        let Rect {
            left,
            top,
            right,
            bottom,
        } = rect;
        let thick = Self::WALL - 1;
        Some(Self {
            rect,
            gates: [
                Rect::new(across, top, across + 5, top + thick),
                Rect::new(across, bottom - thick, across + 5, bottom),
                Rect::new(left, down, left + thick, down + 5),
                Rect::new(right - thick, down, right, down + 5),
            ],
        })
    }

    /// 트임마다 바로 바깥의 빈 자리.
    pub fn aprons(&self) -> [Rect; 4] {
        let [up, down, left, right] = self.gates;
        let (rect, out) = (self.rect, Self::APRON);
        [
            Rect::new(up.left, rect.top - out, up.right, rect.top - 1),
            Rect::new(down.left, rect.bottom + 1, down.right, rect.bottom + out),
            Rect::new(rect.left - out, left.top, rect.left - 1, left.bottom),
            Rect::new(rect.right + 1, right.top, rect.right + out, right.bottom),
        ]
    }
}
