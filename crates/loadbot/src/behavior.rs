//! 봇이 다음에 무엇을 할지 정한다. 접속과 이동 확인은 `bot`이 맡는다.

use clap::ValueEnum;
use protocol::ClientMsg;
use rand::rngs::SmallRng;
use rand::seq::IteratorRandom;
use serde::Serialize;

use crate::check::{View, Vitals};
use crate::hunt::Hunter;
use crate::map::{Map, Pos};
use crate::rules::Rules;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Behavior {
    /// 맵 전체에서 무작위로 고른 곳을 계속 옮겨 다닌다
    Walk,
    /// 모두 마을 한가운데에 모여 그 안에서 계속 움직인다
    Crowd,
    /// 마을을 나가 레벨에 맞는 몬스터를 찾아 싸운다
    Hunt,
}

const CROWD_CENTER: Pos = (128, 128);
const CROWD_RADIUS: u8 = 8;

/// 봇이 서버에게 들어서 아는 것.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub rules: &'a Rules,
    pub map: &'a Map,
    pub view: &'a View<'a>,
    pub vitals: &'a Vitals<'a>,
    /// 아직 답을 못 받은 이동까지 반영한 자리.
    pub at: Pos,
    /// 서버가 마지막으로 알려 준 내 자리.
    pub confirmed: Pos,
}

pub enum Brain {
    Wander(Wanderer),
    Hunt(Hunter),
}

impl Brain {
    pub fn new(behavior: Behavior, rng: SmallRng) -> Self {
        match behavior {
            Behavior::Walk => Self::Wander(Wanderer::new(false, rng)),
            Behavior::Crowd => Self::Wander(Wanderer::new(true, rng)),
            Behavior::Hunt => Self::Hunt(Hunter::new(rng)),
        }
    }

    /// 자리가 예상과 달라져 세워 둔 길을 못 쓰게 됐을 때 부른다.
    pub fn forget_path(&mut self) {
        match self {
            Self::Wander(wanderer) => wanderer.path.clear(),
            Self::Hunt(hunter) => hunter.forget_path(),
        }
    }

    /// 지금 걸을 필요가 없거나 길을 못 찾으면 `None`.
    pub fn next_dir(&mut self, scene: Scene<'_>) -> Option<u8> {
        match self {
            Self::Wander(wanderer) => wanderer.next_dir(scene.at, scene.map),
            Self::Hunt(hunter) => hunter.next_dir(scene),
        }
    }

    pub fn next_blow(&mut self, scene: Scene<'_>) -> Option<ClientMsg> {
        match self {
            Self::Wander(_) => None,
            Self::Hunt(hunter) => hunter.next_blow(scene),
        }
    }
}

pub struct Wanderer {
    crowd: bool,
    rng: SmallRng,
    /// 다음에 갈 방향이 맨 뒤에 있다.
    path: Vec<u8>,
}

impl Wanderer {
    fn new(crowd: bool, rng: SmallRng) -> Self {
        Self {
            crowd,
            rng,
            path: Vec::new(),
        }
    }

    /// 길을 못 찾으면 `None`. 다음 차례에 다른 곳을 고른다.
    fn next_dir(&mut self, at: Pos, map: &Map) -> Option<u8> {
        if self.path.is_empty() {
            let target = self.pick_target(map)?;
            self.path = map.path(at, target, &mut self.rng)?;
        }
        self.path.pop()
    }

    fn pick_target(&mut self, map: &Map) -> Option<Pos> {
        if !self.crowd {
            return Some(map.random_walkable(&mut self.rng, |_| true));
        }
        let around = |center: u8| center - CROWD_RADIUS..=center + CROWD_RADIUS;
        around(CROWD_CENTER.0)
            .flat_map(|x| around(CROWD_CENTER.1).map(move |y| (x, y)))
            .filter(|&pos| map.is_walkable(pos))
            .choose(&mut self.rng)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{step, tests::split_map};
    use rand::SeedableRng;

    fn walk(crowd: bool, from: Pos, steps: usize) -> Vec<Pos> {
        let map = split_map();
        let mut wanderer = Wanderer::new(crowd, SmallRng::seed_from_u64(7));
        let mut at = from;
        let mut visited = Vec::new();
        for _ in 0..steps {
            if let Some(d) = wanderer.next_dir(at, &map) {
                at = step(at, d).unwrap();
                assert!(map.is_walkable(at));
                visited.push(at);
            }
        }
        visited
    }

    #[test]
    fn walk_spreads_over_the_map_and_avoids_walls() {
        let visited = walk(false, (128, 128), 20_000);
        assert!(visited.len() > 19_000);
        let quadrants: std::collections::HashSet<_> =
            visited.iter().map(|(x, y)| (x / 128, y / 128)).collect();
        assert_eq!(quadrants.len(), 4);
    }

    #[test]
    fn crowd_gathers_and_keeps_moving_inside_the_spot() {
        let visited = walk(true, (200, 128), 1_000);
        assert!(visited.len() > 900);
        assert!(visited[200..].iter().all(|&(x, y)| {
            x.abs_diff(CROWD_CENTER.0) <= CROWD_RADIUS && y.abs_diff(CROWD_CENTER.1) <= CROWD_RADIUS
        }));
    }
}
