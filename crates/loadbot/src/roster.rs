//! 봇들이 서버에서 실제로 서 있는 자리. 서로의 화면에 제대로 보이는지 견주는 데 쓴다.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::map::Pos;

/// 봇마다 한 칸. 아직 없으면 0이고, 있으면 맨 위 비트를 켜고 id와 좌표를 담는다.
pub struct Roster(Vec<AtomicU64>);

const LISTED: u64 = 1 << 63;

impl Roster {
    pub fn new(bots: usize) -> Self {
        Self((0..bots).map(|_| AtomicU64::new(0)).collect())
    }

    pub fn set(&self, bot: usize, id: u16, (x, y): Pos) {
        let [hi, lo] = id.to_be_bytes();
        let packed = u32::from_be_bytes([hi, lo, x, y]);
        self.0[bot].store(LISTED | u64::from(packed), Relaxed);
    }

    pub fn remove(&self, bot: usize) {
        self.0[bot].store(0, Relaxed);
    }

    /// `bot`을 뺀 나머지의 id와 자리.
    pub fn others(&self, bot: usize) -> impl Iterator<Item = (u16, Pos)> {
        self.0
            .iter()
            .enumerate()
            .filter(move |&(other, _)| other != bot)
            .map(|(_, entry)| entry.load(Relaxed))
            .filter(|entry| entry & LISTED != 0)
            .map(|entry| {
                let [hi, lo, x, y] = (entry as u32).to_be_bytes();
                (u16::from_be_bytes([hi, lo]), (x, y))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_listed_except_me() {
        let roster = Roster::new(4);
        roster.set(0, 1, (5, 6));
        roster.set(1, 65_535, (255, 0));
        roster.set(3, 0, (0, 0));
        assert_eq!(
            roster.others(0).collect::<Vec<_>>(),
            [(65_535, (255, 0)), (0, (0, 0))]
        );
        roster.remove(1);
        assert_eq!(roster.others(0).count(), 1);
    }
}
