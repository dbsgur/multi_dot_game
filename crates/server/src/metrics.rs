use std::fmt::Write;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// 최근 1분.
const WINDOW: usize = 600;
/// 히스토그램 칸의 위쪽 경계(ms). 30과 100은 성능 목표를 확인하는 데 쓴다.
const BUCKETS_MS: [u64; 10] = [1, 2, 5, 10, 20, 30, 50, 100, 200, 500];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    WebSocket,
    WebTransport,
}

#[derive(Default)]
pub struct Metrics {
    pub online: AtomicU64,
    /// 한 틱이 100ms를 넘긴 횟수.
    pub tick_overruns: AtomicU64,
    /// 너무 밀려서 돌리지 않고 버린 틱 수.
    pub ticks_dropped: AtomicU64,
    pub reliable_bytes: AtomicU64,
    pub datagram_bytes: AtomicU64,
    pub slow_kicks: AtomicU64,
    websocket: AtomicU64,
    webtransport: AtomicU64,
    ticks: Mutex<Ticks>,
}

#[derive(Default)]
struct Ticks {
    /// 최근 틱의 처리 시간(µs). 다 차면 오래된 것부터 덮어쓴다.
    recent: Vec<u32>,
    next: usize,
    buckets: [u64; BUCKETS_MS.len()],
    count: u64,
    total: Duration,
}

/// 들고 있는 동안 열린 접속으로 센다.
pub struct ConnectionGauge {
    metrics: Arc<Metrics>,
    transport: Transport,
}

impl Metrics {
    pub fn count_connection(self: &Arc<Self>, transport: Transport) -> ConnectionGauge {
        self.connections(transport).fetch_add(1, Relaxed);
        ConnectionGauge {
            metrics: Arc::clone(self),
            transport,
        }
    }

    fn connections(&self, transport: Transport) -> &AtomicU64 {
        match transport {
            Transport::WebSocket => &self.websocket,
            Transport::WebTransport => &self.webtransport,
        }
    }

    pub fn record_tick(&self, took: Duration) {
        let micros = u32::try_from(took.as_micros()).unwrap_or(u32::MAX);
        let mut ticks = self.ticks.lock().unwrap_or_else(PoisonError::into_inner);
        if ticks.recent.len() < WINDOW {
            ticks.recent.push(micros);
        } else {
            let next = ticks.next;
            ticks.recent[next] = micros;
            ticks.next = (next + 1) % WINDOW;
        }
        if let Some(i) = BUCKETS_MS
            .iter()
            .position(|&ms| took <= Duration::from_millis(ms))
        {
            ticks.buckets[i] += 1;
        }
        ticks.count += 1;
        ticks.total += took;
    }

    /// Prometheus 텍스트 형식.
    pub fn render(&self) -> String {
        let mut out = String::with_capacity(2048);
        let mut single = |kind: &str, name: &str, help: &str, value: &AtomicU64| {
            header(&mut out, kind, name, help);
            _ = writeln!(out, "{name} {}", value.load(Relaxed));
        };
        single(
            "gauge",
            "game_online_players",
            "Players in the world.",
            &self.online,
        );
        single(
            "counter",
            "game_tick_overruns_total",
            "Ticks that took longer than the tick interval.",
            &self.tick_overruns,
        );
        single(
            "counter",
            "game_ticks_dropped_total",
            "Ticks skipped because the loop fell too far behind.",
            &self.ticks_dropped,
        );
        single(
            "counter",
            "game_slow_kicks_total",
            "Clients dropped because their send queue was full.",
            &self.slow_kicks,
        );

        let name = "game_connections";
        header(&mut out, "gauge", name, "Open connections by transport.");
        for (label, value) in [
            ("websocket", &self.websocket),
            ("webtransport", &self.webtransport),
        ] {
            _ = writeln!(
                out,
                "{name}{{transport=\"{label}\"}} {}",
                value.load(Relaxed)
            );
        }

        let name = "game_sent_bytes_total";
        header(&mut out, "counter", name, "Bytes sent by delivery kind.");
        for (label, value) in [
            ("reliable", &self.reliable_bytes),
            ("datagram", &self.datagram_bytes),
        ] {
            _ = writeln!(
                out,
                "{name}{{delivery=\"{label}\"}} {}",
                value.load(Relaxed)
            );
        }

        self.render_ticks(&mut out);
        out
    }

