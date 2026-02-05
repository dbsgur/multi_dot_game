//! HTTP API와 WebSocket 접속.

mod account;
mod admin;
mod error;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use anyhow::Context;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Request, State};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, HOST, ORIGIN};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use futures_util::StreamExt;
use protocol::{MAX_CLIENT_FRAME, PROTOCOL_VERSION};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::time::timeout;
use tower_http::cors::CorsLayer;

use crate::REQUEST_TIMEOUT;
use crate::app::App;
use crate::config::is_local_host;
use crate::limits::ClientKey;
use crate::link::{Sink, Source};
use crate::metrics::Transport;
use crate::session;
use error::ApiError;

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
        .allow_headers([CONTENT_TYPE, AUTHORIZATION])
        .max_age(Duration::from_secs(3600));
    let only_operators = middleware::from_fn_with_state(Arc::clone(&app), only_operators);
    let operators = Router::new()
        .route("/metrics", get(metrics))
        .nest("/admin", admin::routes())
        .layer(only_operators);

    Ok(Router::new()
        .route("/api/info", get(info))
        .nest("/api", account::routes())
        .merge(operators)
        .route("/healthz", get(health))
        .route("/ws", get(open_websocket))
        .fallback(async || ApiError::NOT_FOUND)
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(middleware::from_fn(limit_time))
        .layer(cors)
        .with_state(app))
}

/// 본문을 조금씩 보내며 연결을 붙잡고 있지 못하게 한다.
async fn limit_time(request: Request, next: Next) -> Result<Response, ApiError> {
    timeout(REQUEST_TIMEOUT, next.run(request))
        .await
        .map_err(|_| ApiError::TIMEOUT)
}

/// 도중에 요청이 끊겨도 `work`를 끝까지 한다. 저장소만 바꾸고 게임에 알리지 못하면
/// 탈퇴한 캐릭터가 계속 돌아다니는 일이 생긴다.
async fn finish<T: Send + 'static, E: Into<ApiError> + Send + 'static>(
    work: impl Future<Output = Result<T, E>> + Send + 'static,
) -> Result<T, ApiError> {
    let done = tokio::spawn(work).await;
    done.map_err(anyhow::Error::from)?.map_err(Into::into)
}

/// `Authorization: Bearer` 뒤의 토큰.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    // `to_str`은 ASCII가 아닌 `ADMIN_TOKEN`을 받지 않는다.
    let value = std::str::from_utf8(headers.get(AUTHORIZATION)?.as_bytes()).ok()?;
    value.strip_prefix("Bearer ")
}

/// 운영자만 볼 수 있는 주소.
async fn only_operators(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let headers = request.headers();
    let allowed = match &app.config.admin_token {
        Some(token) => bearer(headers).is_some_and(|given| {
            // 해시를 비교하면 걸리는 시간으로 토큰을 알아낼 수 없다.
            Sha256::digest(given) == Sha256::digest(token.expose())
        }),
        None => {
            // 남에게 연 서버라면 앞에 둔 프록시 때문에 모두가 이 컴퓨터에서 온 것으로 보인다.
            app.config.is_local()
                && peer.ip().to_canonical().is_loopback()
                && !comes_from_a_page(headers)
        }
    };
    if !allowed {
        return Err(ApiError::UNAUTHORIZED);
    }
    Ok(next.run(request).await)
}

/// 이 컴퓨터의 브라우저에 열린 다른 웹 페이지가 몰래 보낸 요청인지. 도메인을 이 컴퓨터의
/// 주소로 바꿔치기한 페이지는 `Host`가 다르다.
fn comes_from_a_page(headers: &HeaderMap) -> bool {
    let host = headers.get(HOST).and_then(|host| host.to_str().ok());
    headers.contains_key(ORIGIN) || !host.is_some_and(is_local_host)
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
        signups_open: app.signups_open.load(Relaxed),
        wt: app.web_transport.as_ref().map(|wt| WtInfo {
            url: wt.url.clone(),
            cert_hash: wt.cert_hash(),
        }),
    })
}

async fn health(State(app): State<Arc<App>>) -> Result<&'static str, StatusCode> {
    if app.game.is_closed() {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    Ok("ok")
}

async fn metrics(State(app): State<Arc<App>>) -> Response {
    let content_type = [(CONTENT_TYPE, "text/plain; version=0.0.4; charset=utf-8")];
    (content_type, app.metrics.render()).into_response()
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
