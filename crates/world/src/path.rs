use protocol::dir::{DOWN, LEFT, RIGHT, UP};

use crate::map::Pos;
use crate::monster::LEASH;

/// 자기 자리에서 이만큼 떨어진 칸까지만 길을 찾는다. 추격을 포기하는 거리보다 한 칸 넓어서
/// 쫓아간 길로 언제나 돌아올 수 있다.
const REACH: usize = LEASH as usize + 1;
const SIDE: usize = REACH * 2 + 1;

/// 몬스터의 길 찾기(너비 우선 탐색). 칸 수가 정해져 있어 한 번에 드는 시간에 한계가 있다.
pub(crate) struct PathFinder {
    seen: [bool; SIDE * SIDE],
    /// 살펴볼 칸과, 그곳에 가려면 처음에 걸어야 하는 방향.
    queue: Vec<(Pos, u8)>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Route {
    /// 첫걸음. 더 가까이 갈 수 없으면 `None`.
    pub dir: Option<u8>,
    /// 끝까지 갈 수 있는지.
    pub complete: bool,
}

impl PathFinder {
    pub fn new() -> Self {
        Self {
            seen: [false; SIDE * SIDE],
            queue: Vec::with_capacity(SIDE * SIDE),
        }
    }

    /// `from`에서 `goal`까지 `reach`칸 안으로 다가가는 가장 짧은 길. 그런 길이 없으면
    /// 갈 수 있는 칸 가운데 `goal`에 가장 가까운 곳으로 간다. `home` 주변만 살핀다.
    pub fn search(
        &mut self,
        home: Pos,
        from: Pos,
        goal: Pos,
        reach: u8,
        open: impl Fn(Pos) -> bool,
    ) -> Route {
        if from.distance(goal) <= reach {
            return Route {
                dir: None,
                complete: true,
            };
        }
        self.seen.fill(false);
        self.queue.clear();
        self.queue.push((from, DOWN));
        let order = directions(from, goal);
        let mut nearest = (closeness(from, goal), None);
        let mut next = 0;
        while let Some(&(at, first)) = self.queue.get(next) {
            next += 1;
            for dir in order {
                let Some(to) = at.step(dir).filter(|&to| to != from) else {
                    continue;
                };
                let Some(cell) = cell(home, to) else {
                    continue;
                };
                if std::mem::replace(&mut self.seen[cell], true) || !open(to) {
                    continue;
                }
                let first = if at == from { dir } else { first };
                if to.distance(goal) <= reach {
                    return Route {
                        dir: Some(first),
                        complete: true,
                    };
                }
                if closeness(to, goal) < nearest.0 {
                    nearest = (closeness(to, goal), Some(first));
                }
                self.queue.push((to, first));
            }
        }
        Route {
            dir: nearest.1,
            complete: false,
        }
    }
}

/// `home`이 한가운데인 네모 안에서 `pos`의 순번. 밖이면 `None`.
fn cell(home: Pos, pos: Pos) -> Option<usize> {
    let offset = |at: u8, home: u8| (usize::from(at) + REACH).checked_sub(usize::from(home));
    let (x, y) = (offset(pos.x, home.x)?, offset(pos.y, home.y)?);
    (x < SIDE && y < SIDE).then_some(y * SIDE + x)
}

/// 목표에 가까울수록 작다. 거리가 같으면 가로·세로 차이의 합을 본다.
fn closeness(pos: Pos, goal: Pos) -> (u8, u16) {
    let sum = u16::from(pos.x.abs_diff(goal.x)) + u16::from(pos.y.abs_diff(goal.y));
    (pos.distance(goal), sum)
}

/// 길이가 같은 길이 여럿이면 먼 쪽 축부터 좁히는 길을 고르게 하는 순서.
fn directions(from: Pos, to: Pos) -> [u8; 4] {
    let across = if to.x < from.x {
        [LEFT, RIGHT]
    } else {
        [RIGHT, LEFT]
    };
    let along = if to.y < from.y {
        [UP, DOWN]
    } else {
        [DOWN, UP]
    };
    if from.x.abs_diff(to.x) >= from.y.abs_diff(to.y) {
        [across[0], along[0], along[1], across[1]]
    } else {
        [along[0], across[0], across[1], along[1]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Pos = Pos { x: 100, y: 100 };

    /// `walls`를 피해 목표에 닿거나 멈출 때까지 걷고, 지나간 칸을 돌려준다.
    fn walk(walls: &[(u8, u8)], goal: (u8, u8), reach: u8) -> (Vec<Pos>, bool) {
        let mut paths = PathFinder::new();
        let goal = Pos::new(goal.0, goal.1);
        let mut trail = vec![HOME];
        loop {
            let at = trail[trail.len() - 1];
            let open = |pos: Pos| !walls.contains(&(pos.x, pos.y));
            let route = paths.search(HOME, at, goal, reach, open);
            let Some(dir) = route.dir else {
                return (trail, route.complete);
            };
            trail.push(at.step(dir).unwrap());
            assert!(trail.len() < 200, "제자리를 맴돈다");
        }
    }

    #[test]
    fn walks_straight_when_nothing_is_in_the_way() {
        let (trail, arrived) = walk(&[], (106, 100), 1);
        assert!(arrived);
        assert_eq!(trail.last(), Some(&Pos::new(105, 100)));
        assert_eq!(trail.len(), 6);
    }

    #[test]
    fn leaves_a_dead_end_and_goes_around() {
        // 오른쪽이 막힌 ㄷ자 안에서 시작한다.
        let mut walls: Vec<(u8, u8)> = (96..=104).map(|y| (103, y)).collect();
        walls.extend((98..=103).flat_map(|x| [(x, 96), (x, 104)]));
        let (trail, arrived) = walk(&walls, (106, 100), 0);
        assert!(arrived);
        assert_eq!(trail.last(), Some(&Pos::new(106, 100)));
        assert!(trail.iter().all(|pos| !walls.contains(&(pos.x, pos.y))));
    }

    #[test]
    fn stops_at_the_nearest_tile_when_there_is_no_way() {
        let moat: Vec<(u8, u8)> = (0..=255).map(|y| (104, y)).collect();
        let (trail, arrived) = walk(&moat, (107, 100), 1);
        assert!(!arrived);
        assert_eq!(trail.last(), Some(&Pos::new(103, 100)));
    }

    #[test]
    fn does_not_look_beyond_the_leash() {
        let (trail, arrived) = walk(&[], (130, 100), 1);
        assert!(!arrived);
        assert_eq!(trail.last(), Some(&Pos::new(100 + LEASH + 1, 100)));
    }

    #[test]
    fn works_in_the_corners_of_the_map() {
        let mut paths = PathFinder::new();
        for (home, goal) in [((0, 0), (5, 9)), ((255, 255), (250, 246))] {
            let (home, goal) = (Pos::new(home.0, home.1), Pos::new(goal.0, goal.1));
            assert!(paths.search(home, home, goal, 0, |_| true).complete);
        }
    }
}
