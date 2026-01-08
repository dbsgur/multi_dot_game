//! 서버 `/metrics`의 틱 처리 시간 히스토그램.
//!
//! 서버가 주는 누적값 두 개의 차이로 계산하므로, 한 시간을 재면 한 시간 전체의 분포가 된다.

use anyhow::{Context, Result, ensure};
use serde::Serialize;

const TICK_METRIC: &str = "game_tick_seconds";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bucket {
    /// 초. 마지막 칸은 무한대라 JSON에는 null로 적힌다.
    pub le: f64,
    pub count: u64,
}

/// `le` 이하인 틱의 누적 개수. 작은 `le`부터 있고 마지막은 전체 개수다.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TickHistogram {
    pub buckets: Vec<Bucket>,
}

impl TickHistogram {
    pub fn parse(text: &str) -> Result<Self> {
        let mut buckets = Vec::new();
        for line in text.lines() {
            let Some((le, count)) = line
                .strip_prefix(TICK_METRIC)
                .and_then(|rest| rest.strip_prefix("_bucket{"))
                .and_then(|rest| rest.split_once('}'))
                .and_then(|(labels, count)| {
                    let le = labels
                        .split(',')
                        .find_map(|l| l.trim().strip_prefix("le=\""))?;
                    Some((le.trim_end_matches('"'), count.trim()))
                })
            else {
                continue;
            };
            buckets.push(Bucket {
                le: le.parse().with_context(|| format!("le 값 {le}"))?,
                count: count.parse().with_context(|| format!("개수 {count}"))?,
            });
        }
        buckets.sort_by(|a, b| a.le.total_cmp(&b.le));
        ensure!(
            buckets.last().is_some_and(|b| b.le == f64::INFINITY),
            "/metrics에 {TICK_METRIC} 히스토그램이 없다"
        );
        Ok(Self { buckets })
    }

    /// `earlier` 이후에 돈 틱만 남긴다. 값이 줄었으면 서버가 재시작한 것이다.
    pub fn since(&self, earlier: &Self) -> Result<Self> {
        ensure!(
            self.buckets.len() == earlier.buckets.len()
                && self
                    .buckets
                    .iter()
                    .zip(&earlier.buckets)
                    .all(|(now, then)| now.le == then.le && now.count >= then.count),
            "틱 누적값이 줄었다(측정 중 서버 재시작)"
        );
        let buckets = self
            .buckets
            .iter()
            .zip(&earlier.buckets)
            .map(|(now, then)| Bucket {
                le: now.le,
                count: now.count - then.count,
            })
            .collect();
        Ok(Self { buckets })
    }

    pub fn total(&self) -> u64 {
        self.buckets.last().map_or(0, |b| b.count)
    }

    /// `limit`초 안에 끝난 틱의 비율. 경계가 `limit`과 맞지 않으면 더 엄격한 쪽 칸을 쓴다.
    pub fn share_within(&self, limit: f64) -> f64 {
        let within = self
            .buckets
            .iter()
            .rev()
            // 0.03 같은 값이 밀리초에서 바뀌며 생기는 오차는 같은 값으로 본다.
            .find(|b| b.le <= limit * (1.0 + 1e-9))
            .map_or(0, |b| b.count);
        within as f64 / self.total().max(1) as f64
    }

    /// 칸 안에서는 고르게 퍼져 있다고 보고 추정한 값(초). 마지막 칸이면 그 아래 경계.
    pub fn quantile(&self, q: f64) -> f64 {
        let rank = q * self.total() as f64;
        let mut below = (0.0, 0);
        for bucket in &self.buckets {
            if bucket.count as f64 >= rank && bucket.count > below.1 {
                if bucket.le == f64::INFINITY {
                    return below.0;
                }
                let inside = (rank - below.1 as f64) / (bucket.count - below.1) as f64;
                return below.0 + (bucket.le - below.0) * inside;
            }
            if bucket.le.is_finite() {
                below = (bucket.le, bucket.count);
            }
        }
        below.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn histogram(counts: [u64; 4]) -> TickHistogram {
        let buckets = [0.01, 0.03, 0.05, f64::INFINITY]
            .into_iter()
            .zip(counts)
            .map(|(le, count)| Bucket { le, count })
            .collect();
        TickHistogram { buckets }
    }

    #[test]
    fn parses_only_the_tick_histogram() {
        let text = "\
# TYPE game_tick_seconds histogram
game_tick_seconds_bucket{le=\"0.01\"} 5
game_tick_seconds_bucket{le=\"0.03\"} 7
game_tick_seconds_bucket{le=\"0.05\"} 7
game_tick_seconds_bucket{le=\"+Inf\"} 9
game_tick_seconds_sum 0.4
game_tick_seconds_count 9
other_bucket{le=\"0.01\"} 100
";
        assert_eq!(TickHistogram::parse(text).unwrap(), histogram([5, 7, 7, 9]));
        assert!(TickHistogram::parse("up 1\n").is_err());
    }

    #[test]
    fn difference_ignores_ticks_before_the_measurement() {
        // 측정 전의 느린 틱 50개는 결과에 섞이지 않는다.
        let before = histogram([100, 100, 100, 150]);
        let after = histogram([1_090, 1_099, 1_100, 1_150]);
        let window = after.since(&before).unwrap();
        assert_eq!(window, histogram([990, 999, 1_000, 1_000]));
        assert_eq!(window.total(), 1_000);
        assert_eq!(window.share_within(0.03), 0.999);
    }

    #[test]
    fn a_restarted_server_is_detected() {
        let before = histogram([10, 10, 10, 10]);
        assert!(histogram([5, 5, 5, 5]).since(&before).is_err());
    }

    #[test]
    fn a_limit_between_bounds_uses_the_stricter_bucket() {
        let h = histogram([90, 95, 100, 100]);
        assert_eq!(h.share_within(0.04), 0.95);
        assert_eq!(h.share_within(30.0 / 1000.0), 0.95);
        assert_eq!(h.share_within(0.005), 0.0);
    }

    #[test]
    fn quantile_interpolates_inside_a_bucket() {
        let h = histogram([0, 100, 100, 100]);
        assert!((h.quantile(0.5) - 0.02).abs() < 1e-12);
        assert!((h.quantile(1.0) - 0.03).abs() < 1e-12);
        assert_eq!(histogram([0, 0, 0, 10]).quantile(0.99), 0.05);
    }
}
