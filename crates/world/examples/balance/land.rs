//! 봇이 외운 지형.

use std::collections::VecDeque;

use protocol::dir;
use world::{HEIGHT, LEFT, Map, Pos, TOP, WIDTH};

pub struct Land {
    open: Vec<bool>,
}

impl Land {
    pub fn new(map: &Map) -> Self {
        let all = (0..WIDTH * HEIGHT).map(|i| map.is_walkable(tile(i)));
        Self {
            open: all.collect(),
        }
    }

    /// `from`에서 `dir` 쪽으로 걸어 들어갈 수 있는 옆 칸.
    pub fn step(&self, from: Pos, dir: u8) -> Option<Pos> {
        let Pos { x, y } = from;
        let to = match dir {
            dir::RIGHT => Pos::new(x + 1, y),
            dir::LEFT => Pos::new(x - 1, y),
            dir::DOWN => Pos::new(x, y + 1),
            _ => Pos::new(x, y - 1),
        };
        (to.is_on_map() && self.open[index(to)]).then_some(to)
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

/// 마을 한가운데에서 떨어진 정도.
pub fn depth(pos: Pos) -> usize {
    let off = |at: i16| (2 * i32::from(at) - 255).unsigned_abs() as usize / 2;
    off(pos.x).max(off(pos.y))
}

fn index(pos: Pos) -> usize {
    (pos.y - TOP) as usize * WIDTH + (pos.x - LEFT) as usize
}

fn tile(i: usize) -> Pos {
    Pos::new(LEFT + (i % WIDTH) as i16, TOP + (i / WIDTH) as i16)
}
