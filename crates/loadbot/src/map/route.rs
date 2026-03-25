//! 갈 길. 가까우면 둘레만 찾아보고, 멀면 모두가 나눠 쓰는 거리표를 따라간다.

use std::collections::VecDeque;
use std::sync::Arc;

use protocol::dir;
use rand::rngs::SmallRng;
use rand::seq::{IteratorRandom, SliceRandom};

use super::{Map, Pos, TILES, index, offset, shifted, square, step, tiles};
use crate::rules::{Rules, distance, first_town, in_town, is_quiet, zone_at};

/// 봇이 스스로 길을 찾는 넓이. 선 자리에서 가로와 세로로 이만큼(칸)이다.
const REACH: u8 = 64;
const DIRS: [u8; 4] = [dir::DOWN, dir::UP, dir::LEFT, dir::RIGHT];

/// 봇들이 돌아다니는 곳.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    Anywhere,
    /// 가장 가까운 안전지대.
    Town,
    /// 이 번호의 구역.
    Zone(u8),
    /// 이 칸에서 이만큼(칸) 안.
    Around(Pos, u8),
}

impl Place {
    pub fn holds(self, at: Pos) -> bool {
        match self {
            Self::Anywhere => true,
            Self::Town => in_town(at),
            Self::Zone(id) => zone_at(at).is_some_and(|zone| zone.id == id),
            Self::Around(center, radius) => distance(center, at) <= radius,
        }
    }

    /// 여기서 놀면 몬스터가 보이는지.
    pub fn is_wild(self, rules: &Rules) -> bool {
        let has_monsters = |id| rules.residents(id).next().is_some();
        match self {
            Self::Anywhere => true,
            Self::Town => false,
            Self::Zone(id) => has_monsters(id),
            Self::Around(center, _) => zone_at(center).is_some_and(|zone| has_monsters(zone.id)),
        }
    }
}

/// 맵의 칸마다 한곳까지 몇 걸음인지. 맵만큼 크므로 봇마다 다른 곳에는 만들지 않는다.
pub(super) struct Table(Vec<u16>);

/// `Table`에서 걸어서 갈 수 없는 칸.
const UNREACHABLE: u16 = u16::MAX;

impl Table {
    fn new(map: &Map, place: Place) -> Self {
        let mut steps = vec![UNREACHABLE; TILES];
        let mut queue = VecDeque::new();
        let goals = tiles().zip(&mut steps);
        for (at, steps) in goals.filter(|&(at, _)| map.is_walkable(at) && place.holds(at)) {
            *steps = 0;
            queue.push_back(at);
        }
        let mut table = Self(steps);
        while let Some(at) = queue.pop_front() {
            let farther = table.steps(at).saturating_add(1).min(UNREACHABLE - 1);
            for to in DIRS.into_iter().filter_map(|d| step(at, d)) {
                if map.is_walkable(to) && table.steps(to) == UNREACHABLE {
                    table.set(to, farther);
                    queue.push_back(to);
                }
            }
        }
        table
    }

    fn steps(&self, at: Pos) -> u16 {
        index(at).map_or(UNREACHABLE, |index| self.0[index])
    }

    fn set(&mut self, at: Pos, steps: u16) {
        if let Some(index) = index(at) {
            self.0[index] = steps;
        }
    }

    /// 한 걸음 가까워지는 쪽과 그 칸. 여럿이면 아무 쪽이나 골라 봇이 한 줄로 몰리지 않게 한다.
    fn closer(&self, at: Pos, rng: &mut SmallRng) -> Option<(u8, Pos)> {
        let steps = self.steps(at);
        let ways = DIRS
            .iter()
            .filter_map(|&d| step(at, d).map(|to| (d, to)))
            .filter(|&(_, to)| self.steps(to) < steps);
        ways.choose(rng)
    }
}

/// `from`에서 `REACH`칸 안을 걸어서 퍼져 나간 것.
struct Spread {
    from: Pos,
    /// 둘레의 칸마다 그리로 걸어 들어간 방향. 갈 수 없는 칸은 `WALL`이고, 가장자리에 벽을 한 겹
    /// 더 둘러 밖으로 나가지 못하게 한다.
    came: Vec<u8>,
    /// 닿은 칸의 `came`에서의 번호. 가까운 것부터이고 첫 칸은 `from`이다.
    reached: Vec<usize>,
}

/// `Spread::came`의 한 줄에 든 칸 수.
const SIDE: usize = 2 * MIDDLE + 1;
/// `Spread::from`이 있는 줄.
const MIDDLE: usize = REACH as usize + 1;
const WALL: u8 = u8::MAX;
/// 걸을 수 있지만 아직 닿지 않은 칸.
const UNSEEN: u8 = u8::MAX - 1;

