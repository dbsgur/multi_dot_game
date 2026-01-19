//! 측정 결과를 판정하고 사람과 기계가 읽을 형태로 내보낸다.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering::Relaxed;

use clap::ValueEnum;
use protocol::reject;
use serde::Serialize;

use crate::Args;
use crate::behavior::Behavior;
use crate::check::Violation;
use crate::metrics::TickMetrics;
use crate::stats::{Bytes, Percentiles, Stats};

/// 전체 틱 중 이만큼이 기준 시간 안에 끝나야 한다.
const REQUIRED_SHARE: f64 = 0.99;
/// 틱이 이만큼(초) 늦으면 화면이 멈춘 것이 보인다. 드물어도 비율에 묻히지 않게 따로 센다.
const STALL: f64 = 0.5;
const TICKS_PER_SECOND: f64 = 10.0;
/// 사냥하는 봇 가운데 적어도 이만큼은 몬스터를 잡아 보상을 받아야 한다.
const REWARDED_SHARE: f64 = 0.1;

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
    hunt: Option<Hunt>,
    traffic_bytes_per_second: Traffic,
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

/// 사냥한 결과.
#[derive(Serialize)]
struct Hunt {
    /// 여럿이 함께 잡은 것도 한 마리로 센다.
    monsters_killed: u64,
    kills_per_bot_minute: f64,
    /// 잡는 데 보태 보상을 받은 횟수.
    rewards: u64,
    rewards_per_bot_minute: f64,
    rewarded_bots: usize,
    exp_per_bot_hour: f64,
    deaths: u64,
    deaths_per_bot_hour: f64,
    attacks: u64,
    skills: u64,
    /// 끝날 때 레벨마다 봇 수.
    levels: BTreeMap<u8, usize>,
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
    pub fn new(args: &'a Args, stats: &Stats, window: Window) -> Self {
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
        let mut criteria = vec![
            judge_connections(args.count as u64, &connections),
            judge_ticks(&ticks, args.max_tick_ms),
            judge_lateness(&ticks, args.max_late_ms),
            judge_steps(steps, steps_rejected),
            judge_step_ack(&step_ack, args.max_ack_ms),
            judge_violations(&violations),
        ];
        let hunt = (args.behavior == Behavior::Hunt).then(|| Hunt::new(stats, window.seconds));
        if let Some(hunt) = &hunt {
            criteria.push(judge_hunt(hunt, args.count));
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
            hunt,
            traffic_bytes_per_second: Traffic::new(&window.traffic, window.seconds),
            violations,
            timeline: window.timeline,
        }
    }

