//! 갈 곳까지 길을 찾아 한 칸씩 걷는다.

use rand::rngs::SmallRng;
use rand::seq::IteratorRandom;

use crate::behavior::Scene;
use crate::map::{Map, Pos};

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

    /// 갈 수 없는 곳이면 `None`. 이미 도착했어도 `None`이다.
    pub fn walk_to(&mut self, goal: Pos, scene: Scene<'_>) -> Option<u8> {
        if self.path.is_empty() || self.goal != goal {
            self.path = scene.map.path(scene.at, goal, &mut self.rng)?;
            self.goal = goal;
        }
        self.path.pop()
    }

    /// 가던 길이 끝났으면 `wanted`인 칸 중 하나를 새로 골라 간다.
    pub fn roam(&mut self, scene: Scene<'_>, wanted: impl Fn(Pos) -> bool) -> Option<u8> {
        let goal = if self.path.is_empty() {
            scene.map.random_walkable(&mut self.rng, wanted)
        } else {
            self.goal
        };
        self.walk_to(goal, scene)
    }

    /// `center`에서 `radius`칸 안을 돌아다닌다. 좁은 곳이라 맵 전체에서 고르지 않고 그 안에서 고른다.
    pub fn stroll(&mut self, scene: Scene<'_>, center: Pos, radius: u8) -> Option<u8> {
        let goal = if self.path.is_empty() {
            around(scene.map, center, radius).choose(&mut self.rng)?
        } else {
            self.goal
        };
        self.walk_to(goal, scene)
    }
}

/// `center`에서 `radius`칸 안의 걸을 수 있는 칸.
pub fn around(map: &Map, center: Pos, radius: u8) -> impl Iterator<Item = Pos> {
    let span = move |at: u8| at.saturating_sub(radius)..=at.saturating_add(radius);
    span(center.0)
        .flat_map(move |x| span(center.1).map(move |y| (x, y)))
        .filter(|&pos| map.is_walkable(pos))
}
