use crate::grid::Grid;
use crate::map::Pos;

/// 한 사람에게 보이는 플레이어의 최대 수.
pub const VIEW_CAP: usize = 50;
/// 한 사람에게 보이는 몬스터의 최대 수.
pub const MONSTER_VIEW_CAP: usize = 64;
/// 보이는 목록을 다시 계산하는 간격(틱).
pub(crate) const VIEW_PERIOD: u32 = 5;
/// 한 칸을 한 틱 안에 걷는 사람의 간격. 그사이에 화면 가장자리 너머까지 가지 않게 짧다.
const QUICK_VIEW_PERIOD: u32 = 3;

/// 한 칸에 `step_ms`가 걸리는 사람의 목록을 다시 계산하는 간격(틱).
pub(crate) fn view_period(step_ms: u16) -> u32 {
    if u64::from(step_ms) <= crate::TICK_MS {
        QUICK_VIEW_PERIOD
    } else {
        VIEW_PERIOD
    }
}
/// 이미 보이던 대상은 이만큼 가까운 것으로 쳐서 경계에서 깜빡이지 않게 한다.
const KEEP_BONUS: u32 = 2;

/// 누가 누구를 보고 있는지. 대상과 보는 사람 모두 자리 번호로 가리킨다.
/// 대상은 플레이어이거나 몬스터이고, 둘은 표를 따로 쓴다.
pub(crate) struct Views {
    cap: usize,
    /// 근처에 있으면 `cap`에 밀리지 않고 언제나 보이는 대상.
    pub always: Option<u16>,
    /// 보는 사람 → 보이는 대상들.
    visible: Vec<Vec<u16>>,
    /// 대상 → 그 대상을 보고 있는 사람들.
    viewers: BitRows,
    /// 마지막 [`Self::refresh`]에서 새로 보이거나 안 보이게 된 대상.
    pub entered: Vec<u16>,
    pub left: Vec<u16>,
    marks: Vec<Mark>,
    candidates: Vec<u32>,
}

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    None,
    Seen,
    Kept,
}

impl Views {
    pub fn new(viewers: usize, targets: usize, cap: usize) -> Self {
        Self {
            cap,
            always: None,
            visible: vec![Vec::with_capacity(cap); viewers],
            viewers: BitRows::new(targets, viewers),
            entered: Vec::new(),
            left: Vec::new(),
            marks: vec![Mark::None; targets],
            candidates: Vec::new(),
        }
    }

    pub fn visible(&self, viewer: u16) -> &[u16] {
        &self.visible[usize::from(viewer)]
    }

    pub fn viewers(&self, target: u16) -> impl Iterator<Item = u16> {
        bits(self.viewer_bits(target))
    }

    /// `target`을 보고 있는 사람의 자리 번호를 비트로 적은 것.
    pub fn viewer_bits(&self, target: u16) -> &[u64] {
        &self.viewers.words[self.viewers.row(target)]
    }

    /// `at`에 있는 `viewer`에게 보일 대상을 가까운 순서로 `cap`개까지 다시 고른다.
    /// `exclude`는 보는 사람 자신의 자리.
    pub fn refresh(&mut self, grid: &Grid, viewer: u16, at: Pos, exclude: Option<u16>) {
        self.entered.clear();
        self.left.clear();
        self.candidates.clear();

        let visible = &mut self.visible[usize::from(viewer)];
        for &slot in visible.iter() {
            self.marks[usize::from(slot)] = Mark::Seen;
        }

        // 거리가 같으면 두 자리 번호의 XOR로 순서를 정한다. 모두가 같은 50명만 보게 되면
        // 나머지의 말은 아무에게도 들리지 않는다. XOR은 서로에게 같은 값이라
        // 한곳에 몰려 있어도 대체로 서로를 본다.
        for entry in grid.around(at) {
            if Some(entry.slot) == exclude {
                continue;
            }
            let penalty = match self.marks[usize::from(entry.slot)] {
                Mark::Seen => 0,
                _ => KEEP_BONUS,
            };
            let score = match self.always == Some(entry.slot) {
                true => 0,
                false => u32::from(at.distance(entry.pos)) + penalty,
            };
            self.candidates
                .push(score << 16 | u32::from(entry.slot ^ viewer));
        }
        if self.candidates.len() > self.cap {
            self.candidates.select_nth_unstable(self.cap - 1);
            self.candidates.truncate(self.cap);
        }

        for &candidate in &self.candidates {
            let slot = candidate as u16 ^ viewer;
            let mark = &mut self.marks[usize::from(slot)];
            if *mark == Mark::Seen {
                *mark = Mark::Kept;
            } else {
                self.entered.push(slot);
            }
        }
        visible.retain(|&slot| {
            let kept = self.marks[usize::from(slot)] == Mark::Kept;
            self.marks[usize::from(slot)] = Mark::None;
            if !kept {
                self.left.push(slot);
            }
            kept
        });
        visible.extend_from_slice(&self.entered);

        for &slot in &self.entered {
            self.viewers.set(slot, viewer);
        }
        for &slot in &self.left {
            self.viewers.clear(slot, viewer);
        }
    }

    /// 대상이 사라졌다. 보고 있던 사람마다 `on_viewer`를 부른다.
    pub fn remove_target(&mut self, target: u16, mut on_viewer: impl FnMut(u16)) {
        for viewer in bits(&self.viewers.words[self.viewers.row(target)]) {
            let visible = &mut self.visible[usize::from(viewer)];
            if let Some(at) = visible.iter().position(|&slot| slot == target) {
                visible.swap_remove(at);
            }
            on_viewer(viewer);
        }
        self.viewers.clear_row(target);
    }

