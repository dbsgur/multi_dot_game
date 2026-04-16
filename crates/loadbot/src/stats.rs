//! 봇 1,000개가 잠금 없이 함께 쓰는 집계.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use serde::Serialize;

use crate::check::{Finding, Violation};

const BUCKET_MICROS: u64 = 100;
/// 0.1ms 간격으로 10초까지. 그보다 긴 값은 마지막 칸에 모으고 최댓값만 정확히 남긴다.
const BUCKETS: usize = 100_000;

pub struct Histogram {
    buckets: Box<[AtomicU64]>,
    max_micros: AtomicU64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Percentiles {
    pub count: u64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
}

impl Histogram {
    pub fn new() -> Self {
        Self {
            buckets: (0..=BUCKETS).map(|_| AtomicU64::new(0)).collect(),
            max_micros: AtomicU64::new(0),
        }
    }

    pub fn record(&self, value: Duration) {
        let micros = u64::try_from(value.as_micros()).unwrap_or(u64::MAX);
        let index = usize::try_from(micros / BUCKET_MICROS).map_or(BUCKETS, |i| i.min(BUCKETS));
        self.buckets[index].fetch_add(1, Relaxed);
        self.max_micros.fetch_max(micros, Relaxed);
    }

    /// 기록이 없으면 `None`. 값은 칸의 위쪽 경계라 실제보다 최대 0.1ms 크다.
    pub fn percentiles(&self) -> Option<Percentiles> {
        let counts: Vec<u64> = self.buckets.iter().map(|b| b.load(Relaxed)).collect();
        let count: u64 = counts.iter().sum();
        if count == 0 {
            return None;
        }
        let max_micros = self.max_micros.load(Relaxed);
        let at = |percent: u64| {
            let rank = (count * percent).div_ceil(100).max(1);
            let mut seen = 0;
            let index = counts
                .iter()
                .position(|n| {
                    seen += n;
                    seen >= rank
                })
                .expect("rank is within count");
            let upper = if index == BUCKETS {
                max_micros
            } else {
                (index as u64 + 1) * BUCKET_MICROS
            };
            upper.min(max_micros) as f64 / 1000.0
        };
        Some(Percentiles {
            count,
            p50_ms: at(50),
            p95_ms: at(95),
            p99_ms: at(99),
            max_ms: max_micros as f64 / 1000.0,
        })
    }
}

#[derive(Default)]
pub struct Traffic {
    pub reliable: AtomicU64,
    pub datagram: AtomicU64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Bytes {
    pub reliable: u64,
    pub datagram: u64,
}

impl Traffic {
    pub fn load(&self) -> Bytes {
        Bytes {
            reliable: self.reliable.load(Relaxed),
            datagram: self.datagram.load(Relaxed),
        }
    }
}

/// 모든 봇의 사냥을 더한 것.
#[derive(Default)]
pub struct Hunting {
    /// 여러 봇이 함께 본 죽음도 한 번만 센다.
    pub kills: AtomicU64,
    pub exp: AtomicU64,
    pub deaths: AtomicU64,
    pub attacks: AtomicU64,
    pub skills: AtomicU64,
    /// 서버가 받아들인 필살기와 이동 스킬, 대상 없이 바라보는 쪽으로 쓴 스킬.
    pub ultimates: AtomicU64,
    pub strides: AtomicU64,
    pub aired: AtomicU64,
}

/// 모든 봇이 보낸, 싸움이 아닌 요청.
#[derive(Default)]
pub struct Trading {
    pub sales: AtomicU64,
    pub enhances: AtomicU64,
    pub fittings: AtomicU64,
    pub swaps: AtomicU64,
    pub potions: AtomicU64,
    pub blocks: AtomicU64,
    pub rebirths: AtomicU64,
    pub travels: AtomicU64,
    pub looks: AtomicU64,
}

/// 봇마다 다른 봇들과 화면을 견준 것을 더한 것.
#[derive(Default)]
pub struct Audits {
    pub times: AtomicU64,
    /// 아래는 그때마다 정말로 견준 상대의 수.
    pub people: AtomicU64,
    pub places: AtomicU64,
    pub monsters: AtomicU64,
}

/// 보스와의 싸움.
pub struct BossFight {
    /// 봇마다 얻은 가장 높은 점수.
    pub points: Vec<AtomicU8>,
    pub rewards: AtomicU64,
}

/// 자주 나는 위반이 드문 위반의 예를 밀어내지 않게 종류마다 따로 센다.
const SAMPLES_PER_KIND: usize = 3;

pub struct Stats {
    /// 참일 때만 지연과 거절, 사냥 결과를 센다. 규칙 위반과 끊김은 접속하는 동안에도 센다.
    pub measuring: AtomicBool,
    pub joined: AtomicU64,
    pub failed: AtomicU64,
    pub connected: AtomicU64,
    pub steps: AtomicU64,
    pub step_rejected: AtomicU64,
    pub ack: Histogram,
    pub ping: Histogram,
    /// 봇마다 하나.
    pub traffic: Vec<Traffic>,
    pub hunting: Hunting,
    pub trading: Trading,
    pub audits: Audits,
    pub boss: BossFight,
    /// 봇마다 서버가 받아들인 거래(사고팔기, 강화, 갈아입기)의 수.
    pub deals: Vec<AtomicU64>,
    /// 봇마다 몬스터를 잡아 보상을 받은 횟수.
    pub rewards: Vec<AtomicU64>,
    /// 봇마다 마지막으로 들은 레벨. 아직 모르면 0.
    pub levels: Vec<AtomicU8>,
    /// 봇마다 다른 안전지대로 건너간 횟수.
    pub trips: Vec<AtomicU64>,
    /// 봇마다 환생한 횟수. 접속하자마자 할 수 있어 재기 전에도 센다.
    pub rebirths: Vec<AtomicU64>,
    /// 봇마다 겉모습이 바뀐 횟수.
    pub looks: Vec<AtomicU64>,
    /// 낀 갑옷이나 장신구가 바뀌어 남에게 보이는 모습이 달라진 횟수.
    pub dresses: AtomicU64,
    /// 봇마다 환생해야 할 봇이 30레벨이었던 적이 있는지.
    pub veterans: Vec<AtomicBool>,
    violations: [AtomicU64; Violation::ALL.len()],
    samples: Mutex<Vec<(Violation, String)>>,
    disconnects: Mutex<BTreeMap<String, u64>>,
    join_failures: Mutex<BTreeMap<String, u64>>,
    rejects: Mutex<BTreeMap<u8, u64>>,
}

impl Stats {
    pub fn new(count: usize) -> Self {
        Self {
            measuring: AtomicBool::new(false),
            joined: AtomicU64::new(0),
            failed: AtomicU64::new(0),
            connected: AtomicU64::new(0),
            steps: AtomicU64::new(0),
            step_rejected: AtomicU64::new(0),
            ack: Histogram::new(),
            ping: Histogram::new(),
            traffic: (0..count).map(|_| Traffic::default()).collect(),
            hunting: Hunting::default(),
            trading: Trading::default(),
            audits: Audits::default(),
            boss: BossFight {
                points: (0..count).map(|_| AtomicU8::new(0)).collect(),
                rewards: AtomicU64::new(0),
            },
            deals: (0..count).map(|_| AtomicU64::new(0)).collect(),
            rewards: (0..count).map(|_| AtomicU64::new(0)).collect(),
            levels: (0..count).map(|_| AtomicU8::new(0)).collect(),
            trips: (0..count).map(|_| AtomicU64::new(0)).collect(),
            rebirths: (0..count).map(|_| AtomicU64::new(0)).collect(),
            looks: (0..count).map(|_| AtomicU64::new(0)).collect(),
            dresses: AtomicU64::new(0),
            veterans: (0..count).map(|_| AtomicBool::new(false)).collect(),
            violations: std::array::from_fn(|_| AtomicU64::new(0)),
            samples: Mutex::default(),
            disconnects: Mutex::default(),
            join_failures: Mutex::default(),
            rejects: Mutex::default(),
        }
    }

