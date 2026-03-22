use crate::map::{HEIGHT, LEFT, Pos, TOP, WIDTH};

const SECTOR: usize = 16;
const COLUMNS: usize = WIDTH.div_ceil(SECTOR);
const ROWS: usize = HEIGHT.div_ceil(SECTOR);
/// 자기 구역에서 몇 구역 떨어진 곳까지 보는지.
const REACH_X: usize = 2;
const REACH_Y: usize = 1;

#[derive(Clone, Copy)]
pub(crate) struct Entry {
    pub slot: u16,
    pub pos: Pos,
}

/// 구역별로 누가 어디 있는지. 후보를 훑을 때 다른 배열을 읽지 않도록 좌표도 함께 둔다.
pub(crate) struct Grid {
    sectors: Vec<Vec<Entry>>,
    /// 자리 번호 → 구역 목록 안의 위치.
    index: Vec<u16>,
}

impl Grid {
    pub fn new(capacity: usize) -> Self {
        Self {
            sectors: vec![Vec::new(); COLUMNS * ROWS],
            index: vec![0; capacity],
        }
    }

    pub fn insert(&mut self, slot: u16, pos: Pos) {
        let sector = &mut self.sectors[sector_of(pos)];
        self.index[usize::from(slot)] = sector.len() as u16;
        sector.push(Entry { slot, pos });
    }

    pub fn remove(&mut self, slot: u16, pos: Pos) {
        let sector = &mut self.sectors[sector_of(pos)];
        let at = usize::from(self.index[usize::from(slot)]);
        debug_assert_eq!(sector[at].slot, slot);
        sector.swap_remove(at);
        if let Some(moved) = sector.get(at) {
            self.index[usize::from(moved.slot)] = at as u16;
        }
    }

    pub fn relocate(&mut self, slot: u16, from: Pos, to: Pos) {
        if sector_of(from) == sector_of(to) {
            let at = usize::from(self.index[usize::from(slot)]);
            self.sectors[sector_of(from)][at].pos = to;
        } else {
            self.remove(slot, from);
            self.insert(slot, to);
        }
    }

    /// `pos`에서 보이는 5×3 구역 안의 모두.
    pub fn around(&self, pos: Pos) -> impl Iterator<Item = &Entry> {
        let (sx, sy) = sector(pos);
        let xs = sx.saturating_sub(REACH_X)..=(sx + REACH_X).min(COLUMNS - 1);
        let ys = sy.saturating_sub(REACH_Y)..=(sy + REACH_Y).min(ROWS - 1);
        ys.flat_map(move |y| xs.clone().map(move |x| y * COLUMNS + x))
            .flat_map(|sector| &self.sectors[sector])
    }
}

/// 서로의 5×3 구역 안에 있는지.
pub(crate) fn in_sight(a: Pos, b: Pos) -> bool {
    let ((ax, ay), (bx, by)) = (sector(a), sector(b));
    ax.abs_diff(bx) <= REACH_X && ay.abs_diff(by) <= REACH_Y
}

/// 몇 번째 열과 줄의 구역인지.
fn sector(pos: Pos) -> (usize, usize) {
    let (x, y) = ((pos.x - LEFT) as usize, (pos.y - TOP) as usize);
    (x / SECTOR, y / SECTOR)
}

fn sector_of(pos: Pos) -> usize {
    let (x, y) = sector(pos);
    y * COLUMNS + x
}

#[cfg(test)]
mod tests {
    use super::*;

    fn around(grid: &Grid, pos: Pos) -> Vec<u16> {
        let mut slots: Vec<u16> = grid.around(pos).map(|e| e.slot).collect();
        slots.sort_unstable();
        slots
    }

    #[test]
    fn sees_two_sectors_sideways_and_one_up_and_down() {
        let mut grid = Grid::new(8);
        let me = Pos::new(130, 130); // 구역 (8, 8)
        grid.insert(0, Pos::new(96, 112)); // (6, 7)
        grid.insert(1, Pos::new(175, 159)); // (10, 9)
        grid.insert(2, Pos::new(95, 130)); // (5, 8)
        grid.insert(3, Pos::new(176, 130)); // (11, 8)
        grid.insert(4, Pos::new(130, 111)); // (8, 6)
        grid.insert(5, Pos::new(130, 160)); // (8, 10)
        assert_eq!(around(&grid, me), [0, 1]);
        for entry in grid.sectors.iter().flatten() {
            assert_eq!(in_sight(me, entry.pos), entry.slot <= 1);
        }
    }

    #[test]
    fn corners_do_not_wrap_around() {
        let mut grid = Grid::new(4);
        grid.insert(0, Pos::new(0, 0));
        grid.insert(1, Pos::new(255, 0));
        grid.insert(2, Pos::new(0, 255));
        grid.insert(3, Pos::new(255, 255));
        assert_eq!(around(&grid, Pos::new(0, 0)), [0]);
        assert_eq!(around(&grid, Pos::new(255, 255)), [3]);
    }

    #[test]
    fn survives_moving_and_removing() {
        let mut grid = Grid::new(4);
        let (a, b) = (Pos::new(10, 10), Pos::new(200, 200));
        for slot in 0..3 {
            grid.insert(slot, a);
        }
        grid.relocate(0, a, b);
        grid.relocate(2, a, Pos::new(11, 10));
        grid.remove(1, a);
        assert_eq!(around(&grid, a), [2]);
        assert_eq!(around(&grid, b), [0]);
        grid.remove(2, Pos::new(11, 10));
        assert_eq!(around(&grid, a), [0u16; 0]);
    }
}