    pub fn print(&self) {
        let c = &self.config;
        println!();
        println!(
            "결과: 봇 {}개, {}, {}, {:.0}초 측정",
            c.count,
            option_name(&c.transport),
            option_name(&c.behavior),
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
        if let Some(hunt) = &self.hunt {
            hunt.print();
        }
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

impl Hunt {
    fn new(stats: &Stats, seconds: f64) -> Self {
        let hunting = &stats.hunting;
        let bots = stats.levels.len() as f64;
        let per_bot = |count: u64, unit_seconds: f64| count as f64 / bots * unit_seconds / seconds;
        let rewards: Vec<_> = stats.rewards.iter().map(|r| r.load(Relaxed)).collect();
        let rewarded_bots = rewards.iter().filter(|&&r| r > 0).count();
        let rewards = rewards.iter().sum();
        let (monsters_killed, deaths) = (hunting.kills.load(Relaxed), hunting.deaths.load(Relaxed));
        let mut levels = BTreeMap::new();
        for level in stats.levels.iter().map(|level| level.load(Relaxed)) {
            // 접속하지 못한 봇은 뺀다.
            if level > 0 {
                *levels.entry(level).or_default() += 1;
            }
        }
        Self {
            monsters_killed,
            kills_per_bot_minute: per_bot(monsters_killed, 60.0),
            rewards,
            rewards_per_bot_minute: per_bot(rewards, 60.0),
            rewarded_bots,
            exp_per_bot_hour: per_bot(hunting.exp.load(Relaxed), 3600.0),
            deaths,
            deaths_per_bot_hour: per_bot(deaths, 3600.0),
            attacks: hunting.attacks.load(Relaxed),
            skills: hunting.skills.load(Relaxed),
            levels,
        }
    }

    fn print(&self) {
        println!(
            "  사냥           {}마리 (봇당 1분에 {:.2}마리), 보상 {}번 (봇당 1분에 {:.2}번)",
            self.monsters_killed,
            self.kills_per_bot_minute,
            self.rewards,
            self.rewards_per_bot_minute
        );
        println!(
            "  봇당 1시간     경험치 {:.0}, 사망 {:.1}번",
            self.exp_per_bot_hour, self.deaths_per_bot_hour
        );
        println!(
            "  공격 요청      기본 공격 {}번, 스킬 {}번",
            self.attacks, self.skills
        );
        let levels: Vec<_> = self
            .levels
            .iter()
            .map(|(level, bots)| format!("{level}레벨 {bots}"))
            .collect();
        println!("  끝날 때 레벨   {}", levels.join(", "));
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

fn judge_connections(count: u64, c: &Connections) -> Criterion {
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

fn judge_ticks(ticks: &Result<Ticks, String>, limit_ms: f64) -> Criterion {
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
fn judge_lateness(ticks: &Result<Ticks, String>, limit_ms: f64) -> Criterion {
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
fn judge_steps(steps: u64, rejected: u64) -> Criterion {
    Criterion {
        name: "이동이 모두 받아들여짐",
        pass: steps > 0 && rejected == 0,
        detail: format!("{steps}번 중 {rejected}번 거절"),
    }
}

fn judge_step_ack(latency: &Option<Percentiles>, limit_ms: f64) -> Criterion {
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

fn judge_hunt(hunt: &Hunt, count: usize) -> Criterion {
    let required = (count as f64 * REWARDED_SHARE).ceil() as usize;
    Criterion {
        name: "봇이 몬스터를 잡음",
        pass: hunt.monsters_killed > 0 && hunt.rewarded_bots >= required,
        detail: format!(
            "{}마리, 보상을 받은 봇 {}개, 기준 {required}개",
            hunt.monsters_killed, hunt.rewarded_bots
        ),
    }
}

fn judge_violations(violations: &[ViolationCount]) -> Criterion {
    let total: u64 = violations.iter().map(|v| v.count).sum();
    Criterion {
        name: "프로토콜 위반 없음",
        pass: total == 0,
        detail: format!("{total}번"),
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
        reject::CHAT_LIMIT => "채팅 제한",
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

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::metrics::{Bucket, Histogram};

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
        judge_ticks(&ticks(&took, &took), 30.0).pass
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
            judge_lateness(&ticks(&took, &late), 50.0).pass
        };
        assert!(passes(99, 100));
        assert!(!passes(60, 100), "0.4초씩 자주 멈춤");
        assert!(!passes(99, 99), "한 번 오래 멈춤");
    }

    #[test]
    fn a_server_nobody_can_walk_on_fails() {
        assert!(judge_steps(100, 0).pass);
        assert!(!judge_steps(100, 1).pass);
        assert!(!judge_steps(0, 0).pass);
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
        assert!(judge_step_ack(&latency(300.0), 300.0).pass);
        assert!(!judge_step_ack(&latency(1_600.0), 300.0).pass);
        assert!(!judge_step_ack(&None, 300.0).pass);
    }

    #[test]
    fn a_hunt_without_kills_fails() {
        let hunt = |rewarded: usize| {
            let stats = Stats::new(100);
            for bot in 0..rewarded {
                stats.hunting.kills.fetch_add(1, Relaxed);
                stats.rewards[bot].fetch_add(2, Relaxed);
            }
            stats.levels[0].store(3, Relaxed);
            Hunt::new(&stats, 30.0)
        };
        assert!(!judge_hunt(&hunt(0), 100).pass);
        assert!(!judge_hunt(&hunt(9), 100).pass);
        let good = hunt(10);
        assert!(judge_hunt(&good, 100).pass);
        assert_eq!(good.kills_per_bot_minute, 0.2);
        assert_eq!(good.rewards_per_bot_minute, 0.4);
        assert_eq!(good.levels, BTreeMap::from([(3, 1)]));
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
        assert!(!judge_ticks(&Err("읽지 못함".into()), 30.0).pass);
    }

    #[test]
    fn one_lost_bot_fails() {
        let connections = |joined, at_end, lost: &[(&str, u64)]| Connections {
            joined,
            join_failures: BTreeMap::new(),
            connected_at_end: at_end,
            disconnects: lost.iter().map(|&(r, n)| (r.to_owned(), n)).collect(),
        };
        assert!(judge_connections(10, &connections(10, 10, &[])).pass);
        assert!(!judge_connections(10, &connections(10, 9, &[("Kick 9", 1)])).pass);
        assert!(!judge_connections(10, &connections(9, 9, &[])).pass);
    }
}
