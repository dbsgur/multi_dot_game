//! 측정 결과를 판정하고 사람과 기계가 읽을 형태로 내보낸다.

mod audits;
mod judge;
mod play;

use std::collections::BTreeMap;
use std::sync::atomic::Ordering::Relaxed;

use clap::ValueEnum;
use protocol::reject;
use serde::Serialize;

use crate::Args;
use crate::check::Violation;
use crate::metrics::TickMetrics;
use crate::stats::{Bytes, Percentiles, Stats};

use audits::Audits;
use play::{Dressing, Play};

const TICKS_PER_SECOND: f64 = 10.0;
/// 틱이 이만큼(초) 늦으면 화면이 멈춘 것이 보인다. 드물어도 비율에 묻히지 않게 따로 센다.
const STALL: f64 = 0.5;

#[derive(Serialize)]
pub struct Report<'a> {
    pub pass: bool,
    pub criteria: Vec<Criterion>,
    config: &'a Args,
    measured_seconds: f64,
    connections: Connections,
    ticks: Option<Ticks>,
    step_ack: Option<Percentiles>,
    ping: Option<Percentiles>,
    steps: u64,
    steps_rejected: u64,
    rejects_by_code: BTreeMap<u8, u64>,
    #[serde(flatten)]
    play: Option<Play>,
    looks: Dressing,
    traffic_bytes_per_second: Traffic,
    audits: Audits,
    violations: Vec<ViolationCount>,
    timeline: Vec<Sample>,
}

#[derive(Serialize)]
pub struct Criterion {
    name: &'static str,
    pass: bool,
    detail: String,
}

#[derive(Serialize)]
struct Connections {
    joined: u64,
    join_failures: BTreeMap<String, u64>,
    connected_at_end: u64,
    disconnects: BTreeMap<String, u64>,
}

#[derive(Serialize)]
struct Ticks {
    per_second: f64,
    /// 서버가 밀려서 돌리지 않고 버린 틱. 기준 시간을 넘긴 것으로 친다.
    missing: u64,
    share_within_limit: f64,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    late_share_within_limit: f64,
    late_p99_ms: f64,
    stalls: u64,
    histograms: TickMetrics,
}

/// 초당 바이트. 메시지 내용만 세고 TLS, QUIC, WebSocket 머리말은 뺀다.
#[derive(Serialize)]
struct Traffic {
    reliable: f64,
    datagram: f64,
    per_bot_avg: f64,
    per_bot_min: f64,
    per_bot_max: f64,
}

#[derive(Serialize)]
struct ViolationCount {
    kind: Violation,
    count: u64,
    samples: Vec<String>,
}

/// 5초마다 한 번. 틱과 수신량은 직전 기록 이후의 값이다.
#[derive(Debug, Clone, Serialize)]
pub struct Sample {
    pub elapsed_seconds: u64,
    pub connected: u64,
    pub tick_p99_ms: Option<f64>,
    pub reliable_bytes_per_second: f64,
    pub datagram_bytes_per_second: f64,
}

/// 측정 구간에서 모은 것.
pub struct Window {
    pub seconds: f64,
    pub connected_at_end: u64,
    /// 봇마다 측정 구간에 받은 양.
    pub traffic: Vec<Bytes>,
    /// 읽지 못했으면 이유.
    pub ticks: Result<TickMetrics, String>,
    pub timeline: Vec<Sample>,
    pub interrupted: bool,
}

