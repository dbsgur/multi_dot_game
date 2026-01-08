//! 봇이 다음에 어디로 갈지 정한다. 접속과 이동 확인은 `bot`이 맡는다.

use clap::ValueEnum;
use rand::rngs::SmallRng;
use rand::seq::IteratorRandom;
use serde::Serialize;

use crate::map::{Map, Pos};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Behavior {
    /// 맵 전체에서 무작위로 고른 곳을 계속 옮겨 다닌다
    Walk,
    /// 모두 마을 한가운데에 모여 그 안에서 계속 움직인다
    Crowd,
}

const CROWD_CENTER: Pos = (128, 128);
const CROWD_RADIUS: u8 = 8;

pub struct Brain {
    behavior: Behavior,
    rng: SmallRng,
    /// 다음에 갈 방향이 맨 뒤에 있다.
    path: Vec<u8>,
}

impl Brain {
    pub fn new(behavior: Behavior, rng: SmallRng) -> Self {
        Self {
            behavior,
            rng,
            path: Vec::new(),
        }
    }

    /// 자리가 예상과 달라져 세워 둔 길을 못 쓰게 됐을 때 부른다.
    pub fn forget_path(&mut self) {
        self.path.clear();
    }

    /// 길을 못 찾으면 `None`. 다음 차례에 다른 곳을 고른다.
    pub fn next_dir(&mut self, at: Pos, map: &Map) -> Option<u8> {
        if self.path.is_empty() {
            let target = self.pick_target(map)?;
            self.path = map.path(at, target, &mut self.rng)?;
        }
        self.path.pop()
    }

    fn pick_target(&mut self, map: &Map) -> Option<Pos> {
        match self.behavior {
            Behavior::Walk => Some(map.random_walkable(&mut self.rng)),
            Behavior::Crowd => {
                let around = |center: u8| center - CROWD_RADIUS..=center + CROWD_RADIUS;
                around(CROWD_CENTER.0)
                    .flat_map(|x| around(CROWD_CENTER.1).map(move |y| (x, y)))
                    .filter(|&pos| map.is_walkable(pos))
                    .choose(&mut self.rng)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{step, tests::split_map};
    use rand::SeedableRng;

    fn walk(behavior: Behavior, from: Pos, steps: usize) -> Vec<Pos> {
        let map = split_map();
        let mut brain = Brain::new(behavior, SmallRng::seed_from_u64(7));
        let mut at = from;
        let mut visited = Vec::new();
        for _ in 0..steps {
            if let Some(d) = brain.next_dir(at, &map) {
                at = step(at, d).unwrap();
                assert!(map.is_walkable(at));
                visited.push(at);
            }
        }
        visited
    }

    #[test]
    fn walk_spreads_over_the_map_and_avoids_walls() {
        let visited = walk(Behavior::Walk, (128, 128), 20_000);
        assert!(visited.len() > 19_000);
        let quadrants: std::collections::HashSet<_> =
            visited.iter().map(|(x, y)| (x / 128, y / 128)).collect();
        assert_eq!(quadrants.len(), 4);
    }

    #[test]
    fn crowd_gathers_and_keeps_moving_inside_the_spot() {
        let visited = walk(Behavior::Crowd, (200, 128), 1_000);
        assert!(visited.len() > 900);
        assert!(visited[200..].iter().all(|&(x, y)| {
            x.abs_diff(CROWD_CENTER.0) <= CROWD_RADIUS && y.abs_diff(CROWD_CENTER.1) <= CROWD_RADIUS
        }));
    }
}
