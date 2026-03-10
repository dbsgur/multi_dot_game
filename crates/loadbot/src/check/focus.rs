//! 전념. 어떤 무기로 싸웠고 언제 레벨이 올랐는지로 다시 세어 서버가 알려 준 것과 견준다.

use protocol::focus_band::{BROKEN, NONE};

use super::{Findings, Violation};
use crate::rules::{MAX_LEVEL, Rules, WEAPON_KINDS, ticks};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct State {
    counts: Vec<u8>,
    /// 이번 구간에 싸운 무기들. `protocol::focus_band`에 있는 값이다.
    band: u16,
}

#[derive(Default)]
pub struct Focus {
    state: State,
    /// 이 틱부터 싸운 것을 센다. 구간이 바뀌고 처음 1초는 세지 않는다.
    counted_from: u32,
}

/// 프레임 하나에서 전념을 바꿀 수 있는 일.
#[derive(Debug, Default)]
pub struct Practice {
    /// 싸웠으면 손에 든 무기의 종류. 모르는 무기는 세지 않는다.
    pub fought: Option<u8>,
    /// 이 프레임의 앞과 뒤의 레벨.
    pub levels: (u8, u8),
    /// 함께 전념할 수 있는 무기 종류의 수.
    pub most: u32,
    /// 서버가 알려 준 새 상태.
    pub told: Option<(Vec<u8>, u16)>,
}

impl Focus {
    /// 무기 번호 순서로 쌓인 수.
    pub fn counts(&self) -> &[u8] {
        &self.state.counts
    }

    /// `weapon`으로 싸워도 이번 구간의 전념이 이어지는지. `most`는 함께 전념할 수 있는 종류의 수.
    pub fn keeps(&self, weapon: u8, most: u32) -> bool {
        let mut after = self.state.clone();
        after.fight(weapon, most);
        after.band != BROKEN
    }

    /// 접속하자마자 받은 상태. `most`는 함께 전념할 수 있는 무기 종류의 수.
    pub fn start(
        &mut self,
        (counts, band): (&[u8], u16),
        level: u8,
        most: u32,
        rules: &Rules,
        out: &mut Findings,
    ) {
        self.state = State {
            counts: counts.to_vec(),
            band,
        };
        self.counted_from = 0;
        let known = band < BROKEN && band.count_ones() <= most || band == BROKEN;
        let ok = counts.len() == usize::from(WEAPON_KINDS)
            && counts.iter().all(|&count| count <= rules.weapons.focus.max)
            && known
            && (band == NONE || in_band(rules, level));
        out.check(ok, Violation::BadFocus, || {
            format!("레벨 {level}, {counts:?}, 이번 구간 {band}, 함께 {most}종류")
        });
    }

    /// 환생하면 쌓인 것은 남고 이번 구간만 비워진다.
    pub fn reborn(&mut self) {
        self.state.band = NONE;
    }

    pub fn follow(&mut self, tick: u32, practice: Practice, rules: &Rules, out: &mut Findings) {
        let (from, to) = practice.levels;
        // 같은 틱에 남이 몬스터를 잡아 레벨이 먼저 올랐을 수도 있다.
        let fight_first = self.after(tick, true, &practice, rules);
        let level_first = self.after(tick, false, &practice, rules);
        if (from + 1..=to).any(|level| is_border(rules, level)) {
            self.counted_from = tick + ticks(rules.weapons.focus.grace_ms);
        }
        let now = match &practice.told {
            Some((counts, band)) => State {
                counts: counts.clone(),
                band: *band,
            },
            None => self.state.clone(),
        };
        out.check(
            now == fight_first || now == level_first,
            Violation::BadFocus,
            || {
                format!(
                    "tick {tick}, {:?} 다음에 {practice:?}, 있어야 할 것 {fight_first:?}",
                    self.state
                )
            },
        );
        self.state = now;
    }

    /// 싸우고 레벨이 오른 뒤의 상태. `fight_first`가 아니면 레벨이 먼저 오른 것이다.
    fn after(&self, tick: u32, fight_first: bool, practice: &Practice, rules: &Rules) -> State {
        let (from, to) = practice.levels;
        let mut state = self.state.clone();
        let counted = tick >= self.counted_from;
        if let Some(weapon) = practice.fought
            && fight_first
            && counted
            && in_band(rules, from)
        {
            state.fight(weapon, practice.most);
        }
        let borders = (from + 1..=to).filter(|&level| is_border(rules, level));
        let mut crossed = false;
        for _ in borders {
            crossed = true;
            state.finish(rules.weapons.focus.max);
        }
        if let Some(weapon) = practice.fought
            && !fight_first
            && counted
            && !crossed
            && in_band(rules, to)
        {
            state.fight(weapon, practice.most);
        }
        state
    }
}