impl<'a> Report<'a> {
    /// `is_wild`는 봇이 몬스터가 있는 곳에서 놀았는지.
    pub fn new(args: &'a Args, stats: &Stats, is_wild: bool, window: Window) -> Self {
        let violations: Vec<_> = stats
            .violations()
            .into_iter()
            .map(|(kind, count)| ViolationCount {
                kind,
                count,
                samples: stats.violation_samples(kind),
            })
            .collect();
        let connections = Connections {
            joined: stats.joined.load(Relaxed),
            join_failures: stats.join_failures(),
            connected_at_end: window.connected_at_end,
            disconnects: stats.disconnects(),
        };
        let ticks = window
            .ticks
            .map(|metrics| Ticks::new(metrics, window.seconds, args));
        let step_ack = stats.ack.percentiles();
        let steps = stats.steps.load(Relaxed);
        let steps_rejected = stats.step_rejected.load(Relaxed);
        let audits = Audits::new(stats);
        let mut criteria = vec![
            judge::connections(args.count as u64, &connections),
            judge::ticks(&ticks, args.max_tick_ms),
            judge::lateness(&ticks, args.max_late_ms),
            judge::steps(steps, steps_rejected),
            judge::step_ack(&step_ack, args.max_ack_ms),
            judge::violations(&violations),
            audits.judge(is_wild),
        ];
        let play = Play::new(args.behavior, stats, window.seconds);
        if let Some(play) = &play {
            criteria.push(play.judge(args.count));
            criteria.extend(play.judge_rebirths());
        }
        if window.interrupted {
            criteria.push(Criterion {
                name: "측정 시간",
                pass: false,
                detail: format!(
                    "{:.0}초 만에 중단함 (예정 {}초)",
                    window.seconds, args.duration
                ),
            });
        }

        Self {
            pass: criteria.iter().all(|c| c.pass),
            criteria,
            config: args,
            measured_seconds: window.seconds,
            connections,
            ticks: ticks.ok(),
            step_ack,
            ping: stats.ping.percentiles(),
            steps,
            steps_rejected,
            rejects_by_code: stats.rejects(),
            play,
            looks: Dressing::new(stats),
            traffic_bytes_per_second: Traffic::new(&window.traffic, window.seconds),
            audits,
            violations,
            timeline: window.timeline,
        }
    }

    pub fn print(&self) {
        let c = &self.config;
        println!();
        let zone = c.zone.as_ref().map(|key| format!(" ({key})"));
        println!(
            "결과: 봇 {}개, {}, {}{}, {:.0}초 측정",
            c.count,
            option_name(&c.transport),
            option_name(&c.behavior),
            zone.unwrap_or_default(),
            self.measured_seconds
        );
        if let Some(t) = &self.ticks {
            println!(
                "  틱 처리 시간   p50 {:.2}ms  p95 {:.2}ms  p99 {:.2}ms  (초당 {:.2}틱)",
                t.p50_ms, t.p95_ms, t.p99_ms, t.per_second
            );
        }
        print_latency("이동 응답    ", &self.step_ack);
        print_latency("핑 왕복      ", &self.ping);
        println!(
            "  이동           {}번 보냄, {}번 거절",
            self.steps, self.steps_rejected
        );
        for (code, count) in &self.rejects_by_code {
            println!("  요청 거절      {}: {count}번", reject_reason(*code));
        }
        if let Some(play) = &self.play {
            play.print();
        }
        self.looks.print();
        let t = &self.traffic_bytes_per_second;
        println!(
            "  수신           초당 {} (스트림 {}, 데이터그램 {})",
            bytes(t.reliable + t.datagram),
            bytes(t.reliable),
            bytes(t.datagram)
        );
        println!(
            "  봇당 수신      초당 평균 {}, 최소 {}, 최대 {}",
            bytes(t.per_bot_avg),
            bytes(t.per_bot_min),
            bytes(t.per_bot_max)
        );
        self.audits.print();
        print_reasons("접속 실패", &self.connections.join_failures);
        print_reasons("끊김", &self.connections.disconnects);
        for v in &self.violations {
            println!("  위반           {}: {}번", v.kind.label(), v.count);
            for sample in &v.samples {
                println!("    예) {sample}");
            }
        }
        println!();
        for c in &self.criteria {
            println!("[{}] {}: {}", verdict(c.pass), c.name, c.detail);
        }
        println!("최종: {}", verdict(self.pass));
    }
}

