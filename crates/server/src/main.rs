use anyhow::{Context, Result, bail};
use server::{Config, Server};
use tokio::signal::unix::{SignalKind, signal};
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    // 스레드가 생기기 전에 환경 변수를 바꿔야 한다.
    match dotenvy::dotenv() {
        Err(error) if !error.not_found() => return Err(error).context(".env"),
        _ => {}
    }
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    // 받은 메시지를 통째로 적는 단계를 끈다. 첫 메시지에는 토큰이 들어 있다.
    let filter = filter.add_directive("tungstenite=debug".parse()?);
    tracing_subscriber::fmt().with_env_filter(filter).init();
    // WebSocket 접속 하나가 파일 하나를 쓴다. 리눅스 기본값(1,024개)으로는 1,000명을 받지 못한다.
    if let Err(error) = rlimit::increase_nofile_limit(u64::MAX) {
        tracing::warn!(%error, "열 수 있는 파일 수를 늘리지 못했습니다");
    }
    let config = Config::from_env()?;
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run(config))
}

async fn run(config: Config) -> Result<()> {
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;

    let scheme = if config.tls.is_some() {
        "https"
    } else {
        "http"
    };
    let mut server = Server::start(config).await?;
    tracing::info!("HTTP와 WebSocket: {scheme}://{}", server.http_addr());
    match server.web_transport_url() {
        Some(url) => tracing::info!("WebTransport: {url}"),
        None => tracing::info!("WebTransport: 꺼짐"),
    }

    let crashed = tokio::select! {
        _ = interrupt.recv() => false,
        _ = terminate.recv() => false,
        () = server.game_ended() => true,
    };
    tracing::info!("서버를 끕니다");
    server.shutdown().await?;
    if crashed {
        bail!("게임 루프가 예기치 않게 멈췄습니다");
    }
    Ok(())
}
