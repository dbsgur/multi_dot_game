//! 고를 수 있는 겉모습과, 그것을 바꾸는 규칙.

use protocol::look::PARTS;
use protocol::reject;
use rand::RngExt;
use rand::rngs::SmallRng;
use rand::seq::IteratorRandom;
use serde::Deserialize;
use serde::de::IgnoredAny;

/// 바꾼 뒤 이만큼(틱)은 다시 바꿀 수 없다.
const CHANGE_TICKS: u32 = 10;
/// 겉모습의 어느 부분도 아닌 비트.
const SPARE_BITS: std::ops::Range<u32> = 18..32;

/// `looks.json`. 부분마다 고를 수 있는 가짓수만 쓴다.
#[derive(Deserialize)]
#[serde(from = "File")]
pub struct Looks {
    /// `PARTS`의 차례다.
    counts: [u32; PARTS.len()],
}

#[derive(Deserialize)]
struct File {
    races: Vec<IgnoredAny>,
    sexes: Vec<IgnoredAny>,
    hairs: Vec<IgnoredAny>,
    hair_colors: Vec<IgnoredAny>,
    outfits: Vec<IgnoredAny>,
    outfit_colors: Vec<IgnoredAny>,
}

impl From<File> for Looks {
    fn from(file: File) -> Self {
        let lists = [
            file.races,
            file.sexes,
            file.hairs,
            file.hair_colors,
            file.outfits,
            file.outfit_colors,
        ];
        Self {
            counts: lists.map(|list| list.len() as u32),
        }
    }
}

impl Looks {
    /// 부분마다 목록에 있는 번호이고 남는 비트가 비어 있는지.
    pub fn allows(&self, look: u32) -> bool {
        let parts = PARTS
            .iter()
            .fold(0, |sum, part| sum | part.put(part.of(look)));
        let mut listed = PARTS.iter().zip(self.counts);
        parts == look && listed.all(|(part, count)| part.of(look) < count)
    }

    /// 고를 수 있는 것 가운데 아무것.
    pub fn any(&self, rng: &mut SmallRng) -> u32 {
        let listed = PARTS.iter().zip(self.counts);
        listed.fold(0, |look, (part, count)| {
            look | part.put(rng.random_range(0..count))
        })
    }

    /// `look`이 아닌 것 가운데 아무것. 고를 것이 하나뿐이면 `None`.
    pub fn another(&self, look: u32, rng: &mut SmallRng) -> Option<u32> {
        let mut tries = (0..8).map(|_| self.any(rng));
        tries.find(|&other| other != look)
    }

    /// 고를 수 없는 것. 한 부분이 목록의 끝을 하나 넘었거나, 어느 부분도 아닌 비트가 켜져 있다.
    pub fn unknown(&self, rng: &mut SmallRng) -> u32 {
        let look = self.any(rng);
        let listed = PARTS.iter().zip(self.counts);
        let beyond = listed.filter(|(part, count)| (*count as usize) < part.room());
        match beyond.choose(rng) {
            Some((part, count)) if rng.random() => {
                look & !part.put(part.of(look)) | part.put(count)
            }
            _ => look | 1 << rng.random_range(SPARE_BITS),
        }
    }
}

/// 겉모습을 바꾸려는 사람.
#[derive(Debug, Clone, Copy)]
pub struct Dresser {
    pub look: u32,
    /// 지난번에 바뀐 것을 들은 tick.
    pub last: Option<u32>,
}

impl Dresser {
    /// `look`으로 바꿔 달라는 요청의 답을 `tick`에 들을 때, 바뀌는지나 거절 번호.
    /// 이미 그 모습이면 바뀌지도 거절되지도 않는다. 까닭이 여럿이면 서버와 같은 차례로 본다.
    pub fn wear(&self, looks: &Looks, look: u32, tick: u32) -> Result<bool, u8> {
        if !looks.allows(look) {
            return Err(reject::NOT_FOUND);
        }
        if look == self.look {
            return Ok(false);
        }
        match self.last {
            Some(last) if tick < last + CHANGE_TICKS => Err(reject::COOLDOWN),
            _ => Ok(true),
        }
    }
}

#[cfg(test)]
mod tests {
    use protocol::look::{HAIR, OUTFIT_COLOR, RACE, SEX};
    use rand::SeedableRng;

    use super::*;
    use crate::rules::tests::RULES;

    #[test]
    fn a_look_is_one_choice_from_every_list_and_nothing_else() {
        let looks = &RULES.looks;
        assert!(looks.allows(0));
        let [races, sexes, hairs, .., colors] = looks.counts;
        let last = RACE.put(races - 1) | SEX.put(sexes - 1) | HAIR.put(hairs - 1);
        assert!(looks.allows(last | OUTFIT_COLOR.put(colors - 1)));
        for (part, count) in PARTS.iter().zip(looks.counts) {
            assert!(looks.allows(part.put(count - 1)));
            assert!(!looks.allows(part.put(count)) || count as usize == part.room());
        }
        assert!(SPARE_BITS.clone().all(|bit| !looks.allows(1 << bit)));
        let ends = PARTS.iter().map(|part| part.shift + part.bits);
        assert_eq!(ends.max(), Some(SPARE_BITS.start));
    }

    #[test]
    fn what_a_bot_picks_is_allowed_unless_it_means_to_be_refused() {
        let looks = &RULES.looks;
        let mut rng = SmallRng::seed_from_u64(3);
        let mut picked = std::collections::HashSet::new();
        for _ in 0..500 {
            let look = looks.any(&mut rng);
            assert!(looks.allows(look));
            let other = looks.another(look, &mut rng).unwrap();
            assert!(looks.allows(other) && other != look);
            assert!(!looks.allows(looks.unknown(&mut rng)));
            picked.insert(look);
        }
        assert!(picked.len() > 100);
    }

    #[test]
    fn a_look_changes_once_a_second_and_the_same_one_is_no_change() {
        let looks = &RULES.looks;
        let new = RACE.put(1);
        let fresh = Dresser {
            look: 0,
            last: None,
        };
        assert_eq!(fresh.wear(looks, new, 5), Ok(true));
        assert_eq!(fresh.wear(looks, 0, 5), Ok(false));
        let changed = Dresser {
            look: new,
            last: Some(100),
        };
        assert_eq!(changed.wear(looks, 0, 109), Err(reject::COOLDOWN));
        assert_eq!(changed.wear(looks, 0, 110), Ok(true));
        // 없는 것은 언제나 없다고 하고, 같은 것은 막 바꾼 뒤에도 거절하지 않는다.
        assert_eq!(changed.wear(looks, 1 << 18, 101), Err(reject::NOT_FOUND));
        assert_eq!(changed.wear(looks, new, 101), Ok(false));
    }
}
