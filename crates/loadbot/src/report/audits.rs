//! 봇끼리 화면을 얼마나 견주었는지. 서로 만나지 않으면 위반이 없어도 확인한 것이 아니다.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use serde::Serialize;

use super::Criterion;
use crate::map::Place;
use crate::stats::Stats;

/// 화면을 한 번 견줄 때 상대가 평균 이만큼은 있어야 한다. 봇 300개로 걷기, 사냥, 보스, 마을을
/// 45초씩 재면 사람과 자리는 16명, 몬스터는 3마리가 넘고, 그 10분의 1쯤이다.
const LEAST_PEOPLE: f64 = 1.5;
const LEAST_MONSTERS: f64 = 0.3;

#[derive(Serialize)]
pub struct Audits {
    /// 봇마다 5초에 한 번 견준 것을 더한 수.
    times: u64,
    /// 아래는 그때마다 견준 상대를 더한 것. 보여야 할 사람, 자리를 견준 사람, 보여야 할 몬스터.
    people: u64,
    places: u64,
    monsters: u64,
}

impl Audits {
    pub fn new(stats: &Stats) -> Self {
        let count = |counter: &AtomicU64| counter.load(Relaxed);
        let audits = &stats.audits;
        Self {
            times: count(&audits.times),
            people: count(&audits.people),
            places: count(&audits.places),
            monsters: count(&audits.monsters),
        }
    }

    /// `place`에 몬스터가 없으면 사람만 본다.
    pub fn judge(&self, place: Place) -> Criterion {
        let least = |each: f64| ((self.times as f64 * each).ceil() as u64).max(1);
        let mut counts = vec![
            ("사람", self.people, least(LEAST_PEOPLE)),
            ("자리", self.places, least(LEAST_PEOPLE)),
        ];
        if place.is_wild() {
            counts.push(("몬스터", self.monsters, least(LEAST_MONSTERS)));
        }
        let detail = counts
            .iter()
            .map(|(what, count, least)| format!("{what} {count}번 (기준 {least}번)"));
        let mut detail = detail.collect::<Vec<_>>().join(", ");
        let pass = counts.iter().all(|(_, count, least)| count >= least);
        if !pass {
            detail += ". 봇을 늘리거나, --zone으로 모으거나, 5초보다 길게 잰다";
        }
        Criterion {
            name: "봇끼리 충분히 만나 견줌",
            pass,
            detail,
        }
    }

    pub fn print(&self) {
        let each = |count: u64| count as f64 / self.times.max(1) as f64;
        println!(
            "  화면 견주기    {}번, 한 번에 평균 사람 {:.1}명, 자리 {:.1}명, 몬스터 {:.1}마리",
            self.times,
            each(self.people),
            each(self.places),
            each(self.monsters)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bots_that_hardly_meet_prove_nothing() {
        let passes = |place: Place, times, [people, places, monsters]: [u64; 3]| {
            let audits = Audits {
                times,
                people,
                places,
                monsters,
            };
            audits.judge(place).pass
        };
        let wild = |counts| passes(Place::Anywhere, 1_000, counts);
        assert!(wild([1_500, 1_500, 300]));
        assert!(!wild([1_499, 9_999, 9_999]));
        assert!(!wild([9_999, 1_499, 9_999]));
        assert!(!wild([9_999, 9_999, 299]));
        assert!(!passes(Place::Anywhere, 0, [0; 3]), "한 번도 견주지 않음");
        // 마을에는 몬스터가 없다.
        assert!(passes(Place::Town, 1_000, [1_500, 1_500, 0]));
        assert!(!passes(Place::Town, 1_000, [0; 3]));
    }

    #[test]
    fn comparisons_are_reported_as_they_were_counted() {
        let stats = Stats::new(1);
        for (counter, count) in [
            (&stats.audits.times, 4),
            (&stats.audits.people, 3),
            (&stats.audits.places, 2),
            (&stats.audits.monsters, 1),
        ] {
            counter.store(count, Relaxed);
        }
        let json = serde_json::to_value(Audits::new(&stats)).unwrap();
        let expected = serde_json::json!({"times": 4, "people": 3, "places": 2, "monsters": 1});
        assert_eq!(json, expected);
    }
}
