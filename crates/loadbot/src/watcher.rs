//! 주기적으로 서버 지표와 봇 집계를 모으고 진행 상황을 출력한다.

use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::time::{Instant, interval_at, sleep_until};

use crate::api::describe;
use crate::bot::Shared;
use crate::metrics::TickMetrics;
use crate::report::{Sample, Window, bytes};
use crate::stats::Bytes;

pub const SAMPLE_EVERY: Duration = Duration::from_secs(5);
const SAMPLES_PER_LINE: u32 = 2;

pub struct Watcher<'a> {
    shared: &'a Shared,
    /// 지금 단계(접속 또는 측정)를 시작한 때.
    started: Instant,
    sampled_at: Instant,
    ticks: Option<TickMetrics>,
    received: Bytes,
    timeline: Vec<Sample>,
    samples: u32,
}

impl<'a> Watcher<'a> {
    pub fn new(shared: &'a Shared) -> Self {
        let now = Instant::now();
        Self {
            shared,
            started: now,
            sampled_at: now,
            ticks: None,
            received: Bytes::default(),
            timeline: Vec::new(),
            samples: 0,
        }
    }

    pub async fn measure(&mut self, duration: Duration) -> Result<Window> {
        let stats = &self.shared.stats;
        let baseline = self
            .shared
            .api
            .ticks()
            .await
            .context("/metrics를 읽을 수 없다")?;
        let traffic_before = self.traffic();
        stats.measuring.store(true, Relaxed);

        self.started = Instant::now();
        self.sampled_at = self.started;
        self.ticks = Some(baseline.clone());
        self.received = sum(&traffic_before);
        self.timeline.clear();
        self.samples = 0;

        let deadline = self.started + duration;
        let mut samples = interval_at(self.started + SAMPLE_EVERY, SAMPLE_EVERY);
        let mut interrupt = std::pin::pin!(tokio::signal::ctrl_c());
        let interrupted = loop {
            tokio::select! {
                // 마지막 기록과 끝나는 때가 겹치면 기록부터 한다.
                biased;
                _ = samples.tick() => self.sample().await,
                () = sleep_until(deadline) => break false,
                _ = &mut interrupt => break true,
            }
        };

        stats.measuring.store(false, Relaxed);
        let seconds = self.started.elapsed().as_secs_f64();
        let connected_at_end = stats.connected.load(Relaxed);
        let traffic = self
            .traffic()
            .iter()
            .zip(&traffic_before)
            .map(|(now, before)| Bytes {
                reliable: now.reliable - before.reliable,
                datagram: now.datagram - before.datagram,
            })
            .collect();
        let ticks = match self.shared.api.ticks().await {
            Ok(last) => last.since(&baseline).map_err(|e| e.to_string()),
            Err(e) => Err(format!(
                "측정이 끝났을 때 /metrics를 읽지 못함: {}",
                describe(&e)
            )),
        };
        Ok(Window {
            seconds,
            connected_at_end,
            traffic,
            ticks,
            timeline: std::mem::take(&mut self.timeline),
            interrupted,
        })
    }

    pub async fn sample(&mut self) {
        let mut tick_p99_ms = None;
        match self.shared.api.ticks().await {
            Ok(now) => {
                tick_p99_ms = self
                    .ticks
                    .as_ref()
                    .and_then(|before| now.since(before).ok())
                    .filter(|ticks| ticks.took.total() > 0)
                    .map(|ticks| ticks.took.quantile(0.99) * 1000.0);
                self.ticks = Some(now);
            }
            Err(e) => eprintln!("/metrics를 읽지 못함: {}", describe(&e)),
        }

        let received = sum(&self.traffic());
        let seconds = self.sampled_at.elapsed().as_secs_f64().max(f64::EPSILON);
        let sample = Sample {
            elapsed_seconds: self.started.elapsed().as_secs(),
            connected: self.shared.stats.connected.load(Relaxed),
            tick_p99_ms,
            reliable_bytes_per_second: (received.reliable - self.received.reliable) as f64
                / seconds,
            datagram_bytes_per_second: (received.datagram - self.received.datagram) as f64
                / seconds,
        };
        self.received = received;
        self.sampled_at = Instant::now();

        self.samples += 1;
        if self.samples.is_multiple_of(SAMPLES_PER_LINE) {
            self.print(&sample);
        }
        self.timeline.push(sample);
    }

    fn traffic(&self) -> Vec<Bytes> {
        self.shared.stats.traffic.iter().map(|t| t.load()).collect()
    }

    fn print(&self, sample: &Sample) {
        let stats = &self.shared.stats;
        let tick = sample
            .tick_p99_ms
            .map_or("-".into(), |p99| format!("{p99:.2}ms"));
        let ack = stats.ack.percentiles().map_or("-".into(), |p| {
            format!("{:.0}/{:.0}/{:.0}ms", p.p50_ms, p.p95_ms, p.p99_ms)
        });
        println!(
            "[{:>4}초] 접속 {}/{}  틱 p99 {tick}  이동 응답 p50/p95/p99 {ack}  수신 {}/s  거절 {}  위반 {}  끊김 {}",
            sample.elapsed_seconds,
            sample.connected,
            stats.traffic.len(),
            bytes(sample.reliable_bytes_per_second + sample.datagram_bytes_per_second),
            stats.step_rejected.load(Relaxed),
            stats
                .violations()
                .iter()
                .map(|(_, count)| count)
                .sum::<u64>(),
            stats.disconnects().values().sum::<u64>(),
        );
    }
}

fn sum(per_bot: &[Bytes]) -> Bytes {
    per_bot.iter().fold(Bytes::default(), |a, b| Bytes {
        reliable: a.reliable + b.reliable,
        datagram: a.datagram + b.datagram,
    })
}
