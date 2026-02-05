use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex as StdMutex, PoisonError};

use anyhow::Result;
use tokio::sync::{Mutex, MutexGuard, mpsc};
use tokio_util::task::TaskTracker;
use world::WordFilter;

use crate::config::Config;
use crate::game::Command;
use crate::limits::{ClientKey, ConnectionLimiter, LoginLimiter, Quota, new_characters};
use crate::metrics::Metrics;
use crate::password::Passwords;
use crate::store::{CharacterId, Store};

const TURNS: usize = 1024;
/// 접속 하나마다 허용하는 HTTP 연결 수. 접속하기 전에 API를 부르는 데만 쓰인다.
const HTTP_PER_CONNECTION: u32 = 4;

/// HTTP 처리와 접속 작업이 함께 쓰는 것들.
pub struct App {
    pub config: Config,
    pub store: Arc<Store>,
    pub metrics: Arc<Metrics>,
    pub game: mpsc::Sender<Command>,
    /// 새 캐릭터를 받을지. 운영자가 바꾼다.
    pub signups_open: AtomicBool,
    pub new_characters: Quota<ClientKey>,
    pub logins: LoginLimiter,
    pub passwords: Passwords,
    /// 게임에 접속한 WebSocket과 WebTransport.
    pub connections: ConnectionLimiter,
    pub http_connections: ConnectionLimiter,
    pub words: WordFilter,
    pub map_hash: u32,
    pub web_transport: Option<WebTransportInfo>,
    /// 접속 작업들. 서버를 끌 때 마지막 인사가 끝나기를 기다린다.
    pub sessions: TaskTracker,
    turns: Vec<Mutex<()>>,
}

/// `/api/info`로 알려 주는 WebTransport 접속 정보.
pub struct WebTransportInfo {
    pub url: String,
    /// 자체 서명 인증서일 때만 있다. 인증서를 새로 만들면 바뀐다.
    cert_hash: StdMutex<Option<String>>,
}

impl WebTransportInfo {
    pub fn new(url: String, cert_hash: Option<String>) -> Self {
        Self {
            url,
            cert_hash: StdMutex::new(cert_hash),
        }
    }

    pub fn cert_hash(&self) -> Option<String> {
        self.cert_hash
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn set_cert_hash(&self, hash: String) {
        *self
            .cert_hash
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(hash);
    }
}

impl App {
    pub fn new(
        config: Config,
        store: Arc<Store>,
        metrics: Arc<Metrics>,
        game: mpsc::Sender<Command>,
        map_hash: u32,
        web_transport: Option<WebTransportInfo>,
    ) -> Result<Self> {
        Ok(Self {
            signups_open: AtomicBool::new(config.signups_open),
            new_characters: new_characters(config.guests_per_hour, config.guests_per_day),
            logins: LoginLimiter::new(config.login_failures_per_id, config.login_failures_per_ip),
            passwords: Passwords::new()?,
            connections: ConnectionLimiter::new(config.connections_per_ip),
            http_connections: ConnectionLimiter::new(
                config
                    .connections_per_ip
                    .saturating_mul(HTTP_PER_CONNECTION),
            ),
            config,
            store,
            metrics,
            game,
            words: WordFilter::default(),
            map_hash,
            web_transport,
            sessions: TaskTracker::new(),
            turns: (0..TURNS).map(|_| Mutex::new(())).collect(),
        })
    }

    /// 캐릭터 하나의 접속, 가입, 탈퇴, 정지는 한 번에 하나씩 한다. 저장소를 바꾸고 게임에
    /// 알리기까지 들고 있어야, 그사이에 접속한 쪽이 옛 상태로 들어가지 않는다.
    /// 다른 캐릭터와 순서표가 겹칠 수 있지만 잠깐 기다릴 뿐이다.
    pub async fn turn(&self, character: CharacterId) -> MutexGuard<'_, ()> {
        self.turns[character as usize % TURNS].lock().await
    }

    /// 게임 루프에 알린다. 서버를 끄는 중이라 루프가 없으면 알릴 필요도 없다.
    pub async fn tell_game(&self, command: Command) {
        _ = self.game.send(command).await;
    }
}
