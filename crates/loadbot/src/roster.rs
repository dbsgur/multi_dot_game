//! 봇들이 저마다 받은 사실. 서로의 화면에 제대로 보이는지 견주는 데 쓴다.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use crate::map::Pos;

/// 봇마다 한 칸. 아직 없으면 0이고, 있으면 맨 위 비트를 켜고 걸음 시간과 id, 좌표를 담는다.
pub struct Roster {
    places: Vec<AtomicU64>,
    vitals: Vec<AtomicU64>,
}

const LISTED: u64 = 1 << 63;

/// 다른 봇 하나가 서버에게서 들은 자기 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peer {
    pub id: u16,
    pub at: Pos,
    /// 한 칸 가는 시간.
    pub step_ms: u16,
    /// 아직 모르면 `None`.
    pub vitals: Option<PeerVitals>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerVitals {
    pub level: u8,
    /// 환생한 횟수와 이동 은혜의 횟수.
    pub rebirths: u16,
    pub speed: u8,
    pub hp_pct: u8,
    /// 손에 든 무기의 item id.
    pub weapon: u8,
    pub dead: bool,
    /// 이 가운데 하나라도 바뀐 마지막 tick.
    pub since: u32,
}

impl PeerVitals {
    /// 위에서부터 환생 10비트, 이동 은혜 2, 레벨 5, 체력 7, 죽음 1, 무기 7, tick 32비트.
    /// 환생은 1,023번까지만 센다. 레벨은 1 이상이라 0이면 비어 있는 칸이다.
    pub fn packed(&self) -> u64 {
        let fields = [
            (u32::from(self.rebirths.min(0x3ff)), 2),
            (self.speed.into(), 5),
            (self.level.into(), 7),
            (self.hp_pct.into(), 1),
            (self.dead.into(), 7),
            (self.weapon.into(), 32),
        ];
        let above = fields
            .iter()
            .fold(0, |sum, &(value, next)| (sum | u64::from(value)) << next);
        above | u64::from(self.since)
    }

    fn unpacked(packed: u64) -> Option<Self> {
        let take = |from: u32, bits: u32| (packed >> from) & ((1 << bits) - 1);
        let level = take(47, 5) as u8;
        (level != 0).then_some(Self {
            level,
            rebirths: take(54, 10) as u16,
            speed: take(52, 2) as u8,
            hp_pct: take(40, 7) as u8,
            dead: take(39, 1) != 0,
            weapon: take(32, 7) as u8,
            since: packed as u32,
        })
    }
}

impl Roster {
    pub fn new(bots: usize) -> Self {
        let empty = || (0..bots).map(|_| AtomicU64::new(0)).collect();
        Self {
            places: empty(),
            vitals: empty(),
        }
    }

    pub fn set(&self, bot: usize, id: u16, (x, y): Pos, step_ms: u16) {
        let [hi, lo] = id.to_be_bytes();
        let packed = u64::from(step_ms) << 32 | u64::from(u32::from_be_bytes([hi, lo, x, y]));
        self.places[bot].store(LISTED | packed, Relaxed);
    }

    pub fn set_vitals(&self, bot: usize, vitals: PeerVitals) {
        self.vitals[bot].store(vitals.packed(), Relaxed);
    }

    pub fn remove(&self, bot: usize) {
        self.places[bot].store(0, Relaxed);
        self.vitals[bot].store(0, Relaxed);
    }

    /// `bot`을 뺀 나머지.
    pub fn others(&self, bot: usize) -> impl Iterator<Item = Peer> {
        self.places
            .iter()
            .zip(&self.vitals)
            .enumerate()
            .filter(move |&(other, _)| other != bot)
            .map(|(_, (place, vitals))| (place.load(Relaxed), vitals.load(Relaxed)))
            .filter(|(place, _)| place & LISTED != 0)
            .map(|(place, vitals)| {
                let [hi, lo, x, y] = (place as u32).to_be_bytes();
                Peer {
                    id: u16::from_be_bytes([hi, lo]),
                    at: (x, y),
                    step_ms: (place >> 32) as u16,
                    vitals: PeerVitals::unpacked(vitals),
                }
            })
    }
}

/// 어느 봇이든 마지막으로 본 몬스터의 자리와 체력. id마다 한 칸이고, 위쪽 32비트가 tick이라
/// 큰 값이 나중에 본 것이다. 같은 틱에는 누가 적어도 같은 값이다.
pub struct Sightings {
    places: Vec<AtomicU64>,
    hp: Vec<AtomicU64>,
    /// 한동안 보였고 이 tick에도 보이던 몬스터.
    watched: Vec<AtomicU32>,
}

impl Sightings {
    pub fn new() -> Self {
        let empty = || (0..=u16::MAX).map(|_| AtomicU64::new(0)).collect();
        Self {
            places: empty(),
            hp: empty(),
            watched: (0..=u16::MAX).map(|_| AtomicU32::new(0)).collect(),
        }
    }

