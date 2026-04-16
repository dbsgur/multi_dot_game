//! 봇들이 저마다 받은 사실. 서로의 화면에 제대로 보이는지 견주는 데 쓴다.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use crate::map::Pos;

/// 봇마다 한 칸. 아직 없으면 0이다.
pub struct Roster {
    /// 위에서부터 있다는 표시 1비트, 걸음 시간 15, id 16, 자리 32비트.
    places: Vec<AtomicU64>,
    vitals: Vec<AtomicU64>,
    /// 위에서부터 있다는 표시 1비트, 바뀐 tick 31, 겉모습 32비트.
    looks: Vec<AtomicU64>,
    /// 위에서부터 있다는 표시 1비트, 바뀐 tick 31, 갑옷 8, 장신구 8비트.
    dresses: Vec<AtomicU64>,
}

const LISTED: u64 = 1 << 63;
/// 걸음 시간은 여기까지만 센다.
const MAX_STEP_MS: u16 = 0x7fff;

/// 자리를 32비트에 담는다. 좌표마다 16비트라 음수도 그대로 꺼낼 수 있다.
fn pack<T: Into<i16>>((x, y): (T, T)) -> u32 {
    let [x, y] = [x, y].map(|at| u32::from(at.into().cast_unsigned()));
    x << 16 | y
}

/// `pack`으로 담은 자리.
fn unpack<T: TryFrom<i16>>(packed: u32) -> (T, T) {
    let coord = |bits: u32| {
        let at = T::try_from((bits as u16).cast_signed());
        at.ok().expect("packed from the same type")
    };
    (coord(packed >> 16), coord(packed))
}

/// 다른 봇 하나가 서버에게서 들은 자기 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peer {
    pub id: u16,
    pub at: Pos,
    /// 한 칸 가는 시간.
    pub step_ms: u16,
    /// 아직 모르면 `None`.
    pub vitals: Option<PeerVitals>,
    pub look: Option<PeerLook>,
    pub dress: Option<PeerDress>,
}

/// 다른 봇 하나가 낀 갑옷과 장신구의 item id. 없으면 0이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerDress {
    pub worn: (u8, u8),
    /// 마지막으로 바뀐 tick. 접속한 뒤로 그대로면 0이다.
    pub since: u32,
}

impl PeerDress {
    fn packed(&self) -> u64 {
        let (armor, accessory) = self.worn;
        let worn = u64::from(armor) << 8 | u64::from(accessory);
        LISTED | u64::from(self.since & 0x7fff_ffff) << 16 | worn
    }

    fn unpacked(packed: u64) -> Option<Self> {
        (packed & LISTED != 0).then_some(Self {
            worn: ((packed >> 8) as u8, packed as u8),
            since: (packed >> 16) as u32 & 0x7fff_ffff,
        })
    }
}

/// 다른 봇 하나의 겉모습.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerLook {
    pub look: u32,
    /// 마지막으로 바뀐 tick. 접속한 뒤로 그대로면 0이다.
    pub since: u32,
}

impl PeerLook {
    fn packed(&self) -> u64 {
        LISTED | u64::from(self.since & 0x7fff_ffff) << 32 | u64::from(self.look)
    }

    fn unpacked(packed: u64) -> Option<Self> {
        (packed & LISTED != 0).then_some(Self {
            look: packed as u32,
            since: (packed >> 32) as u32 & 0x7fff_ffff,
        })
    }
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
    /// 위에서부터 환생 10비트, 이동 은혜 2, 레벨 5, 체력 7, 죽음 1, 무기 8, tick 31비트.
    /// 환생은 1,023번까지만 센다. 레벨은 1 이상이라 0이면 비어 있는 칸이다.
    pub fn packed(&self) -> u64 {
        let fields = [
            (u32::from(self.rebirths.min(0x3ff)), 2),
            (self.speed.into(), 5),
            (self.level.into(), 7),
            (self.hp_pct.into(), 1),
            (self.dead.into(), 8),
            (self.weapon.into(), 31),
        ];
        let above = fields
            .iter()
            .fold(0, |sum, &(value, next)| (sum | u64::from(value)) << next);
        above | u64::from(self.since & 0x7fff_ffff)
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
            weapon: take(31, 8) as u8,
            since: take(0, 31) as u32,
        })
    }
}

impl Roster {
    pub fn new(bots: usize) -> Self {
        let empty = || (0..bots).map(|_| AtomicU64::new(0)).collect();
        Self {
            places: empty(),
            vitals: empty(),
            looks: empty(),
            dresses: empty(),
        }
    }

    pub fn set(&self, bot: usize, id: u16, at: Pos, step_ms: u16) {
        let step_ms = u64::from(step_ms.min(MAX_STEP_MS));
        let packed = step_ms << 48 | u64::from(id) << 32 | u64::from(pack(at));
        self.places[bot].store(LISTED | packed, Relaxed);
    }