impl Spread {
    /// `to`에 닿으면 멈춘다. `None`이면 끝까지 퍼진다.
    fn new(map: &Map, from: Pos, to: Option<Pos>, rng: &mut SmallRng) -> Self {
        let is_open = |at| distance(from, at) <= REACH && map.is_walkable(at);
        let look = |cell| match tile_at(from, cell).is_some_and(is_open) {
            true => UNSEEN,
            false => WALL,
        };
        let mut spread = Self {
            from,
            came: (0..SIDE * SIDE).map(look).collect(),
            reached: vec![MIDDLE * SIDE + MIDDLE],
        };
        // 떠난 칸을 갈 곳으로 고르지 않게 한다.
        spread.came[spread.reached[0]] = WALL;
        let to = to.and_then(|to| spread.cell(to));
        // 길이가 같은 길이 여럿일 때 봇이 한 줄로 몰리지 않게 한다.
        let mut dirs = DIRS;
        dirs.shuffle(rng);
        let mut next = 0;
        while let Some(&at) = spread.reached.get(next)
            && Some(at) != to
        {
            for d in dirs {
                let cell = beside(at, d);
                if spread.came[cell] == UNSEEN {
                    spread.came[cell] = d;
                    spread.reached.push(cell);
                }
            }
            next += 1;
        }
        spread
    }

    /// `came`에서의 번호. `REACH`보다 멀면 `None`.
    fn cell(&self, at: Pos) -> Option<usize> {
        let (dx, dy) = offset(self.from, at);
        let middle = MIDDLE as i32;
        let is_near = distance(self.from, at) <= REACH;
        is_near.then_some((dy + middle) as usize * SIDE + (dx + middle) as usize)
    }

    /// 닿은 칸들. `from`은 뺀다.
    fn found(&self) -> impl Iterator<Item = Pos> {
        let cells = self.reached[1..].iter();
        cells.filter_map(|&cell| tile_at(self.from, cell))
    }

    /// `to`까지 걸을 방향. 앞에서부터 꺼내 쓰도록 거꾸로 담는다. 닿지 못했으면 `None`.
    fn path(&self, to: Pos) -> Option<Vec<u8>> {
        let mut path = Vec::new();
        let mut at = self.cell(to)?;
        while at != self.reached[0] {
            let d = self.came[at];
            if matches!(d, WALL | UNSEEN) {
                return None;
            }
            path.push(d);
            at = beside(at, opposite(d));
        }
        Some(path)
    }
}

/// `from`에서 퍼져 나간 `Spread::came`의 `cell`이 맵의 어느 칸인지. 맵 밖이면 `None`.
fn tile_at(from: Pos, cell: usize) -> Option<Pos> {
    let (column, row) = ((cell % SIDE) as i32, (cell / SIDE) as i32);
    shifted(from, column - MIDDLE as i32, row - MIDDLE as i32)
}

/// `Spread::came`에서 `d` 쪽 옆 칸.
fn beside(cell: usize, d: u8) -> usize {
    match d {
        dir::DOWN => cell + SIDE,
        dir::UP => cell - SIDE,
        dir::LEFT => cell - 1,
        _ => cell + 1,
    }
}

impl Map {
    /// 가장 짧은 길을 앞에서부터 꺼내 쓰도록 거꾸로 담아 준다. `REACH`칸 안으로 갈 수 없으면 `None`.
    pub fn path(&self, from: Pos, to: Pos, rng: &mut SmallRng) -> Option<Vec<u8>> {
        if !self.is_walkable(to) || distance(from, to) > REACH {
            return None;
        }
        Spread::new(self, from, Some(to), rng).path(to)
    }

    /// `place`의 아무 칸이나 골라 그 칸과 거기까지의 길을 `path`처럼 담아 준다.
    /// 멀면 거리표를 따라 다가간 다음에 둘레에서 고른다. 갈 수 없으면 `None`.
    pub fn route(&self, from: Pos, place: Place, rng: &mut SmallRng) -> Option<(Pos, Vec<u8>)> {
        let mut at = from;
        let mut far = Vec::new();
        if !place.holds(from) {
            let table = self.table(place);
            while table.steps(at) > REACH.into() {
                let (d, to) = table.closer(at, rng)?;
                far.push(d);
                at = to;
            }
        }
        let spread = Spread::new(self, at, None, rng);
        let goal = spread.found().filter(|&to| place.holds(to)).choose(rng)?;
        let mut path = spread.path(goal)?;
        path.extend(far.iter().rev());
        Some((goal, path))
    }

    /// `radius`칸 안이 모두 `zone`이고 몬스터가 나올 수 있는(안전지대면 상관없다) 칸 가운데,
    /// 모두가 시작하는 마을에서 가장 가까운 곳. 그런 곳이 없으면 `None`.
    pub fn clearing(&self, zone: u8, radius: u8) -> Option<Pos> {
        let table = self.table(Place::Zone(first_town().id));
        let is_inside = |at| Place::Zone(zone).holds(at) && (in_town(at) || !is_quiet(at));
        let mut near: Vec<_> = tiles()
            .filter(|&at| is_inside(at))
            .map(|at| (table.steps(at), at))
            .filter(|&(steps, _)| steps != UNREACHABLE)
            .collect();
        near.sort_unstable();
        let is_whole = |&at: &Pos| square(at, radius).all(|at| at.is_some_and(is_inside));
        near.into_iter().map(|(_, at)| at).find(is_whole)
    }

    fn table(&self, place: Place) -> Arc<Table> {
        let mut tables = self.tables.lock().unwrap();
        let table = tables
            .entry(place)
            .or_insert_with(|| Arc::new(Table::new(self, place)));
        Arc::clone(table)
    }
}

fn opposite(d: u8) -> u8 {
    match d {
        dir::DOWN => dir::UP,
        dir::UP => dir::DOWN,
        dir::LEFT => dir::RIGHT,
        _ => dir::LEFT,
    }
}

#[cfg(test)]
mod tests;
