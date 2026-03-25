//! 봇을 많이 접속시켜 게임 서버가 버티는지 재는 부하 테스트.

mod api;
mod arms;
mod behavior;
mod bot;
mod check;
mod hunt;
mod map;
mod metrics;
mod pilgrim;
mod raid;
mod report;
mod roster;
mod rules;
mod stats;
#[cfg(test)]
mod testing;
mod town;
mod transport;
mod voyager;
mod walker;
mod watcher;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use clap::builder::PossibleValuesParser;
use clap::{Parser, ValueEnum};
use protocol::PROTOCOL_VERSION;
use rand::RngExt;
use serde::Serialize;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::{interval, sleep, timeout};

use crate::api::{Api, describe};
use crate::behavior::Behavior;
use crate::bot::Shared;
use crate::map::Map;
use crate::report::Report;
use crate::roster::{Roster, Sightings};
use crate::rules::{Rules, zones};
use crate::stats::Stats;
use crate::transport::WtEndpoints;
use crate::watcher::{SAMPLE_EVERY, Watcher};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    /// WebSocket
    Ws,
    /// WebTransport
    Wt,
    /// 반씩 섞음
    Mixed,
}

/// 봇을 접속시켜 서버를 측정하고, 기준을 넘으면 종료 코드 1을 돌려준다.
#[derive(Debug, Parser, Serialize)]
pub struct Args {
    /// 봇 수
    #[arg(long, default_value_t = 1000, value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(1..=20_000))]
    count: usize,
    /// 모두 접속한 뒤 측정할 시간(초)
    #[arg(long, default_value_t = 3600, value_parser = clap::value_parser!(u64).range(1..))]
    duration: u64,
    /// 모두 접속한 뒤 재기 전에 기다릴 시간(초). 먼 구역까지 걸어가는 동안을 재지 않게 한다
    #[arg(long, default_value_t = 0)]
    warmup: u64,
    /// 서버의 HTTP 주소
    #[arg(long, default_value = "http://127.0.0.1:8090")]
    api: String,
    #[arg(long, value_enum, default_value = "mixed")]
    transport: Transport,
    /// 초당 접속시킬 봇 수
    #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u32).range(1..))]
    ramp: u32,
    #[arg(long, value_enum, default_value = "walk")]
    behavior: Behavior,
    /// 놀 구역. 고르지 않으면 행동마다 정해진 곳에서 논다
    #[arg(long, value_parser = PossibleValuesParser::new(zones().iter().map(|zone| zone.key.as_str())))]
    zone: Option<String>,
    /// 봇 하나가 1분에 보낼 채팅 수
    #[arg(long, default_value_t = 0.0)]
    chat_rate: f64,
    /// /metrics를 읽을 운영자 토큰
    #[arg(long, env = "ADMIN_TOKEN", hide_env_values = true)]
    #[serde(skip)]
    admin_token: Option<String>,
    /// 결과를 JSON으로 저장할 경로
    #[arg(long)]
    #[serde(skip)]
    report: Option<PathBuf>,
    /// 틱의 99%가 끝나야 하는 시간(ms)
    #[arg(long, default_value_t = 30.0)]
    max_tick_ms: f64,
    /// 틱의 99%가 예정보다 이만큼(ms) 넘게 늦게 시작하면 안 된다
    #[arg(long, default_value_t = 50.0)]
    max_late_ms: f64,
    /// 이동 응답의 99%가 와야 하는 시간(ms). 틱을 기다리는 시간 최대 100ms가 들어 있다
    #[arg(long, default_value_t = 300.0)]
    max_ack_ms: f64,
}

#[tokio::main(worker_threads = 4)]
async fn main() -> ExitCode {
    match run(Args::parse()).await {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("오류: {}", describe(&e));
            ExitCode::FAILURE
        }
    }
}

