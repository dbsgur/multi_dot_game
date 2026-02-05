//! 게임 서버. 접속을 받아 게임 루프(`game`)와 이어 준다.

mod accept;
mod api;
mod app;
mod cleanup;
mod config;
mod desk;
mod game;
mod limits;
mod link;
mod metrics;
mod moderation;
mod password;
mod saver;
mod secret;
mod session;
mod store;
#[cfg(test)]
#[path = "../tests/live/database.rs"]
mod test_database;
mod text;
mod tls;
mod wt;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, bail};
use axum_server::tls_rustls::{RustlsAcceptor, RustlsConfig};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::sync::{mpsc, oneshot};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::timeout;
use world::{Map, TICKS_PER_SEC, World};
use wtransport::quinn::{Endpoint, VarInt};

pub use config::{Config, TlsFiles};
pub use secret::Secret;

use accept::Acceptor;
use app::{App, WebTransportInfo};
use game::{COMMAND_QUEUE, Command, Game};
use metrics::Metrics;
use saver::Saver;
use store::Store;
use tls::Certificate;

const MAP: &[u8] = include_bytes!("../../../shared/map.bin");

/// 요청 하나를 다 받고 답할 때까지, 그리고 다음 요청이 올 때까지 기다리는 시간.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// 이 간격으로 HTTP/2 ping을 보내, 인사 없이 사라진 상대를 찾는다.
const HTTP2_PING_EVERY: Duration = Duration::from_secs(15);
const LISTEN_BACKLOG: i32 = 1024;
/// 받지 않는 상대에게 커널이 쌓아 두는 양. 자동으로 커지게 두면 느린 접속을 몇 분씩 못 알아챈다.
const TCP_SEND_BUFFER: usize = 64 * 1024;

const SELF_SIGNED_CHECK: Duration = Duration::from_secs(60 * 60);
/// 14일짜리 인증서를 이만큼 쓰면 새로 만든다.
const SELF_SIGNED_LIFE: Duration = Duration::from_secs(10 * 24 * 60 * 60);

const SAVE_TIMEOUT: Duration = Duration::from_secs(20);
const SESSIONS_TIMEOUT: Duration = Duration::from_secs(4);
const ENDPOINT_TIMEOUT: Duration = Duration::from_secs(1);

/// 돌고 있는 서버. 끝낼 때는 반드시 [`Self::shutdown`]을 부른다.
pub struct Server {
    http_addr: SocketAddr,
    app: Arc<App>,
    http: axum_server::Handle<SocketAddr>,
    endpoint: Option<Endpoint>,
    game_ended: oneshot::Receiver<()>,
    saver: JoinHandle<()>,
    /// 서버를 끌 때 그냥 멈춰도 되는 작업들.
    background: JoinSet<()>,
}

