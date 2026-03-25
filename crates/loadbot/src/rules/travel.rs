//! 안전지대 사이를 바로 건너가는 규칙.

use protocol::reject;

use super::{Zone, in_town, zone_at, zones};
use crate::map::Pos;

/// 건너간 뒤 이만큼(틱)은 다시 건너갈 수 없다.
const TRAVEL_TICKS: u32 = 30;

/// 가 본 안전지대. `zones.json`에 나오는 차례대로 비트 하나씩이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visited(pub u8);

impl Visited {
    /// `at`에 접속한 사람의 것으로 맞는지. 처음 마을과 선 곳은 켜져 있고 없는 곳은 켜지지 않는다.
    pub fn is_sound(self, at: Pos) -> bool {
        let all = zones().iter().fold(0, |all, zone| all | bit(zone));
        self.0 & 1 == 1 && self.0 & !all == 0 && self.with(at) == self
    }

    pub fn has(self, zone: &Zone) -> bool {
        self.0 & bit(zone) != 0
    }

    /// `at`에 발을 들인 다음.
    pub fn with(self, at: Pos) -> Self {
        Self(self.0 | zone_at(at).map_or(0, bit))
    }
}

/// 안전지대가 아니면 0이다.
fn bit(zone: &Zone) -> u8 {
    let mut towns = zones().iter().filter(|zone| zone.safe);
    let place = towns.position(|town| town.id == zone.id);
    place.map_or(0, |place| 1 << place)
}

/// 건너가려는 사람.
pub struct Traveller {
    pub at: Pos,
    pub visited: Visited,
    /// 지난번에 건너간 것을 들은 tick.
    pub last: Option<u32>,
}

impl Traveller {
    /// `zone`번 구역으로 보내 달라는 요청의 답을 `tick`에 들을 때, 가게 되는 안전지대나 거절 번호.
    /// 까닭이 여럿이면 서버와 같은 차례로 본다.
    pub fn reach(&self, zone: u8, tick: u32) -> Result<&'static Zone, u8> {
        if !in_town(self.at) {
            return Err(reject::OUT_OF_RANGE);
        }
        let mut known = zones().iter().filter(|zone| self.visited.has(zone));
        let to = known.find(|to| to.id == zone).ok_or(reject::NOT_FOUND)?;
        if zone_at(self.at).is_some_and(|here| here.id == zone) {
            return Err(reject::OUT_OF_RANGE);
        }
        match self.last {
            Some(last) if tick < last + TRAVEL_TICKS => Err(reject::COOLDOWN),
            _ => Ok(to),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOWN: Pos = (128, 128);
    const EAST: Pos = (336, 119);

    #[test]
    fn a_bit_is_lit_for_each_town_one_sets_foot_in() {
        let first = Visited(1);
        assert_eq!(first.with(TOWN), first);
        assert_eq!(first.with((90, 128)), first, "안전지대가 아니다");
        assert_eq!(first.with(EAST), Visited(0b11));
        let all = [(-80, 119), (123, -68), (135, 320)];
        let all = all.iter().fold(first, |visited, &at| visited.with(at));
        assert_eq!(all, Visited(0b11101));
        let known: Vec<_> = zones().iter().filter(|zone| all.has(zone)).collect();
        let known: Vec<_> = known.iter().map(|zone| zone.id).collect();
        assert_eq!(known, [0, 5, 6, 7]);
        assert!(first.is_sound(TOWN) && all.is_sound(TOWN) && Visited(0b11111).is_sound(EAST));
        assert!(!Visited(0).is_sound(TOWN) && !Visited(0b10).is_sound(EAST));
        assert!(!all.is_sound(EAST), "선 곳");
        assert!(!Visited(0b10_0001).is_sound(TOWN), "여섯째는 없다");
    }

    #[test]
    fn each_refusal_gives_the_first_reason() {
        let reach = |at, visited, last, zone| {
            let traveller = Traveller {
                at,
                visited: Visited(visited),
                last,
            };
            traveller.reach(zone, 130).map(|to| to.id)
        };
        assert_eq!(reach(TOWN, 0b11, None, 4), Ok(4));
        assert_eq!(reach(EAST, 0b11, Some(100), 0), Ok(0));
        assert_eq!(reach(EAST, 0b11, Some(101), 0), Err(reject::COOLDOWN));
        // 안전지대 밖이면 무엇을 청했든 그것이 까닭이다.
        assert_eq!(reach((90, 128), 1, None, 4), Err(reject::OUT_OF_RANGE));
        // 가 보지 않은 곳, 안전지대가 아닌 구역, 없는 구역.
        for zone in [5, 1, 99] {
            assert_eq!(reach(TOWN, 0b11, Some(129), zone), Err(reject::NOT_FOUND));
        }
        let here = Err(reject::OUT_OF_RANGE);
        assert_eq!(reach(TOWN, 0b11, Some(129), 0), here, "지금 있는 곳");
    }
}