    fn render_ticks(&self, out: &mut String) {
        let (mut recent, buckets, count, total) = {
            let ticks = self.ticks.lock().unwrap_or_else(PoisonError::into_inner);
            (
                ticks.recent.clone(),
                ticks.buckets,
                ticks.count,
                ticks.total,
            )
        };

        recent.sort_unstable();
        let name = "game_tick_recent_seconds";
        header(out, "gauge", name, "Tick duration over the last minute.");
        for (label, q) in [("0.5", 0.5), ("0.95", 0.95), ("0.99", 0.99), ("1", 1.0)] {
            let seconds = f64::from(quantile(&recent, q)) / 1e6;
            _ = writeln!(out, "{name}{{quantile=\"{label}\"}} {seconds}");
        }

        let name = "game_tick_seconds";
        header(out, "histogram", name, "Tick duration since start.");
        let mut below = 0;
        for (ms, in_bucket) in BUCKETS_MS.iter().zip(buckets) {
            below += in_bucket;
            let le = *ms as f64 / 1000.0;
            _ = writeln!(out, "{name}_bucket{{le=\"{le}\"}} {below}");
        }
        _ = writeln!(out, "{name}_bucket{{le=\"+Inf\"}} {count}");
        _ = writeln!(out, "{name}_sum {}", total.as_secs_f64());
        _ = writeln!(out, "{name}_count {count}");
    }
}

impl Drop for ConnectionGauge {
    fn drop(&mut self) {
        self.metrics
            .connections(self.transport)
            .fetch_sub(1, Relaxed);
    }
}

fn header(out: &mut String, kind: &str, name: &str, help: &str) {
    _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} {kind}");
}

/// `sorted`에서 비율 `q`가 이 값 이하인 가장 작은 값. 비어 있으면 0.
fn quantile(sorted: &[u32], q: f64) -> u32 {
    let rank = (sorted.len() as f64 * q).ceil() as usize;
    sorted.get(rank.saturating_sub(1)).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantiles_use_the_nearest_rank() {
        let values: Vec<u32> = (1..=100).collect();
        assert_eq!(quantile(&values, 0.5), 50);
        assert_eq!(quantile(&values, 0.99), 99);
        assert_eq!(quantile(&values, 1.0), 100);
        assert_eq!(quantile(&[7], 0.5), 7);
        assert_eq!(quantile(&[], 0.5), 0);
    }

    #[test]
    fn histogram_is_cumulative_and_the_window_forgets() {
        let metrics = Metrics::default();
        metrics.record_tick(Duration::from_millis(700));
        for _ in 0..WINDOW {
            metrics.record_tick(Duration::from_millis(30));
        }
        metrics.record_tick(Duration::from_micros(30_001));
        let text = metrics.render();
        for line in [
            "game_tick_seconds_bucket{le=\"0.02\"} 0",
            "game_tick_seconds_bucket{le=\"0.03\"} 600",
            "game_tick_seconds_bucket{le=\"0.05\"} 601",
            "game_tick_seconds_bucket{le=\"0.1\"} 601",
            "game_tick_seconds_bucket{le=\"+Inf\"} 602",
            "game_tick_seconds_count 602",
            "game_tick_recent_seconds{quantile=\"0.5\"} 0.03",
            "game_tick_recent_seconds{quantile=\"1\"} 0.030001",
        ] {
            assert!(text.lines().any(|l| l == line), "{line}\n{text}");
        }
    }

    #[test]
    fn connections_are_counted_while_held() {
        let metrics = Arc::new(Metrics::default());
        let gauge = metrics.count_connection(Transport::WebTransport);
        let line = "game_connections{transport=\"webtransport\"} ";
        assert!(metrics.render().contains(&format!("{line}1")));
        drop(gauge);
        assert!(metrics.render().contains(&format!("{line}0")));
    }
}
