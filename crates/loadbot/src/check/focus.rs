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
    /// 서버가 알려 준 새 상태.
    pub told: Option<(Vec<u8>, u16)>,
}

impl Focus {
    /// 무기 번호 순서로 쌓인 수.
    pub fn counts(&self) -> &[u8] {
        &self.state.counts
    }

    /// 접속하자마자 받은 상태.
    pub fn start(
        &mut self,
        counts: &[u8],
        band: u16,
        level: u8,
        rules: &Rules,
        out: &mut Findings,
    ) {
        self.state = State {
            counts: counts.to_vec(),
            band,
        };
        self.counted_from = 0;
        let bands = &rules.weapons.focus;
        // 한 번에 한 종류로만 전념한다.
        let known = band <= BROKEN && (band.count_ones() <= 1 || band == BROKEN);
        let ok = counts.len() == usize::from(WEAPON_KINDS)
            && counts.iter().all(|&count| count <= bands.bands)
            && known
            && (band == NONE || in_band(rules, level));
        out.check(ok, Violation::BadFocus, || {
            format!("레벨 {level}, {counts:?}, 이번 구간 {band}")
        });
    }

    pub fn follow(&mut self, tick: u32, practice: Practice, rules: &Rules, out: &mut Findings) {
        let (from, to) = practice.levels;
        // 같은 틱에 남이 몬스터를 잡아 레벨이 먼저 올랐을 수도 있다.
        let fight_first = self.after(tick, practice.fought, from, None, (from, to), rules);
        let level_first = self.after(tick, None, from, practice.fought, (from, to), rules);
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

    /// `before`로 싸우고, 레벨이 오르고, `later`로 싸운 뒤의 상태.
    fn after(
        &self,
        tick: u32,
        before: Option<u8>,
        level: u8,
        later: Option<u8>,
        (from, to): (u8, u8),
        rules: &Rules,
    ) -> State {
        let mut state = self.state.clone();
        if let Some(weapon) = before
            && in_band(rules, level)
            && tick >= self.counted_from
        {
            state.fight(weapon);
        }
        let mut crossed = false;
        for level in from + 1..=to {
            if is_border(rules, level) {
                crossed = true;
                let band = std::mem::take(&mut state.band);
                if band != BROKEN {
                    for (weapon, count) in (1..=WEAPON_KINDS).zip(&mut state.counts) {
                        *count += u8::from(band & bit(weapon) != 0);
                    }
                }
            }
        }
        if let Some(weapon) = later
            && in_band(rules, to)
            && !crossed
            && tick >= self.counted_from
        {
            state.fight(weapon);
        }
        state
    }
}

impl State {
    fn fight(&mut self, weapon: u8) {
        self.band = match self.band {
            NONE => bit(weapon),
            // 깨졌으면 모든 무기의 자리가 켜져 있다.
            band if band & bit(weapon) != 0 => band,
            _ => BROKEN,
        };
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
    const ORB: u8 = 8;

    struct Track {
        focus: Focus,
        tick: u32,
        out: Findings,
    }

    impl Track {
        fn at(level: u8, band: u16) -> Self {
            let mut track = Self {
                focus: Focus::default(),
                tick: 100,
                out: Findings::default(),
            };
            track
                .focus
                .start(&[0; 9], band, level, &RULES, &mut track.out);
            track
        }

        /// 지금까지 나온 위반의 수를 돌려준다.
        fn next(&mut self, fought: Option<u8>, levels: (u8, u8), told: Option<(u8, u16)>) -> usize {
            self.tick += 1;
            let told = told.map(|(glaives, band)| {
                let mut counts = vec![0; 9];
                counts[0] = glaives;
                (counts, band)
            });
            let practice = Practice {
                fought,
                levels,
                told,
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
        for band in [bit(GLAIVE) | bit(ORB), BROKEN + 1] {
            assert_eq!(Track::at(6, band).out.kinds(), [Violation::BadFocus]);
        }
        assert_eq!(Track::at(3, bit(GLAIVE)).out.kinds(), [Violation::BadFocus]);
        assert_eq!(Track::at(3, 0).out.kinds(), []);
    }
}
