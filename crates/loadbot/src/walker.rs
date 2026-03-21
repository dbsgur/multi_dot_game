//! 갈 곳까지 길을 찾아 한 칸씩 걷는다.

use rand::rngs::SmallRng;

use crate::behavior::Scene;
use crate::map::{Place, Pos};

pub struct Walker {
    pub rng: SmallRng,
    /// 다음에 갈 방향이 맨 뒤에 있다.
    path: Vec<u8>,
    /// `path`가 끝나는 곳.
    goal: Pos,
}

impl Walker {
    pub fn new(rng: SmallRng) -> Self {
        Self {
            rng,
            path: Vec::new(),
            goal: (0, 0),
        }
    }

    /// 자리가 예상과 달라졌거나 할 일이 바뀌었다.
    pub fn forget(&mut self) {
        self.path.clear();
    }

    /// 가까이 있는 `goal`로 간다. 갈 수 없는 곳이면 `None`. 이미 도착했어도 `None`이다.
    pub fn walk_to(&mut self, goal: Pos, scene: Scene<'_>) -> Option<u8> {
        if self.path.is_empty() || self.goal != goal {
            self.path = scene.map.path(scene.at, goal, &mut self.rng)?;
            self.goal = goal;
        }
        self.path.pop()
    }

    /// 가던 길이 끝났으면 `place`에서 한 칸을 새로 골라 간다.
    pub fn roam(&mut self, scene: Scene<'_>, place: Place) -> Option<u8> {
        if self.path.is_empty() {
            (self.goal, self.path) = scene.map.route(scene.at, place, &mut self.rng)?;
        }
        self.path.pop()
    }
}
