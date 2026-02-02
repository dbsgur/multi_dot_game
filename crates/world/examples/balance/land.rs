//! 봇이 외운 지형.

use std::collections::VecDeque;

use protocol::dir;
use world::{MAP_SIZE, Map, Pos};

pub struct Land {
    open: Vec<bool>,
}

impl Land {
    pub fn new(map: &Map) -> Self {
        let all = (0..MAP_SIZE * MAP_SIZE).map(|i| map.is_walkable(tile(i)));
        Self {
            open: all.collect(),
        }
    }

    /// `from`에서 `dir` 쪽으로 걸어 들어갈 수 있는 옆 칸.
    pub fn step(&self, from: Pos, dir: u8) -> Option<Pos> {
        let Pos { x, y } = from;
        let to = match dir {
            dir::RIGHT => Pos::new(x.checked_add(1)?, y),
            dir::LEFT => Pos::new(x.checked_sub(1)?, y),
            dir::DOWN => Pos::new(x, y.checked_add(1)?),
            _ => Pos::new(x, y.checked_sub(1)?),
        };
        self.open[index(to)].then_some(to)
    }

    /// `done`인 칸까지 가장 짧은 길의 방향들.
    pub fn path(&self, from: Pos, done: impl Fn(Pos) -> bool) -> VecDeque<u8> {
        let mut came: Vec<Option<(Pos, u8)>> = vec![None; self.open.len()];
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            if done(at) {
                let mut path = VecDeque::new();
                let mut back = at;
                while back != from {
                    let (previous, dir) = came[index(back)].expect("visited");
                    path.push_front(dir);
                    back = previous;
                }
                return path;
            }
            for dir in 0..4 {
                if let Some(to) = self.step(at, dir).filter(|&to| to != from)
                    && came[index(to)].is_none()
                {
                    came[index(to)] = Some((at, dir));
                    queue.push_back(to);
                }
            }
        }
        VecDeque::new()
    }

    pub fn nearest_open(&self, near: Pos) -> Pos {
        let open = (0..self.open.len()).filter(|&i| self.open[i]).map(tile);
        open.min_by_key(|pos| pos.distance(near))
            .expect("map has open tiles")
    }
}

/// 맵 한가운데에서 떨어진 정도.
pub fn depth(pos: Pos) -> usize {
    let off = |at: u8| (2 * usize::from(at)).abs_diff(MAP_SIZE - 1) / 2;
    off(pos.x).max(off(pos.y))
}

fn index(pos: Pos) -> usize {
    usize::from(pos.y) * MAP_SIZE + usize::from(pos.x)
}

fn tile(i: usize) -> Pos {
    Pos::new((i % MAP_SIZE) as u8, (i / MAP_SIZE) as u8)
}
