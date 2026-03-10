//! 봇이 다음에 무엇을 할지 정한다. 접속과 이동 확인은 `bot`이 맡는다.

use std::time::Duration;

use clap::ValueEnum;
use protocol::ClientMsg;
use rand::rngs::SmallRng;
use serde::Serialize;

use crate::check::{Own, View};
use crate::hunt::Hunter;
use crate::map::{Map, Pos};
use crate::pilgrim::Pilgrim;
use crate::raid::Raider;
use crate::rules::Rules;
use crate::town::Townie;
use crate::walker::Walker;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Behavior {
    /// 맵 전체에서 무작위로 고른 곳을 계속 옮겨 다닌다
    Walk,
    /// 모두 마을 한가운데에 모여 그 안에서 계속 움직인다
    Crowd,
    /// 마을을 나가 알맞은 몬스터를 찾아 싸우고, 얻은 것으로 마을에서 장비를 갖춘다
    Hunt,
    /// 보스 제단에 모여 보스와 싸운다
    Boss,
    /// 마을에서 사고팔기, 강화, 갈아입기, 채팅, 차단, 환생을 쉬지 않고 한다
    Town,
}

const CROWD_CENTER: Pos = (128, 128);
const CROWD_RADIUS: u8 = 8;

/// 봇이 서버에게 들어서 아는 것.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub rules: &'a Rules,
    pub map: &'a Map,
    pub view: &'a View<'a>,
    pub own: &'a Own<'a>,
    /// 아직 답을 못 받은 이동까지 반영한 자리.
    pub at: Pos,
    /// 서버가 마지막으로 알려 준 내 자리.
    pub confirmed: Pos,
}

pub enum Brain {
    Walk(Walker),
    Crowd(Walker),
    Hunt(Hunter),
    Boss(Raider),
    Town(Townie),
}

impl Brain {
    /// `reborns`는 30레벨이 되면 환생하는지.
    pub fn new(behavior: Behavior, reborns: bool, rng: SmallRng) -> Self {
        let pilgrim = Pilgrim::new(reborns);
        match behavior {
            Behavior::Walk => Self::Walk(Walker::new(rng)),
            Behavior::Crowd => Self::Crowd(Walker::new(rng)),
            Behavior::Hunt => Self::Hunt(Hunter::new(pilgrim, rng)),
            Behavior::Boss => Self::Boss(Raider::new(rng)),
            Behavior::Town => Self::Town(Townie::new(pilgrim, rng)),
        }
    }

    /// 자리가 예상과 달라져 세워 둔 길을 못 쓰게 됐을 때 부른다.
    pub fn forget_path(&mut self) {
        match self {
            Self::Walk(walker) | Self::Crowd(walker) => walker.forget(),
            Self::Hunt(hunter) => hunter.walker.forget(),
            Self::Boss(raider) => raider.walker.forget(),
            Self::Town(townie) => townie.walker.forget(),
        }
    }

    /// 지금 걸을 필요가 없거나 길을 못 찾으면 `None`. 다음 차례에 다른 곳을 고른다.
    pub fn next_dir(&mut self, scene: Scene<'_>) -> Option<u8> {
        match self {
            Self::Walk(walker) => walker.roam(scene, |_| true),
            Self::Crowd(walker) => walker.stroll(scene, CROWD_CENTER, CROWD_RADIUS),
            Self::Hunt(hunter) => hunter.next_dir(scene),
            Self::Boss(raider) => raider.next_dir(scene),
            Self::Town(townie) => townie.next_dir(scene),
        }
    }

    /// 걷기와 말하기를 뺀 다음 요청.
    pub fn next_act(&mut self, scene: Scene<'_>) -> Option<ClientMsg> {
        match self {
            Self::Walk(_) | Self::Crowd(_) => None,
            Self::Hunt(hunter) => hunter.next_act(scene),
            Self::Boss(raider) => raider.next_act(scene),
            Self::Town(townie) => townie.next_act(scene),
        }
    }

    /// 방금 보낸 요청에 바로 이어 보낼 것.
    pub fn again(&mut self) -> Option<ClientMsg> {
        match self {
            Self::Hunt(hunter) => hunter.again(),
            Self::Town(townie) => townie.again(),
            _ => None,
        }
    }

    /// 내가 환생했다.
    pub fn reborn(&mut self) {
        if let Self::Hunt(hunter) = self {
            hunter.reborn();
        }
    }

    /// 몬스터 `src`에게 맞았다.
    pub fn hurt_by(&mut self, src: u16) {
        match self {
            Self::Hunt(hunter) => hunter.hurt_by(src),
            Self::Boss(raider) => raider.hurt_by(src),
            _ => {}
        }
    }

    pub fn rejected(&mut self, code: u8) {
        if let Self::Hunt(hunter) = self {
            hunter.rejected(code);
        }
    }

    /// 요청이 받아들여져 `wait` 동안 다시 할 수 없다.
    pub fn accepted(&mut self, id: u8, wait: Duration) {
        match self {
            Self::Hunt(hunter) => hunter.arms.accepted(id, wait),
            Self::Boss(raider) => raider.arms.accepted(id, wait),
            Self::Town(townie) => townie.arms.accepted(id, wait),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;

    use super::*;
    use crate::testing::Fake;

    fn walk(behavior: Behavior, from: Pos, steps: usize) -> Vec<Pos> {
        let mut fake = Fake::new(1, 1, from);
        let mut brain = Brain::new(behavior, false, SmallRng::seed_from_u64(7));
        let mut visited = Vec::new();
        for _ in 0..steps {
            let dir = brain.next_dir(fake.scene());
            if fake.walk(dir) {
                visited.push(fake.at);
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