impl State {
    /// 이번 구간에 `weapon`으로 싸웠다. 많아야 `most`종류까지 함께 전념한다.
    fn fight(&mut self, weapon: u8, most: u32) {
        // 깨졌으면 모든 무기의 자리가 켜져 있다.
        if self.band & bit(weapon) != 0 {
            return;
        }
        match self.band.count_ones() < most {
            true => self.band |= bit(weapon),
            false => self.band = BROKEN,
        }
    }

    /// 구간이 끝났다. 깨지지 않았으면 싸운 무기마다 하나씩, `max`까지 쌓인다.
    fn finish(&mut self, max: u8) {
        let band = std::mem::take(&mut self.band);
        if band == BROKEN {
            return;
        }
        for (weapon, count) in (1..=WEAPON_KINDS).zip(&mut self.counts) {
            if band & bit(weapon) != 0 {
                *count = (*count + 1).min(max);
            }
        }
    }
}

/// `Focus`의 `band`에서 `weapon`의 자리.
fn bit(weapon: u8) -> u16 {
    1 << (weapon - 1)
}

/// `level`이 전념을 세는 구간 안에 있는지.
fn in_band(rules: &Rules, level: u8) -> bool {
    (rules.weapons.focus.first_level..MAX_LEVEL).contains(&level)
}