    pub fn is_measuring(&self) -> bool {
        self.measuring.load(Relaxed)
    }

    pub fn violation(&self, bot: usize, finding: Finding) {
        let Finding { kind, detail } = finding;
        let before = self.violations[kind as usize].fetch_add(1, Relaxed);
        if before < SAMPLES_PER_KIND as u64 {
            let sample = (kind, format!("봇 {bot}: {detail}"));
            self.samples.lock().unwrap().push(sample);
        }
    }

    pub fn violations(&self) -> Vec<(Violation, u64)> {
        Violation::ALL
            .iter()
            .map(|&kind| (kind, self.violations[kind as usize].load(Relaxed)))
            .filter(|&(_, count)| count > 0)
            .collect()
    }

    pub fn violation_samples(&self, kind: Violation) -> Vec<String> {
        let samples = self.samples.lock().unwrap();
        let of_kind = samples.iter().filter(|(k, _)| *k == kind);
        of_kind.map(|(_, sample)| sample.clone()).collect()
    }

    pub fn disconnected(&self, reason: String) {
        *self.disconnects.lock().unwrap().entry(reason).or_default() += 1;
    }

    pub fn disconnects(&self) -> BTreeMap<String, u64> {
        self.disconnects.lock().unwrap().clone()
    }

    pub fn join_failed(&self, reason: String) {
        *self
            .join_failures
            .lock()
            .unwrap()
            .entry(reason)
            .or_default() += 1;
        self.failed.fetch_add(1, Relaxed);
    }

