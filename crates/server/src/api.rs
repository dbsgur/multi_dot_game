//! HTTP API와 WebSocket 접속.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use anyhow::Context;
use axum::extract::rejection::JsonRejection;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Request, State};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, ORIGIN};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use protocol::{MAX_CLIENT_FRAME, PROTOCOL_VERSION};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::time::timeout;
use tower_http::cors::CorsLayer;
use world::CharacterSave;

use crate::REQUEST_TIMEOUT;
use crate::app::App;
use crate::limits::ClientKey;
use crate::link::{Sink, Source};
use crate::metrics::Transport;
use crate::session;
use crate::store::{Created, TokenHash, new_token};

const MAX_BODY: usize = 1024;
/// 기본값(128KiB)은 접속마다 미리 잡히므로 작은 메시지에 맞춰 줄인다.
const WS_READ_BUFFER: usize = 2 * 1024;

pub fn router(app: Arc<App>) -> anyhow::Result<Router> {
    let origins = app
        .config
        .allowed_origins
        .iter()
        .map(|origin| HeaderValue::from_str(origin))
        .collect::<Result<Vec<_>, _>>()
        .context("ALLOWED_ORIGINS의 값이 올바르지 않습니다")?;
    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([CONTENT_TYPE])
        .max_age(Duration::from_secs(3600));

    Ok(Router::new()
        .route("/api/info", get(info))
        .route("/api/guest", post(create_guest))
        .route("/healthz", get(health))
        .route("/metrics", get(metrics))
        .route("/ws", get(open_websocket))
        .fallback(async || ApiError::NOT_FOUND)
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(middleware::from_fn(limit_time))
        .layer(cors)
        .with_state(app))
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: &'static str,
}

impl ApiError {
    const NOT_FOUND: Self = Self::new(StatusCode::NOT_FOUND, "not_found", "없는 주소입니다.");
    const BAD_REQUEST: Self = Self::new(
        StatusCode::BAD_REQUEST,
        "bad_request",
        "요청 형식이 올바르지 않습니다.",
    );
    const TIMEOUT: Self = Self::new(
        StatusCode::REQUEST_TIMEOUT,
        "timeout",
        "요청이 너무 오래 걸려 끊었습니다.",
    );
    const SIGNUPS_CLOSED: Self = Self::new(
        StatusCode::FORBIDDEN,
        "signups_closed",
        "지금은 새 캐릭터를 만들 수 없습니다.",
    );
    const INVALID_NICKNAME: Self = Self::new(
        StatusCode::BAD_REQUEST,
        "invalid_nickname",
        "닉네임은 한글, 영문, 숫자로 2~8자여야 합니다.",
    );
    const BANNED_NICKNAME: Self = Self::new(
        StatusCode::BAD_REQUEST,
        "banned_nickname",
        "쓸 수 없는 말이 들어 있는 닉네임입니다.",
    );
    const NICKNAME_TAKEN: Self = Self::new(
        StatusCode::CONFLICT,
        "nickname_taken",
        "이미 쓰고 있는 닉네임입니다.",
    );
    const INVALID_JOB: Self = Self::new(StatusCode::BAD_REQUEST, "invalid_job", "없는 직업입니다.");
    const GUEST_LIMIT: Self = Self::new(
        StatusCode::TOO_MANY_REQUESTS,
        "guest_limit",
        "캐릭터를 너무 많이 만들었습니다. 나중에 다시 시도해 주세요.",
    );
    const CONNECTION_LIMIT: Self = Self::new(
        StatusCode::TOO_MANY_REQUESTS,
        "connection_limit",
        "같은 곳에서 너무 많이 접속했습니다.",
    );
    const FORBIDDEN_ORIGIN: Self = Self::new(
        StatusCode::FORBIDDEN,
        "forbidden_origin",
        "허용되지 않은 웹 페이지입니다.",
    );
    const UNAUTHORIZED: Self =
        Self::new(StatusCode::UNAUTHORIZED, "unauthorized", "권한이 없습니다.");
    const INTERNAL: Self = Self::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "서버에 문제가 생겼습니다. 잠시 뒤 다시 시도해 주세요.",
    );

    const fn new(status: StatusCode, code: &'static str, message: &'static str) -> Self {
        Self {
            status,
            code,
            message,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = json!({ "error": self.code, "message": self.message });
        (self.status, Json(body)).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        tracing::error!(%error, "API 처리 실패");
        Self::INTERNAL
    }
}

/// 본문을 조금씩 보내며 연결을 붙잡고 있지 못하게 한다.
async fn limit_time(request: Request, next: Next) -> Result<Response, ApiError> {
    timeout(REQUEST_TIMEOUT, next.run(request))
        .await
        .map_err(|_| ApiError::TIMEOUT)
}

