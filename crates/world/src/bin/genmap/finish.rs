//! 다 그린 뒤의 마무리. 다닐 수 있는 넓은 자리는 건드리지 않으므로 한 번씩이면 된다.

use world::{Map, Pos};

use crate::canvas::{Canvas, SIZE, cells, tile::*};
use crate::wild::tree_on;

/// 마을에서 두 칸 폭으로 걸어갈 수 없는 자리는 막는다. 갇힌 빈터와 한 칸짜리 샛길이 없어진다.
pub fn fill_narrow_gaps(map: &mut Canvas) {
    let before = Map::load(map.tiles()).expect("map is complete");
    for ((x, y), roomy) in cells().zip(two_wide_reach(&before)) {
        if roomy || !before.is_walkable(Pos::new(x as i16, y as i16)) {
            continue;
        }
        let shores = beside(x, y).filter(|&(x, y)| map.tile(x, y) == WATER);
        if shores.count() >= 2 {
            map.lay(x, y, WATER);
        } else if map.ground(x, y) == DIRT {
            map.put(x, y, ROCK);
        } else {
            map.put(x, y, tree_on(map.ground(x, y)));
        }
    }
}

/// 마을에서 2×2 크기로 걸어 다닐 때 밟을 수 있는 칸.
pub fn two_wide_reach(map: &Map) -> Vec<bool> {
    const BODY: [(i32, i32); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];
    let inside = |v: i32| (0..SIZE).contains(&v);
    let open =
        |x: i32, y: i32| inside(x) && inside(y) && map.is_walkable(Pos::new(x as i16, y as i16));
    let at = |x: i32, y: i32| (y * SIZE + x) as usize;

    let mut reached = vec![false; (SIZE * SIZE) as usize];
    let mut visited = reached.clone();
    let mut queue = vec![(SIZE / 2, SIZE / 2)];
    while let Some((x, y)) = queue.pop() {
        let fits = BODY.iter().all(|(dx, dy)| open(x + dx, y + dy));
        if !fits || std::mem::replace(&mut visited[at(x, y)], true) {
            continue;
        }
        for (dx, dy) in BODY {
            reached[at(x + dx, y + dy)] = true;
        }
        queue.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
    }
    reached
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

/// 상하좌우 네 칸. 맵 가장자리는 늘 막혀 있어 부르지 않는다.
fn beside(x: i32, y: i32) -> impl Iterator<Item = (i32, i32)> {
    [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].into_iter()
}