    pub fn join_failures(&self) -> BTreeMap<String, u64> {
        self.join_failures.lock().unwrap().clone()
    }

    pub fn rejected(&self, code: u8) {
        *self.rejects.lock().unwrap().entry(code).or_default() += 1;
    }

    pub fn rejects(&self) -> BTreeMap<u8, u64> {
        self.rejects.lock().unwrap().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_histogram_has_no_percentiles() {
        assert_eq!(Histogram::new().percentiles(), None);
    }

    #[test]
    fn percentiles_use_nearest_rank() {
        let h = Histogram::new();
        for ms in 1..=100 {
            h.record(Duration::from_millis(ms) - Duration::from_micros(50));
        }
        let p = h.percentiles().unwrap();
        assert_eq!(p.count, 100);
        assert_eq!((p.p50_ms, p.p95_ms, p.p99_ms), (50.0, 95.0, 99.0));
        assert_eq!(p.max_ms, 99.95);
    }

    #[test]
    fn single_value_is_every_percentile() {
        let h = Histogram::new();
        h.record(Duration::from_micros(1234));
        let p = h.percentiles().unwrap();
        assert_eq!((p.p50_ms, p.p99_ms, p.max_ms), (1.234, 1.234, 1.234));
    }

    #[test]
    fn values_past_the_last_bucket_keep_the_exact_max() {
        let h = Histogram::new();
        h.record(Duration::from_millis(1));
        h.record(Duration::from_secs(42));
        let p = h.percentiles().unwrap();
        assert_eq!(p.p99_ms, 42_000.0);
        assert_eq!(p.max_ms, 42_000.0);
    }

    #[test]
    fn violations_are_counted_by_kind() {
        let stats = Stats::new(1);
        let many = [Violation::UnknownMove; 5];
        for kind in many.into_iter().chain([Violation::PlayerCap]) {
            stats.violation(
                0,
                Finding {
                    kind,
                    detail: String::new(),
                },
            );
        }
        assert_eq!(
            stats.violations(),
            [(Violation::UnknownMove, 5), (Violation::PlayerCap, 1)]
        );
        assert_eq!(stats.violation_samples(Violation::UnknownMove).len(), 3);
        assert_eq!(stats.violation_samples(Violation::PlayerCap).len(), 1);
    }
}
