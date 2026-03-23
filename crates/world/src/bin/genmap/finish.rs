//! 다 그린 뒤의 마무리. 다닐 수 있는 넓은 자리는 건드리지 않으므로 한 번씩이면 된다.

use crate::canvas::{Canvas, cells, tile::*};
use crate::data::{is_barren, is_walkable};
use crate::layout::{CENTER, beside};
use crate::wild::tree_on;

/// `start`에서 두 칸 폭으로 걸어갈 수 없는 자리는 막는다. 갇힌 빈터와 한 칸짜리 샛길이 없어진다.
/// 물가면 물이 되고, 아니면 `blocker`가 자리와 바닥을 보고 고른 것이 선다. 막은 칸을 돌려준다.
pub fn fill_narrow_gaps(
    map: &mut Canvas,
    start: (i32, i32),
    blocker: impl Fn(i32, i32, u8) -> u8,
) -> Vec<(i32, i32)> {
    let area = map.area();
    let reached = two_wide_reach(map, start);
    let narrow: Vec<_> = area
        .cells()
        .zip(reached)
        .filter(|&((x, y), roomy)| !roomy && is_walkable(map.tile(x, y)))
        .map(|(cell, _)| cell)
        .collect();
    for &(x, y) in &narrow {
        let mut pools = beside(x, y)
            .filter(|&(x, y)| area.contains(x, y))
            .map(|(x, y)| map.tile(x, y))
            .filter(|&tile| is_pool(tile));
        let tile = match (pools.next(), pools.next()) {
            (Some(pool), Some(_)) => pool,
            _ => blocker(x, y, map.ground(x, y)),
        };
        map.set(x, y, tile);
    }
    narrow
}

/// `start`에서 2×2 크기로 걸어 다닐 때 밟을 수 있는 칸.
pub fn two_wide_reach(map: &Canvas, start: (i32, i32)) -> Vec<bool> {
    const BODY: [(i32, i32); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];
    let area = map.area();
    let open: Vec<bool> = area
        .cells()
        .map(|(x, y)| is_walkable(map.tile(x, y)))
        .collect();
    let is_open = |x: i32, y: i32| area.contains(x, y) && open[map.index(x, y)];

    let mut reached = vec![false; open.len()];
    let mut visited = reached.clone();
    let mut queue = vec![start];
    while let Some((x, y)) = queue.pop() {
        let fits = BODY.iter().all(|(dx, dy)| is_open(x + dx, y + dy));
        if !fits || std::mem::replace(&mut visited[map.index(x, y)], true) {
            continue;
        }
        for (dx, dy) in BODY {
            reached[map.index(x + dx, y + dy)] = true;
        }
        queue.extend(beside(x, y));
    }
    reached
}

/// 옛 맵의 좁은 자리를 메우는 것.
pub fn old_blocker(_: i32, _: i32, ground: u8) -> u8 {
    if ground == DIRT {
        ROCK
    } else {
        tree_on(ground)
    }
}

/// 브라우저는 돌 밑에 옆 칸의 맨땅을 깔고, 옆에 맨땅이 없으면 풀밭을 깐다.
/// 메마른 숲 한가운데에 풀밭이 보이지 않게 그런 돌은 나무로 바꾼다.
pub fn settle_rocks(map: &mut Canvas) {
    let barren = |tile| matches!(tile, DRY_GRASS | DIRT | ASH | CRACKED);
    for (x, y) in cells() {
        if map.tile(x, y) != ROCK || !barren(map.ground(x, y)) {
            continue;
        }
        if !beside(x, y).any(|(x, y)| barren(map.tile(x, y))) {
            map.put(x, y, tree_on(map.ground(x, y)));
        }
    }
}

/// 바깥 땅의 돌도 옆에 맨땅이 있어야 제 바닥에 놓인다.
pub fn settle_outer_rocks(map: &mut Canvas, blocker: impl Fn(i32, i32, u8) -> u8) {
    let area = map.area();
    for (x, y) in area.cells() {
        if map.tile(x, y) != ROCK || CENTER.contains(x, y) {
            continue;
        }
        let settled = beside(x, y)
            .filter(|&(x, y)| area.contains(x, y))
            .any(|(x, y)| is_barren(map.tile(x, y)));
        if !settled {
            map.set(x, y, blocker(x, y, map.ground(x, y)));
        }
    }
}