/// 구간이 끝나고 시작되는 레벨인지.
fn is_border(rules: &Rules, level: u8) -> bool {
    let bands = &rules.weapons.focus;
    level == bands.first_level || level.is_multiple_of(bands.levels_per_band)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::tests::RULES;

    const GLAIVE: u8 = 1;
    const KATANA: u8 = 2;
    const BOW: u8 = 7;
    const ORB: u8 = 8;

    struct Track {
        focus: Focus,
        tick: u32,
        most: u32,
        out: Findings,
    }

    impl Track {
        fn at(level: u8, band: u16) -> Self {
            Self::with(level, band, 1, [0; 9])
        }

        /// 한 번에 `most`종류까지 전념하는, `counts`를 쌓아 둔 사람.
        fn with(level: u8, band: u16, most: u32, counts: [u8; 9]) -> Self {
            let mut track = Self {
                focus: Focus::default(),
                tick: 100,
                most,
                out: Findings::default(),
            };
            track
                .focus
                .start((&counts, band), level, most, &RULES, &mut track.out);
            track
        }

        /// 언월도의 전념과 이번 구간만 듣는다. 지금까지 나온 위반의 수를 돌려준다.
        fn next(&mut self, fought: Option<u8>, levels: (u8, u8), told: Option<(u8, u16)>) -> usize {
            let told = told.map(|(glaives, band)| {
                let mut counts = [0; 9];
                counts[0] = glaives;
                (counts, band)
            });
            self.told(fought, levels, told)
        }

        fn told(
            &mut self,
            fought: Option<u8>,
            levels: (u8, u8),
            told: Option<([u8; 9], u16)>,
        ) -> usize {
            self.tick += 1;
            let practice = Practice {
                fought,
                levels,
                most: self.most,
                told: told.map(|(counts, band)| (counts.to_vec(), band)),
            };
            self.focus
                .follow(self.tick, practice, &RULES, &mut self.out);
            self.out.kinds().len()
        }
    }

    #[test]
    fn the_first_weapon_sets_the_band_and_a_second_breaks_it() {
        let mut track = Track::at(6, 0);
        assert_eq!(track.next(Some(GLAIVE), (6, 6), Some((0, bit(GLAIVE)))), 0);
        assert_eq!(track.next(Some(GLAIVE), (6, 6), None), 0);
        assert_eq!(track.next(Some(ORB), (6, 6), Some((0, BROKEN))), 0);
        assert_eq!(track.next(Some(GLAIVE), (6, 6), None), 0);
        assert_eq!(track.next(Some(GLAIVE), (6, 6), Some((0, bit(GLAIVE)))), 1);
    }

    #[test]
    fn a_fight_that_changes_nothing_or_goes_untold_is_found() {
        assert_eq!(Track::at(6, 0).next(Some(GLAIVE), (6, 6), None), 1);
        assert_eq!(
            Track::at(6, 0).next(None, (6, 6), Some((0, bit(GLAIVE)))),
            1
        );
        assert_eq!(Track::at(4, 0).next(Some(GLAIVE), (4, 4), None), 0);
        assert_eq!(Track::at(30, 0).next(Some(GLAIVE), (30, 30), None), 0);
    }

    #[test]
    fn a_whole_band_earns_one_focus_and_the_next_second_is_not_counted() {
        let mut track = Track::at(9, bit(GLAIVE));
        assert_eq!(track.next(Some(GLAIVE), (9, 10), Some((1, 0))), 0);
        for _ in 0..9 {
            assert_eq!(track.next(Some(ORB), (10, 10), None), 0);
        }
        assert_eq!(track.next(Some(ORB), (10, 10), Some((1, 128))), 0);
        assert_eq!(
            Track::at(9, bit(GLAIVE)).next(None, (9, 10), Some((2, 0))),
            1
        );
        assert_eq!(Track::at(9, BROKEN).next(None, (9, 10), Some((1, 0))), 1);
        assert_eq!(Track::at(9, BROKEN).next(None, (9, 10), Some((0, 0))), 0);
    }

    #[test]
    fn levelling_up_and_fighting_in_one_tick_may_come_in_either_order() {
        for told in [Some((0, 0)), Some((1, 0))] {
            let mut track = Track::at(9, bit(GLAIVE));
            let broken = told == Some((0, 0));
            let weapon = if broken { ORB } else { GLAIVE };
            assert_eq!(track.next(Some(weapon), (9, 10), told), 0);
        }
    }

    #[test]
    fn impossible_states_are_found_on_joining() {
        let wrong = [Violation::BadFocus];
        for band in [bit(GLAIVE) | bit(ORB), BROKEN + 1] {
            assert_eq!(Track::at(6, band).out.kinds(), wrong);
        }
        let two = bit(KATANA) | bit(ORB);
        assert_eq!(Track::with(6, two, 2, [6; 9]).out.kinds(), []);
        assert_eq!(Track::with(6, BROKEN, 8, [0; 9]).out.kinds(), []);
        assert_eq!(Track::with(6, two, 2, [7; 9]).out.kinds(), wrong);
        assert_eq!(Track::with(6, two | 1, 2, [0; 9]).out.kinds(), wrong);
        assert_eq!(Track::at(3, bit(GLAIVE)).out.kinds(), [Violation::BadFocus]);
        assert_eq!(Track::at(3, 0).out.kinds(), []);
    }
    #[test]
    fn as_many_kinds_as_the_boons_allow_are_practiced_together() {
        let (katana, orb) = (bit(KATANA), bit(ORB));
        let mut track = Track::with(6, 0, 2, [0; 9]);
        assert_eq!(track.next(Some(KATANA), (6, 6), Some((0, 2))), 0);
        assert_eq!(track.next(Some(ORB), (6, 6), Some((0, 130))), 0);
        assert_eq!(track.next(Some(KATANA), (6, 6), None), 0);
        assert_eq!(track.next(Some(BOW), (6, 6), Some((0, 511))), 0);
        // 두 종류까지인데 둘째에서 깨졌거나, 셋째에도 깨지지 않았다.
        let wrong = |band, fought, told| {
            let mut track = Track::with(6, band, 2, [0; 9]);
            track.next(Some(fought), (6, 6), Some((0, told)))
        };
        assert_eq!(wrong(katana, ORB, BROKEN), 1);
        assert_eq!(wrong(katana | orb, BOW, katana | orb | bit(BOW)), 1);
        // 여덟 종류까지 함께 쌓이고 아홉째에 깨진다.
        let mut track = Track::with(6, 0, 8, [0; 9]);
        for weapon in 1..=8 {
            let band = (1 << weapon) - 1;
            assert_eq!(track.next(Some(weapon), (6, 6), Some((0, band))), 0);
        }
        assert_eq!(track.next(Some(9), (6, 6), Some((0, BROKEN))), 0);
    }

    #[test]
    fn every_kind_in_the_band_earns_one_up_to_six() {
        let mut before = [0; 9];
        (before[1], before[7]) = (6, 3);
        let end = |katana, orb| {
            let mut counts = before;
            (counts[1], counts[7]) = (katana, orb);
            let mut track = Track::with(9, bit(KATANA) | bit(ORB), 2, before);
            track.told(None, (9, 10), Some((counts, 0)))
        };
        assert_eq!(end(6, 4), 0);
        assert_eq!(end(7, 4), 1, "여섯까지");
        assert_eq!(end(6, 3), 1, "싸운 종류마다");
    }

    #[test]
    fn a_rebirth_keeps_the_counts_and_clears_only_the_band() {
        let after = |counts: [u8; 9], band| {
            let mut track = Track::with(29, bit(KATANA), 1, [2; 9]);
            track.focus.reborn();
            track.told(None, (1, 1), Some((counts, band)))
        };
        assert_eq!(after([2; 9], 0), 0);
        assert_eq!(after([0; 9], 0), 1);
        assert_eq!(after([2; 9], bit(KATANA)), 1);
    }
}