#[derive(Serialize)]
struct Info {
    protocol: u8,
    map_hash: u32,
    online: u64,
    signups_open: bool,
    wt: Option<WtInfo>,
}

#[derive(Serialize)]
struct WtInfo {
    url: String,
    cert_hash: Option<String>,
}

async fn info(State(app): State<Arc<App>>) -> Json<Info> {
    Json(Info {
        protocol: PROTOCOL_VERSION,
        map_hash: app.map_hash,
        online: app.metrics.online.load(Relaxed),
        signups_open: app.config.signups_open,
        wt: app.web_transport.as_ref().map(|wt| WtInfo {
            url: wt.url.clone(),
            cert_hash: wt.cert_hash(),
        }),
    })
}

#[derive(Deserialize)]
struct GuestRequest {
    nickname: String,
    job: u8,
}

#[derive(Serialize)]
struct Guest {
    token: String,
    name: String,
}

async fn create_guest(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    request: Result<Json<GuestRequest>, JsonRejection>,
) -> Result<Json<Guest>, ApiError> {
    let Json(GuestRequest { nickname, job }) = request.map_err(|_| ApiError::BAD_REQUEST)?;
    if !app.config.signups_open {
        return Err(ApiError::SIGNUPS_CLOSED);
    }
    if !is_valid_nickname(&nickname) {
        return Err(ApiError::INVALID_NICKNAME);
    }
    if app.words.contains(&nickname) {
        return Err(ApiError::BANNED_NICKNAME);
    }
    if job > 1 {
        return Err(ApiError::INVALID_JOB);
    }

    let client = ClientKey::from(peer.ip());
    if !app.guests.take(client, Instant::now()) {
        return Err(ApiError::GUEST_LIMIT);
    }
    let token = new_token()?;
    let save = CharacterSave::new_guest(nickname.clone(), job);
    match app.store.create_guest(TokenHash::of(&token), save).await {
        Ok(Created::Yes) => Ok(Json(Guest {
            token,
            name: nickname,
        })),
        Ok(Created::NameTaken) => {
            app.guests.give_back(client);
            Err(ApiError::NICKNAME_TAKEN)
        }
        Err(error) => {
            app.guests.give_back(client);
            Err(error.into())
        }
    }
}

/// 한글은 완성된 글자만 받는다.
fn is_valid_nickname(name: &str) -> bool {
    (2..=8).contains(&name.chars().count())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ('가'..='힣').contains(&c))
}

async fn health(State(app): State<Arc<App>>) -> Result<&'static str, StatusCode> {
    if app.game.is_closed() {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    Ok("ok")
}

async fn metrics(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let allowed = match &app.config.admin_token {
        Some(token) => headers
            .get(AUTHORIZATION)
            .and_then(|value| value.as_bytes().strip_prefix(b"Bearer "))
            // 해시를 비교하면 걸리는 시간으로 토큰을 알아낼 수 없다.
            .is_some_and(|given| Sha256::digest(given) == Sha256::digest(token)),
        None => peer.ip().to_canonical().is_loopback(),
    };
    if !allowed {
        return Err(ApiError::UNAUTHORIZED);
    }
    let content_type = [(CONTENT_TYPE, "text/plain; version=0.0.4; charset=utf-8")];
    Ok((content_type, app.metrics.render()).into_response())
}

async fn open_websocket(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let allowed = match headers.get(ORIGIN) {
        Some(origin) => origin
            .to_str()
            .is_ok_and(|origin| app.config.allows_origin(Some(origin))),
        None => app.config.allows_origin(None),
    };
    if !allowed {
        return Err(ApiError::FORBIDDEN_ORIGIN);
    }
    let permit = app
        .connections
        .acquire(ClientKey::from(peer.ip()))
        .ok_or(ApiError::CONNECTION_LIMIT)?;

    Ok(upgrade
        .max_message_size(MAX_CLIENT_FRAME)
        .max_frame_size(MAX_CLIENT_FRAME)
        .read_buffer_size(WS_READ_BUFFER)
        .on_upgrade(move |socket| {
            let gauge = app.metrics.count_connection(Transport::WebSocket);
            let tracker = app.sessions.clone();
            tracker.track_future(async move {
                let (sink, source) = socket.split();
                session::serve(app, Source::WebSocket(source), Sink::WebSocket(sink)).await;
                drop((gauge, permit));
            })
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nickname_rules() {
        for ok in ["가나", "검객1", "Hero", "가나다라마바사아", "12"] {
            assert!(is_valid_nickname(ok), "{ok}");
        }
        for bad in [
            "",
            "가",
            "가나다라마바사아자",
            "가 나",
            "ㅋㅋ",
            "가나!",
            "名前",
            "가\u{200B}나",
            "\u{1100}\u{1161}\u{1102}\u{1161}",
        ] {
            assert!(!is_valid_nickname(bad), "{bad:?}");
        }
    }
}