    pub fn set_vitals(&self, bot: usize, vitals: PeerVitals) {
        self.vitals[bot].store(vitals.packed(), Relaxed);
    }

    pub fn set_look(&self, bot: usize, look: PeerLook) {
        self.looks[bot].store(look.packed(), Relaxed);
    }

    pub fn set_dress(&self, bot: usize, dress: PeerDress) {
        self.dresses[bot].store(dress.packed(), Relaxed);
    }

    pub fn remove(&self, bot: usize) {
        self.places[bot].store(0, Relaxed);
        self.vitals[bot].store(0, Relaxed);
        self.looks[bot].store(0, Relaxed);
        self.dresses[bot].store(0, Relaxed);
    }

    /// `bot`을 뺀 나머지.
    pub fn others(&self, bot: usize) -> impl Iterator<Item = Peer> {
        let load = |of: &[AtomicU64], other: usize| of[other].load(Relaxed);
        (0..self.places.len())
            .filter(move |&other| other != bot)
            .map(move |other| (load(&self.places, other), other))
            .filter(|(place, _)| place & LISTED != 0)
            .map(move |(place, other)| Peer {
                id: (place >> 32) as u16,
                at: unpack(place as u32),
                step_ms: (place >> 48) as u16 & MAX_STEP_MS,
                vitals: PeerVitals::unpacked(load(&self.vitals, other)),
                look: PeerLook::unpacked(load(&self.looks, other)),
                dress: PeerDress::unpacked(load(&self.dresses, other)),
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

    pub fn stood(&self, id: u16, tick: u32, at: Pos) {
        let seen = u64::from(tick) << 32 | u64::from(pack(at));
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
        let (tick, seen) = latest(&self.places[usize::from(id)])?;
        Some((tick, unpack(seen)))
    }

    /// 마지막으로 본 tick과 체력 비율.
    pub fn hp_pct(&self, id: u16) -> Option<(u32, u8)> {
        let (tick, seen) = latest(&self.hp[usize::from(id)])?;
        Some((tick, seen as u8))
    }
}

fn latest(entry: &AtomicU64) -> Option<(u32, u32)> {
    let entry = entry.load(Relaxed);
    (entry != 0).then_some(((entry >> 32) as u32, entry as u32))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn places_survive_packing_even_below_zero_and_at_the_ends() {
        let ends = [-448, 703, -352, 607, i16::MIN, i16::MAX, -1, 0, 1, 255, 256];
        let mut seen = HashSet::new();
        for at in ends.iter().flat_map(|&x| ends.map(|y| (x, y))) {
            assert_eq!(unpack(pack(at)), at);
            assert!(seen.insert(pack(at)), "{at:?}");
        }
        let corners: [Pos; 4] = [(0, 0), (255, 0), (0, 255), (255, 255)];
        assert_eq!(corners.map(|at| unpack(pack(at))), corners);
    }

    #[test]
    fn everyone_listed_except_me() {
        let roster = Roster::new(4);
        roster.set(0, 1, (5, 6), 300);
        roster.set(1, 65_535, (255, 0), u16::MAX);
        roster.set(3, 0, (0, 0), 300);
        let vitals = PeerVitals {
            level: 30,
            rebirths: 1_023,
            speed: 2,
            hp_pct: 100,
            weapon: 176,
            dead: true,
            since: u32::MAX >> 1,
        };
        roster.set_vitals(1, vitals);
        let look = PeerLook {
            look: u32::MAX,
            since: u32::MAX >> 1,
        };
        roster.set_look(1, look);
        let unchanged = PeerLook { look: 0, since: 0 };
        roster.set_look(3, unchanged);
        let dress = PeerDress {
            worn: (171, 176),
            since: u32::MAX >> 1,
        };
        roster.set_dress(1, dress);
        let bare = PeerDress {
            worn: (0, 0),
            since: 0,
        };
        roster.set_dress(3, bare);
        let peer = |id, at, step_ms, vitals, look, dress| Peer {
            id,
            at,
            step_ms,
            vitals,
            look: Some(look),
            dress: Some(dress),
        };
        assert_eq!(
            roster.others(0).collect::<Vec<_>>(),
            [
                peer(65_535, (255, 0), MAX_STEP_MS, Some(vitals), look, dress),
                peer(0, (0, 0), 300, None, unchanged, bare)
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
            PeerVitals {
                weapon: 176,
                ..base
            },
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
            seen.stood(id, 10, (7, 0));
            seen.had(id, 10, 100);
        }
        seen.watch(7, 50);
        seen.watch(8, 39);
        seen.watch(9, 50);
        seen.had(9, 51, 0);
        assert_eq!(seen.watched(40).collect::<Vec<_>>(), [(7, (7, 0))]);
    }
}