    pub fn stood(&self, id: u16, tick: u32, (x, y): Pos) {
        let seen = u64::from(tick) << 32 | u64::from(u16::from_be_bytes([x, y]));
        self.places[usize::from(id)].fetch_max(seen, Relaxed);
    }

    /// `hp_pct`가 0이면 죽은 것이다. 이 id에 대해 가장 새로운 소식이면 `true`.
    pub fn had(&self, id: u16, tick: u32, hp_pct: u8) -> bool {
        let seen = u64::from(tick) << 32 | u64::from(hp_pct);
        self.hp[usize::from(id)].fetch_max(seen, Relaxed) < seen
    }

    pub fn watch(&self, id: u16, tick: u32) {
        self.watched[usize::from(id)].fetch_max(tick, Relaxed);
    }

    /// `since` 이후에 누군가 보고 있던 살아 있는 몬스터의 id와 자리.
    pub fn watched(&self, since: u32) -> impl Iterator<Item = (u16, Pos)> {
        self.watched
            .iter()
            .zip(0..=u16::MAX)
            .filter(move |(tick, _)| tick.load(Relaxed) >= since)
            .filter(|&(_, id)| self.hp_pct(id).is_some_and(|(_, hp_pct)| hp_pct > 0))
            .filter_map(|(_, id)| Some((id, self.place(id)?.1)))
    }

    /// 마지막으로 본 tick과 자리.
    pub fn place(&self, id: u16) -> Option<(u32, Pos)> {
        let (tick, seen) = unpack(&self.places[usize::from(id)])?;
        let [_, _, x, y] = seen.to_be_bytes();
        Some((tick, (x, y)))
    }

    /// 마지막으로 본 tick과 체력 비율.
    pub fn hp_pct(&self, id: u16) -> Option<(u32, u8)> {
        let (tick, seen) = unpack(&self.hp[usize::from(id)])?;
        Some((tick, seen as u8))
    }
}

fn unpack(entry: &AtomicU64) -> Option<(u32, u32)> {
    let entry = entry.load(Relaxed);
    (entry != 0).then_some(((entry >> 32) as u32, entry as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_listed_except_me() {
        let roster = Roster::new(4);
        roster.set(0, 1, (5, 6), 300);
        roster.set(1, 65_535, (255, 0), 150);
        roster.set(3, 0, (0, 0), 300);
        let vitals = PeerVitals {
            level: 30,
            rebirths: 1_023,
            speed: 2,
            hp_pct: 100,
            weapon: 66,
            dead: true,
            since: u32::MAX,
        };
        roster.set_vitals(1, vitals);
        let peer = |id, at, step_ms, vitals| Peer {
            id,
            at,
            step_ms,
            vitals,
        };
        assert_eq!(
            roster.others(0).collect::<Vec<_>>(),
            [
                peer(65_535, (255, 0), 150, Some(vitals)),
                peer(0, (0, 0), 300, None)
            ]
        );
        roster.remove(1);
        assert_eq!(roster.others(0).count(), 1);
    }

    #[test]
    fn every_vital_is_told_apart() {
        let base = PeerVitals {
            level: 1,
            rebirths: 0,
            speed: 0,
            hp_pct: 1,
            weapon: 1,
            dead: false,
            since: 1,
        };
        let others = [
            PeerVitals { level: 2, ..base },
            PeerVitals {
                rebirths: 1,
                ..base
            },
            PeerVitals { speed: 1, ..base },
            PeerVitals { hp_pct: 2, ..base },
            PeerVitals { weapon: 2, ..base },
            PeerVitals { dead: true, ..base },
            PeerVitals { since: 2, ..base },
        ];
        for other in others {
            assert_ne!(other.packed(), base.packed());
            assert_eq!(PeerVitals::unpacked(other.packed()), Some(other));
        }
        assert_eq!(PeerVitals::unpacked(0), None);
    }

    #[test]
    fn the_latest_sighting_wins_whoever_reports_first() {
        let seen = Sightings::new();
        assert_eq!((seen.place(7), seen.hp_pct(7)), (None, None));
        seen.stood(7, 10, (3, 200));
        seen.stood(7, 9, (9, 9));
        assert_eq!(seen.place(7), Some((10, (3, 200))));

        assert!(seen.had(7, 10, 40));
        assert!(!seen.had(7, 9, 100));
        assert!(seen.had(7, 12, 0));
        assert!(!seen.had(7, 12, 0), "같은 죽음을 두 번 세지 않는다");
        assert_eq!(seen.hp_pct(7), Some((12, 0)));
    }

    #[test]
    fn only_living_monsters_seen_lately_are_watched() {
        let seen = Sightings::new();
        for id in [7, 8, 9] {
            seen.stood(id, 10, (id as u8, 0));
            seen.had(id, 10, 100);
        }
        seen.watch(7, 50);
        seen.watch(8, 39);
        seen.watch(9, 50);
        seen.had(9, 51, 0);
        assert_eq!(seen.watched(40).collect::<Vec<_>>(), [(7, (7, 0))]);
    }
}
