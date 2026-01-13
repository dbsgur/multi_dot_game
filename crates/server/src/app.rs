use std::sync::{Arc, Mutex as StdMutex, PoisonError};

use tokio::sync::{Mutex, mpsc};
use tokio_util::task::TaskTracker;
use world::WordFilter;

use crate::config::Config;
use crate::game::Command;
use crate::limits::{ConnectionLimiter, GuestLimiter};
use crate::metrics::Metrics;
use crate::store::{CharacterId, Store};

const LOGIN_TURNS: usize = 1024;
/// 접속 하나마다 허용하는 HTTP 연결 수. 접속하기 전에 API를 부르는 데만 쓰인다.
const HTTP_PER_CONNECTION: u32 = 4;

/// HTTP 처리와 접속 작업이 함께 쓰는 것들.
pub struct App {
    pub config: Config,
    pub store: Arc<Store>,
    pub metrics: Arc<Metrics>,
    pub game: mpsc::Sender<Command>,
    pub guests: GuestLimiter,
    /// 게임에 접속한 WebSocket과 WebTransport.
    pub connections: ConnectionLimiter,
    pub http_connections: ConnectionLimiter,
    pub words: WordFilter,
    pub map_hash: u32,
    pub web_transport: Option<WebTransportInfo>,
    /// 접속 작업들. 서버를 끌 때 마지막 인사가 끝나기를 기다린다.
    pub sessions: TaskTracker,
    login_turns: Vec<Mutex<()>>,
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
    ) -> Self {
        Self {
            guests: GuestLimiter::new(config.guests_per_hour, config.guests_per_day),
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
            login_turns: (0..LOGIN_TURNS).map(|_| Mutex::new(())).collect(),
        }
    }

    /// 캐릭터의 로그인 순서표. 다른 캐릭터와 겹칠 수 있지만 잠깐 기다릴 뿐이다.
    pub fn login_turn(&self, character: CharacterId) -> &Mutex<()> {
        &self.login_turns[character as usize % LOGIN_TURNS]
    }
}