    pub fn remove_viewer(&mut self, viewer: u16) {
        for target in self.visible[usize::from(viewer)].drain(..) {
            self.viewers.clear(target, viewer);
        }
    }
}

/// 대상마다 한 줄씩, 보는 사람을 비트로 적은 표.
struct BitRows {
    words_per_row: usize,
    words: Vec<u64>,
}

impl BitRows {
    fn new(rows: usize, columns: usize) -> Self {
        let words_per_row = columns.div_ceil(64);
        Self {
            words_per_row,
            words: vec![0; rows * words_per_row],
        }
    }

    fn row(&self, row: u16) -> std::ops::Range<usize> {
        let start = usize::from(row) * self.words_per_row;
        start..start + self.words_per_row
    }

    fn set(&mut self, row: u16, column: u16) {
        let start = self.row(row).start;
        self.words[start + usize::from(column / 64)] |= 1 << (column % 64);
    }

    fn clear(&mut self, row: u16, column: u16) {
        let start = self.row(row).start;
        self.words[start + usize::from(column / 64)] &= !(1 << (column % 64));
    }

    fn clear_row(&mut self, row: u16) {
        let range = self.row(row);
        self.words[range].fill(0);
    }
}

/// 켜진 비트의 번호를 작은 것부터.
pub(crate) fn bits(words: &[u64]) -> impl Iterator<Item = u16> {
    words.iter().enumerate().flat_map(|(i, &word)| {
        let mut rest = word;
        std::iter::from_fn(move || {
            if rest == 0 {
                return None;
            }
            let bit = rest.trailing_zeros() as usize;
            rest &= rest - 1;
            Some((i * 64 + bit) as u16)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(mut v: Vec<u16>) -> Vec<u16> {
        v.sort_unstable();
        v
    }

    #[test]
    fn the_quick_have_their_view_refreshed_more_often() {
        assert_eq!([300, 200, 150, 100, 75].map(view_period), [5, 5, 5, 3, 3]);
    }

    #[test]
    fn bit_rows_iterate_in_order_across_words() {
        let mut rows = BitRows::new(3, 200);
        for column in [0, 63, 64, 127, 199] {
            rows.set(1, column);
        }
        rows.clear(1, 64);
        let columns = |rows: &BitRows, row| bits(&rows.words[rows.row(row)]).collect::<Vec<_>>();
        assert_eq!(columns(&rows, 1), [0, 63, 127, 199]);
        assert!(columns(&rows, 0).is_empty());
        rows.clear_row(1);
        assert!(columns(&rows, 1).is_empty());
    }

    #[test]
    fn keeps_the_nearest_within_the_cap() {
        let me = Pos::new(128, 128);
        let mut grid = Grid::new(11);
        grid.insert(0, me);
        for slot in 1..=10 {
            grid.insert(slot, Pos::new(128 + slot as i16, 128));
        }
        let mut views = Views::new(11, 11, 3);
        views.refresh(&grid, 0, me, Some(0));
        assert_eq!(sorted(views.entered.clone()), [1, 2, 3]);
        assert_eq!(sorted(views.visible(0).to_vec()), [1, 2, 3]);
        assert_eq!(views.viewers(2).collect::<Vec<_>>(), [0]);
        assert_eq!(views.viewers(4).count(), 0);
    }

    #[test]
    fn a_newcomer_must_be_clearly_closer_to_push_someone_out() {
        let me = Pos::new(128, 128);
        let mut grid = Grid::new(3);
        grid.insert(0, me);
        grid.insert(1, Pos::new(134, 128)); // 거리 6
        let mut views = Views::new(3, 3, 1);
        views.refresh(&grid, 0, me, Some(0));
        assert_eq!(views.visible(0), [1]);

        // 1칸 더 가까운 정도로는 바뀌지 않는다.
        let mut at = Pos::new(133, 128);
        grid.insert(2, at);
        views.refresh(&grid, 0, me, Some(0));
        assert_eq!(views.visible(0), [1]);
        assert!(views.entered.is_empty() && views.left.is_empty());

        // 3칸 가까워지면 바뀐다.
        grid.relocate(2, at, Pos::new(131, 128));
        at = Pos::new(131, 128);
        views.refresh(&grid, 0, me, Some(0));
        assert_eq!(views.visible(0), [2]);
        assert_eq!((&views.entered[..], &views.left[..]), (&[2][..], &[1][..]));

        // 이번에는 2번이 보이던 쪽이라 비슷한 거리에서는 유지된다.
        grid.relocate(2, at, Pos::new(135, 128));
        views.refresh(&grid, 0, me, Some(0));
        assert_eq!(views.visible(0), [2]);
    }

    #[test]
    fn a_packed_crowd_mostly_sees_each_other() {
        let at = Pos::new(128, 128);
        let mut grid = Grid::new(1000);
        for slot in 0..1000 {
            grid.insert(slot, at);
        }
        let mut views = Views::new(1000, 1000, VIEW_CAP);
        for slot in 0..1000 {
            views.refresh(&grid, slot, at, Some(slot));
        }
        for slot in 0..1000 {
            assert_eq!(views.visible(slot).len(), VIEW_CAP);
            assert!(views.viewers(slot).count() >= 30, "slot {slot}");
        }
    }
}