impl Server {
    pub async fn start(config: Config) -> Result<Self> {
        let map = Map::load(MAP).context("shared/map.bin")?;
        let map_hash = map.hash();

        let (certificate, cert_hash) = match &config.tls {
            Some(files) => (Certificate::read(files)?, None),
            None => {
                let certificate = Certificate::self_signed()?;
                let hash = certificate.sha256_base64();
                (certificate, Some(hash))
            }
        };
        let endpoint = match config.wt_addr {
            Some(addr) => Some(wt::open(addr, &certificate)?),
            None => None,
        };
        let web_transport = match &endpoint {
            Some(endpoint) => Some(WebTransportInfo::new(
                config.wt_url(endpoint.local_addr()?),
                cert_hash,
            )),
            None => None,
        };
        let listener = listen(config.http_addr)
            .with_context(|| format!("HTTP 주소 {} 열기 실패", config.http_addr))?;
        let http_addr = listener.local_addr()?;

        let metrics = Arc::new(Metrics::default());
        let store = Arc::new(Store::open(&config.store).await?);
        let seq_base = store.seq_base().await?;
        let (commands, command_rx) = mpsc::channel(COMMAND_QUEUE);
        let (saves, save_rx) = mpsc::unbounded_channel();
        let world = World::new(
            world::Config {
                max_players: config.max_players,
                seed: getrandom::u64()?,
                boss_first_ticks: config
                    .boss_first_seconds
                    .map(|seconds| seconds.saturating_mul(TICKS_PER_SEC)),
            },
            map,
        );
        let (desk, inbox) = desk::open();
        let game = Game::new(world, saves, desk, Arc::clone(&metrics), seq_base);
        let game_ended = game.spawn(command_rx)?;
        let saver = Saver::new(Arc::clone(&store), Arc::clone(&metrics));
        let saver = tokio::spawn(saver.run(save_rx, commands.clone()));
        let app = Arc::new(App::new(
            config,
            store,
            metrics,
            commands,
            map_hash,
            web_transport,
        )?);

        let mut background = JoinSet::new();
        let tls = match app.config.tls {
            Some(_) => Some(RustlsConfig::from_config(certificate.for_http()?)),
            None => None,
        };
        let http = axum_server::Handle::new();
        background.spawn(serve_http(
            listener,
            tls.clone(),
            http.clone(),
            Arc::clone(&app),
            api::router(Arc::clone(&app))?,
        ));
        background.spawn(cleanup::run(Arc::clone(&app)));
        background.spawn(desk::run(Arc::clone(&app), inbox));
        background.spawn(stop_if_taken_over(Arc::clone(&app)));
        if let Some(endpoint) = &endpoint {
            background.spawn(wt::accept(Arc::clone(&app), endpoint.clone()));
        }
        if let Some(tls) = tls {
            background.spawn(watch_cert_files(
                Arc::clone(&app),
                certificate,
                tls,
                endpoint.clone(),
            ));
        } else if let Some(endpoint) = &endpoint {
            background.spawn(renew_self_signed(Arc::clone(&app), endpoint.clone()));
        }

        Ok(Self {
            http_addr,
            app,
            http,
            endpoint,
            game_ended,
            saver,
            background,
        })
    }

    pub fn http_addr(&self) -> SocketAddr {
        self.http_addr
    }

    /// 브라우저가 접속할 WebTransport 주소.
    pub fn web_transport_url(&self) -> Option<&str> {
        self.app.web_transport.as_ref().map(|wt| wt.url.as_str())
    }

    /// 게임 루프가 끝날 때까지 기다린다. 끄지 않았는데 돌아오면 루프가 죽은 것이다.
    pub async fn game_ended(&mut self) {
        _ = (&mut self.game_ended).await;
    }

    /// 모두에게 알리고 끊은 뒤, 저장이 끝나면 돌아온다.
    pub async fn shutdown(mut self) -> Result<()> {
        self.http.graceful_shutdown(Some(SESSIONS_TIMEOUT));
        _ = self.app.game.send(Command::Shutdown).await;

        let saved = timeout(SAVE_TIMEOUT, self.saver).await;
        self.app.sessions.close();
        _ = timeout(SESSIONS_TIMEOUT, self.app.sessions.wait()).await;

        self.background.shutdown().await;
        self.app.store.close().await;
        if let Some(endpoint) = self.endpoint {
            endpoint.close(VarInt::from_u32(0), b"");
            _ = timeout(ENDPOINT_TIMEOUT, endpoint.wait_idle()).await;
        }
        match saved {
            Ok(result) => Ok(result?),
            Err(_) => bail!(
                "캐릭터 {}명을 저장하지 못했습니다",
                self.app.metrics.unsaved.load(Relaxed)
            ),
        }
    }
}

/// 두 서버가 같은 캐릭터를 저장하면 서로의 것을 덮으므로, 늦게 온 쪽에 넘기고 끝낸다.
async fn stop_if_taken_over(app: Arc<App>) {
    app.store.taken_over().await;
    tracing::error!("다른 서버가 이 DB를 쓰기 시작해 서버를 끕니다");
    app.tell_game(Command::Shutdown).await;
}