async fn run(args: Args) -> Result<bool> {
    // 워크스페이스를 함께 빌드하면 암호 구현이 둘이 되어 rustls가 스스로 고르지 못한다.
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("first install");

    let shared = Arc::new(prepare(&args).await?);
    let (stop, stopped) = watch::channel(false);
    let mut bots = JoinSet::new();
    let mut watcher = Watcher::new(&shared);

    println!("봇 {}개를 초당 {}개씩 접속시킨다", args.count, args.ramp);
    let ready = async {
        ramp_up(&args, &shared, &stopped, &mut bots, &mut watcher).await?;
        if args.warmup > 0 {
            println!("{}초 동안 자리를 잡게 둔다", args.warmup);
            sleep(Duration::from_secs(args.warmup)).await;
        }
        anyhow::Ok(())
    };
    tokio::select! {
        ready = ready => ready?,
        _ = tokio::signal::ctrl_c() => bail!("재기 전에 중단함"),
    }
    println!("{}초 동안 측정한다", args.duration);
    let window = watcher.measure(Duration::from_secs(args.duration)).await?;

    stop.send_replace(true);
    while bots.join_next().await.is_some() {}
    if let Some(wt) = &shared.wt {
        // 서버가 사라졌으면 답이 오지 않으므로 잠깐만 기다린다.
        let _ = timeout(Duration::from_secs(3), wt.wait_idle()).await;
    }

    let is_wild = shared.place.is_wild(&shared.rules);
    let report = Report::new(&args, &shared.stats, is_wild, window);
    report.print();
    if let Some(path) = &args.report {
        std::fs::write(path, serde_json::to_vec_pretty(&report)?)
            .with_context(|| format!("{}에 쓸 수 없다", path.display()))?;
        println!("보고서: {}", path.display());
    }
    Ok(report.pass)
}

/// 한 시간을 재고 나서야 설정이 틀린 것을 알지 않도록 필요한 것을 먼저 모두 확인한다.
async fn prepare(args: &Args) -> Result<Shared> {
    let api = Api::new(&args.api, args.admin_token.clone())?;
    let map = Map::load()?;
    let rules = Rules::load().context("게임 데이터를 읽을 수 없다")?;
    let zone = args
        .zone
        .as_ref()
        .and_then(|key| zones().iter().find(|zone| zone.key == *key));
    let place = args.behavior.place(zone, &map, &rules)?;
    let info = api.info().await.context("/api/info를 읽을 수 없다")?;
    ensure!(
        info.protocol == PROTOCOL_VERSION,
        "프로토콜 버전이 다르다: 서버 {}, 봇 {PROTOCOL_VERSION}",
        info.protocol
    );
    ensure!(
        info.map_hash == map.hash,
        "맵이 다르다: 서버 {:#010x}, 봇 {:#010x}. 봇을 다시 빌드할 것",
        info.map_hash,
        map.hash
    );
    api.ticks().await.context("/metrics를 읽을 수 없다")?;

    let wt = match (args.transport, &info.wt) {
        (Transport::Ws, _) => None,
        (_, None) => bail!("서버가 WebTransport를 켜지 않았다. --transport ws로 실행할 것"),
        (Transport::Wt, Some(info)) => Some(WtEndpoints::new(info, args.count)?),
        (Transport::Mixed, Some(info)) => Some(WtEndpoints::new(info, args.count.div_ceil(2))?),
    };
    Ok(Shared {
        api,
        map,
        rules,
        stats: Stats::new(args.count),
        roster: Roster::new(args.count),
        sightings: Sightings::new(),
        behavior: args.behavior,
        place,
        chat_rate: args.chat_rate,
        name_tag: rand::rng().random(),
        wt,
    })
}

async fn ramp_up(
    args: &Args,
    shared: &Arc<Shared>,
    stopped: &watch::Receiver<bool>,
    bots: &mut JoinSet<()>,
    watcher: &mut Watcher<'_>,
) -> Result<()> {
    let stats = &shared.stats;
    let mut joins = interval(Duration::from_secs(1) / args.ramp);
    let mut samples = interval(SAMPLE_EVERY);
    let mut next = 0;
    while stats.joined.load(Relaxed) + stats.failed.load(Relaxed) < args.count as u64 {
        tokio::select! {
            _ = joins.tick(), if next < args.count => {
                let shared = Arc::clone(shared);
                let stopped = stopped.clone();
                let use_wt = match args.transport {
                    Transport::Ws => false,
                    Transport::Wt => true,
                    Transport::Mixed => next % 2 == 1,
                };
                bots.spawn(async move { bot::run(&shared, next, use_wt, stopped).await });
                next += 1;
            }
            _ = samples.tick() => watcher.sample().await,
            () = sleep(Duration::from_millis(100)), if next == args.count => {}
        }
    }
    for (reason, count) in stats.join_failures() {
        println!("접속 실패: {reason} ({count}번)");
    }
    ensure!(
        stats.joined.load(Relaxed) > 0,
        "봇이 하나도 접속하지 못했다"
    );
    Ok(())
}
