use std::fmt::Write;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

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
    pub save_failures: AtomicU64,
    /// 저장소가 값을 받아 주지 않아 저장을 포기한 횟수.
    pub saves_refused: AtomicU64,
    pub unsaved: AtomicU64,
    oldest_unsaved: Mutex<Option<Instant>>,
    save_took: Mutex<Histogram>,
    websocket: AtomicU64,
    webtransport: AtomicU64,
    ticks: Mutex<Ticks>,
}

#[derive(Default)]
struct Ticks {
    /// 최근 틱의 처리 시간(µs). 다 차면 오래된 것부터 덮어쓴다.
    recent: Vec<u32>,
    next: usize,
    took: Histogram,
    /// 예정된 때보다 얼마나 늦게 시작했는지. 스레드가 제때 깨어나지 못하면 틱 하나하나는
    /// 빨라도 플레이어에게는 멈춘 것으로 보인다.
    late: Histogram,
}

#[derive(Clone, Default)]
struct Histogram {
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

    pub fn record_tick(&self, took: Duration, late: Duration) {
        let micros = u32::try_from(took.as_micros()).unwrap_or(u32::MAX);
        let mut ticks = lock(&self.ticks);
        if ticks.recent.len() < WINDOW {
            ticks.recent.push(micros);
        } else {
            let next = ticks.next;
            ticks.recent[next] = micros;
            ticks.next = (next + 1) % WINDOW;
        }
        ticks.took.record(took);
        ticks.late.record(late);
    }

    pub fn record_save(&self, took: Duration) {
        lock(&self.save_took).record(took);
    }

    /// 저장을 기다리는 캐릭터 수와, 그중 가장 오래 기다린 것의 시작.
    pub fn set_unsaved(&self, characters: usize, oldest: Option<Instant>) {
        self.unsaved.store(characters as u64, Relaxed);
        *lock(&self.oldest_unsaved) = oldest;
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
        single(
            "counter",
            "game_save_failures_total",
            "Save statements that failed. Most are retried.",
            &self.save_failures,
        );
        single(
            "counter",
            "game_saves_refused_total",
            "Character saves given up on because the database refused the values.",
            &self.saves_refused,
        );
        single(
            "gauge",
            "game_unsaved_characters",
            "Characters waiting to be saved.",
            &self.unsaved,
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

        let name = "game_oldest_unsaved_seconds";
        let help = "How long the oldest unsaved character has been waiting.";
        header(&mut out, "gauge", name, help);
        let waiting = lock(&self.oldest_unsaved).map_or(Duration::ZERO, |since| since.elapsed());
        _ = writeln!(out, "{name} {}", waiting.as_secs_f64());

        let took = lock(&self.save_took).clone();
        took.render(&mut out, "game_save_seconds", "Duration of saves.");

        self.render_ticks(&mut out);
        out
    }

    fn render_ticks(&self, out: &mut String) {
        let (mut recent, took, late) = {
            let ticks = lock(&self.ticks);
            (ticks.recent.clone(), ticks.took.clone(), ticks.late.clone())
        };

        recent.sort_unstable();
        let name = "game_tick_recent_seconds";
        header(out, "gauge", name, "Tick duration over the last minute.");
        for (label, q) in [("0.5", 0.5), ("0.95", 0.95), ("0.99", 0.99), ("1", 1.0)] {
            let seconds = f64::from(quantile(&recent, q)) / 1e6;
            _ = writeln!(out, "{name}{{quantile=\"{label}\"}} {seconds}");
        }

        took.render(out, "game_tick_seconds", "Tick duration since start.");
        late.render(
            out,
            "game_tick_lateness_seconds",
            "How long after its due time each tick started.",
        );
    }
}

impl Histogram {
    fn record(&mut self, value: Duration) {
        if let Some(i) = BUCKETS_MS
            .iter()
            .position(|&ms| value <= Duration::from_millis(ms))
        {
            self.buckets[i] += 1;
        }
        self.count += 1;
        self.total += value;
    }

    fn render(&self, out: &mut String, name: &str, help: &str) {
        header(out, "histogram", name, help);
        let mut below = 0;
        for (ms, in_bucket) in BUCKETS_MS.iter().zip(self.buckets) {
            below += in_bucket;
            let le = *ms as f64 / 1000.0;
            _ = writeln!(out, "{name}_bucket{{le=\"{le}\"}} {below}");
        }
        _ = writeln!(out, "{name}_bucket{{le=\"+Inf\"}} {}", self.count);
        _ = writeln!(out, "{name}_sum {}", self.total.as_secs_f64());
        _ = writeln!(out, "{name}_count {}", self.count);
    }
}

impl Drop for ConnectionGauge {
    fn drop(&mut self) {
        self.metrics
            .connections(self.transport)
            .fetch_sub(1, Relaxed);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
        let on_time = Duration::ZERO;
        metrics.record_tick(Duration::from_millis(700), on_time);
        for _ in 0..WINDOW {
            metrics.record_tick(Duration::from_millis(30), on_time);
        }
        metrics.record_tick(Duration::from_micros(30_001), Duration::from_millis(400));
        let text = metrics.render();
        for line in [
            "game_tick_seconds_bucket{le=\"0.02\"} 0",
            "game_tick_seconds_bucket{le=\"0.03\"} 600",
            "game_tick_seconds_bucket{le=\"0.05\"} 601",
            "game_tick_seconds_bucket{le=\"0.1\"} 601",
            "game_tick_seconds_bucket{le=\"+Inf\"} 602",
            "game_tick_seconds_count 602",
            "game_tick_lateness_seconds_bucket{le=\"0.2\"} 601",
            "game_tick_lateness_seconds_bucket{le=\"0.5\"} 602",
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
