//! 기준을 넘었는지.

use super::{Connections, Criterion, STALL, Ticks, ViolationCount};
use crate::stats::Percentiles;

/// 전체 틱 중 이만큼이 기준 시간 안에 끝나야 한다.
const REQUIRED_SHARE: f64 = 0.99;

pub(super) fn connections(count: u64, c: &Connections) -> Criterion {
    let lost: u64 = c.disconnects.values().sum();
    Criterion {
        name: "모든 봇 접속 유지",
        pass: c.joined == count && c.connected_at_end == count && lost == 0,
        detail: format!(
            "{count}개 중 {}개 접속, 끊김 {lost}번, 끝날 때 {}개",
            c.joined, c.connected_at_end
        ),
    }
}

pub(super) fn ticks(ticks: &Result<Ticks, String>, limit_ms: f64) -> Criterion {
    let (pass, detail) = match ticks {
        Ok(t) => {
            let detail = format!(
                "{}틱 중 {:.3}%가 {limit_ms}ms 이내, p99 {:.2}ms, 빠진 틱 {}개",
                t.histograms.took.total(),
                t.share_within_limit * 100.0,
                t.p99_ms,
                t.missing
            );
            (t.share_within_limit >= REQUIRED_SHARE, detail)
        }
        Err(reason) => (false, reason.clone()),
    };
    Criterion {
        name: "틱 99%가 기준 시간 이내",
        pass,
        detail,
    }
}

/// 처리 시간만 보면, 스레드가 제때 깨어나지 못해 몇 틱씩 멈췄다 몰아 도는 서버도 멀쩡해 보인다.
pub(super) fn lateness(ticks: &Result<Ticks, String>, limit_ms: f64) -> Criterion {
    let (pass, detail) = match ticks {
        Ok(t) => {
            let detail = format!(
                "{:.3}%가 {limit_ms}ms 이내, p99 {:.2}ms, {STALL}초 넘게 멈춤 {}번",
                t.late_share_within_limit * 100.0,
                t.late_p99_ms,
                t.stalls
            );
            (
                t.late_share_within_limit >= REQUIRED_SHARE && t.stalls == 0,
                detail,
            )
        }
        Err(reason) => (false, reason.clone()),
    };
    Criterion {
        name: "틱 99%가 제때 시작",
        pass,
        detail,
    }
}

/// 봇은 서버와 같은 맵에서 갈 수 있는 칸으로만 정해진 빠르기로 걸으므로 거절될 이유가 없다.
pub(super) fn steps(steps: u64, rejected: u64) -> Criterion {
    Criterion {
        name: "이동이 모두 받아들여짐",
        pass: steps > 0 && rejected == 0,
        detail: format!("{steps}번 중 {rejected}번 거절"),
    }
}

pub(super) fn step_ack(latency: &Option<Percentiles>, limit_ms: f64) -> Criterion {
    let (pass, detail) = match latency {
        Some(p) => (
            p.p99_ms <= limit_ms,
            format!("p99 {:.1}ms, 기준 {limit_ms}ms", p.p99_ms),
        ),
        None => (false, "응답이 하나도 없음".into()),
    };
    Criterion {
        name: "이동 응답 99%가 기준 시간 이내",
        pass,
        detail,
    }
}

pub(super) fn violations(violations: &[ViolationCount]) -> Criterion {
    let total: u64 = violations.iter().map(|v| v.count).sum();
    Criterion {
        name: "프로토콜 위반 없음",
        pass: total == 0,
        detail: format!("{total}번"),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use clap::Parser;

    use super::*;
    use crate::Args;
    use crate::metrics::{Bucket, Histogram, TickMetrics};

    /// 10초 동안의 틱. 각각 (경계, 그 이하인 개수)이고 마지막은 전체 개수다.
    fn ticks(took: &[(f64, u64)], late: &[(f64, u64)]) -> Result<Ticks, String> {
        let histogram = |counts: &[(f64, u64)]| Histogram {
            buckets: counts
                .iter()
                .map(|&(le, count)| Bucket { le, count })
                .collect(),
        };
        let metrics = TickMetrics {
            took: histogram(took),
            late: histogram(late),
        };
        Ok(Ticks::new(metrics, 10.0, &Args::parse_from(["loadbot"])))
    }

    /// `total`번 돌았고 그중 `within`번이 30ms 안에 끝났다.
    fn passes(within: u64, total: u64) -> bool {
        let took = [(0.03, within), (f64::INFINITY, total)];
        super::ticks(&ticks(&took, &took), 30.0).pass
    }

    #[test]
    fn a_loop_that_freezes_between_quick_ticks_fails() {
        let took = [(0.03, 100), (f64::INFINITY, 100)];
        let passes = |within_50ms, within_500ms| {
            let late = [
                (0.05, within_50ms),
                (0.5, within_500ms),
                (f64::INFINITY, 100),
            ];
            super::lateness(&ticks(&took, &late), 50.0).pass
        };
        assert!(passes(99, 100));
        assert!(!passes(60, 100), "0.4초씩 자주 멈춤");
        assert!(!passes(99, 99), "한 번 오래 멈춤");
    }

    #[test]
    fn a_server_nobody_can_walk_on_fails() {
        assert!(super::steps(100, 0).pass);
        assert!(!super::steps(100, 1).pass);
        assert!(!super::steps(0, 0).pass);
    }

    #[test]
    fn slow_answers_fail_even_if_ticks_are_quick() {
        let latency = |p99_ms| {
            Some(Percentiles {
                count: 1,
                p50_ms: 1.0,
                p95_ms: 1.0,
                p99_ms,
                max_ms: p99_ms,
            })
        };
        assert!(super::step_ack(&latency(300.0), 300.0).pass);
        assert!(!super::step_ack(&latency(1_600.0), 300.0).pass);
        assert!(!super::step_ack(&None, 300.0).pass);
    }

    #[test]
    fn exactly_ninety_nine_percent_passes() {
        assert!(passes(99, 100));
        assert!(!passes(98, 100));
    }

    #[test]
    fn ticks_that_never_ran_count_as_late() {
        assert!(passes(99, 99));
        assert!(!passes(90, 90));
        assert!(!passes(0, 0));
    }

    #[test]
    fn missing_tick_data_fails() {
        assert!(!super::ticks(&Err("읽지 못함".into()), 30.0).pass);
    }

    #[test]
    fn one_lost_bot_fails() {
        let connections = |joined, at_end, lost: &[(&str, u64)]| Connections {
            joined,
            join_failures: BTreeMap::new(),
            connected_at_end: at_end,
            disconnects: lost.iter().map(|&(r, n)| (r.to_owned(), n)).collect(),
        };
        assert!(super::connections(10, &connections(10, 10, &[])).pass);
        assert!(!super::connections(10, &connections(10, 9, &[("Kick 9", 1)])).pass);
        assert!(!super::connections(10, &connections(9, 9, &[])).pass);
    }
}