fn listen(addr: SocketAddr) -> std::io::Result<std::net::TcpListener> {
    let socket = Socket::new(Domain::for_address(addr), Type::STREAM, Some(Protocol::TCP))?;
    if addr.is_ipv6() {
        socket.set_only_v6(false)?;
    }
    socket.set_reuse_address(true)?;
    // 받아들인 연결이 이 값을 물려받는다.
    socket.set_send_buffer_size(TCP_SEND_BUFFER)?;
    socket.bind(&addr.into())?;
    socket.listen(LISTEN_BACKLOG)?;
    Ok(socket.into())
}

async fn serve_http(
    listener: std::net::TcpListener,
    tls: Option<RustlsConfig>,
    handle: axum_server::Handle<SocketAddr>,
    app: Arc<App>,
    router: axum::Router,
) {
    let acceptor = Acceptor { app };
    let service = router.into_make_service_with_connect_info::<SocketAddr>();
    let result = async {
        let mut server = axum_server::from_tcp(listener)?
            .handle(handle)
            .first_request_timeout(REQUEST_TIMEOUT);
        server
            .http_builder()
            .http1()
            .header_read_timeout(REQUEST_TIMEOUT)
            .http2()
            .keep_alive_interval(HTTP2_PING_EVERY)
            .keep_alive_timeout(REQUEST_TIMEOUT);
        match tls {
            Some(tls) => {
                let acceptor = RustlsAcceptor::new(tls).acceptor(acceptor);
                server.acceptor(acceptor).serve(service).await
            }
            None => server.acceptor(acceptor).serve(service).await,
        }
    };
    if let Err(error) = result.await {
        tracing::error!(%error, "HTTP 서버가 멈췄습니다");
    }
}

async fn watch_cert_files(
    app: Arc<App>,
    mut current: Certificate,
    http: RustlsConfig,
    endpoint: Option<Endpoint>,
) {
    let Some(files) = &app.config.tls else {
        return;
    };
    loop {
        tokio::time::sleep(files.check_every).await;
        let reload = || -> Result<Option<Certificate>> {
            let certificate = Certificate::read(files)?;
            if certificate == current {
                return Ok(None);
            }
            let config = certificate.for_http()?;
            if let Some(endpoint) = &endpoint {
                wt::reload(endpoint, &certificate)?;
            }
            http.reload_from_config(config);
            Ok(Some(certificate))
        };
        match reload() {
            Ok(None) => {}
            Ok(Some(certificate)) => {
                current = certificate;
                tracing::info!("인증서를 다시 읽었습니다");
            }
            // 두 파일 중 하나만 바뀐 순간일 수 있다. 다음 번에 다시 시도한다.
            Err(error) => tracing::warn!(%error, "인증서를 다시 읽지 못했습니다"),
        }
    }
}

async fn renew_self_signed(app: Arc<App>, endpoint: Endpoint) {
    let mut made_at = SystemTime::now();
    loop {
        // 컴퓨터가 잠들면 타이머도 멈추므로, 길게 자지 않고 실제 시각을 자주 확인한다.
        tokio::time::sleep(SELF_SIGNED_CHECK).await;
        if made_at.elapsed().is_ok_and(|age| age < SELF_SIGNED_LIFE) {
            continue;
        }
        let renewed = Certificate::self_signed().and_then(|certificate| {
            wt::reload(&endpoint, &certificate)?;
            Ok(certificate.sha256_base64())
        });
        match renewed {
            Ok(hash) => {
                if let Some(wt) = &app.web_transport {
                    wt.set_cert_hash(hash);
                }
                made_at = SystemTime::now();
                tracing::info!("자체 서명 인증서를 새로 만들었습니다");
            }
            Err(error) => tracing::error!(%error, "자체 서명 인증서를 만들지 못했습니다"),
        }
    }
}