impl Ticks {
    fn new(histograms: TickMetrics, seconds: f64, args: &Args) -> Self {
        let TickMetrics { took, late } = &histograms;
        // 재기 시작하고 끝낸 시점이 틱 사이 어디냐에 따라 하나는 덜 셀 수 있다.
        let expected = (seconds * TICKS_PER_SECOND) as u64;
        let missing = expected.saturating_sub(took.total() + 1);
        let ran = took.total() as f64;
        Self {
            per_second: ran / seconds,
            missing,
            share_within_limit: took.share_within(args.max_tick_ms / 1000.0) * ran
                / (ran + missing as f64).max(1.0),
            p50_ms: took.quantile(0.50) * 1000.0,
            p95_ms: took.quantile(0.95) * 1000.0,
            p99_ms: took.quantile(0.99) * 1000.0,
            late_share_within_limit: late.share_within(args.max_late_ms / 1000.0),
            late_p99_ms: late.quantile(0.99) * 1000.0,
            stalls: late.total() - late.count_within(STALL),
            histograms,
        }
    }
}

impl Traffic {
    fn new(per_bot: &[Bytes], seconds: f64) -> Self {
        let rate = |bytes: u64| bytes as f64 / seconds;
        let totals = || per_bot.iter().map(|b| b.reliable + b.datagram);
        Self {
            reliable: rate(per_bot.iter().map(|b| b.reliable).sum()),
            datagram: rate(per_bot.iter().map(|b| b.datagram).sum()),
            per_bot_avg: rate(totals().sum()) / per_bot.len() as f64,
            per_bot_min: rate(totals().min().unwrap_or(0)),
            per_bot_max: rate(totals().max().unwrap_or(0)),
        }
    }
}

fn reject_reason(code: u8) -> String {
    let reason = match code {
        reject::OUT_OF_RANGE => "사거리 밖",
        reject::NOT_ENOUGH_MP => "마력 부족",
        reject::COOLDOWN => "재사용 대기",
        reject::SKILL_LOCKED => "배우지 않은 스킬",
        reject::NOT_IN_TOWN => "마을 안",
        reject::NOT_FOUND => "대상 없음",
        reject::NOT_ENOUGH_GOLD => "골드 부족",
        reject::INVENTORY_FULL => "가방이 가득 참",
        reject::IN_COMBAT => "싸우는 중",
        reject::LEVEL_TOO_LOW => "레벨이 낮음",
        reject::MAX_ENHANCE => "더 강화할 수 없음",
        reject::CHAT_LIMIT => "채팅 제한",
        reject::NO_POTION => "물약 없음",
        reject::NO_SPARE => "예비 무기 없음",
        reject::POTION_FULL => "물약을 더 가질 수 없음",
        reject::ALREADY_FULL => "이미 가득 참",
        reject::MAX_BOON => "더 고를 수 없는 은혜",
        _ => return format!("코드 {code}"),
    };
    reason.to_owned()
}

fn option_name(value: &impl ValueEnum) -> String {
    value
        .to_possible_value()
        .expect("no skipped variants")
        .get_name()
        .to_owned()
}

fn verdict(pass: bool) -> &'static str {
    if pass { "PASS" } else { "FAIL" }
}

fn print_latency(name: &str, latency: &Option<Percentiles>) {
    match latency {
        Some(p) => println!(
            "  {name}  p50 {:.1}ms  p95 {:.1}ms  p99 {:.1}ms  최대 {:.1}ms  ({}번)",
            p.p50_ms, p.p95_ms, p.p99_ms, p.max_ms, p.count
        ),
        None => println!("  {name}  기록 없음"),
    }
}

fn print_reasons(name: &str, reasons: &BTreeMap<String, u64>) {
    for (reason, count) in reasons {
        println!("  {name}: {reason} ({count}번)");
    }
}

pub fn bytes(per_second: f64) -> String {
    match per_second {
        b if b >= 1e6 => format!("{:.2}MB", b / 1e6),
        b if b >= 1e3 => format!("{:.2}KB", b / 1e3),
        b => format!("{b:.0}B"),
    }
}
