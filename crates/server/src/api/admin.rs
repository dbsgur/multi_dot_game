//! 운영자가 `ADMIN_TOKEN`으로 쓰는 API.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use protocol::report;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tokio::sync::oneshot;

use super::error::ApiError;
use super::finish;
use crate::app::App;
use crate::game::Command;
use crate::limits::ClientKey;
use crate::moderation::{Moderator, Refusal};
use crate::store::{Penalty, PenaltyKind, Report};

/// 기록에서 채팅으로 명령한 운영자와 구분하는 이름. 닉네임으로 쓸 수 없는 글자가 들어 있다.
const ACTOR: &str = "/admin";
const MOST_REPORTS: u16 = 100;
const MOST_LOG_LINES: u16 = 200;

type Body<T> = Result<Json<T>, JsonRejection>;
type Done = Result<StatusCode, ApiError>;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/reports", get(reports))
        .route("/reports/{id}/close", post(close_report))
        .route("/characters/{name}", get(character))
        .route("/characters/{name}/kick", post(kick))
        .route("/characters/{name}/ban", post(ban))
        .route("/characters/{name}/mute", post(mute))
        .route("/characters/{name}/admin", post(set_admin))
        .route("/characters/{name}/password", post(reset_password))
        .route("/notice", post(notice))
        .route("/signups", post(signups))
        .route("/log", get(log))
}

fn moderator(app: Arc<App>) -> Moderator {
    Moderator {
        app,
        actor: ACTOR.to_owned(),
    }
}

fn read<T>(body: Body<T>) -> Result<T, ApiError> {
    let Json(body) = body.map_err(|_| ApiError::BAD_REQUEST)?;
    Ok(body)
}

fn at(time: SystemTime) -> String {
    let time = OffsetDateTime::from(time).replace_nanosecond(0);
    let text = time.ok().and_then(|time| time.format(&Rfc3339).ok());
    text.unwrap_or_default()
}

/// 남은 시간은 분으로 올린다.
fn penalty(penalty: Option<Penalty>) -> Value {
    penalty.map_or(Value::Null, |Penalty { left, reason }| {
        let minutes = left.div_duration_f64(Duration::from_secs(60)).ceil() as u64;
        json!({ "minutes_left": minutes, "reason": reason })
    })
}

#[derive(Serialize)]
struct Reports {
    total: u64,
    /// 오래된 것부터.
    reports: Vec<Value>,
}

async fn reports(State(app): State<Arc<App>>) -> Result<Json<Reports>, ApiError> {
    let (total, reports) = app.store.open_reports(MOST_REPORTS).await?;
    let reports = reports.into_iter().map(|filed| {
        let Report {
            id,
            reporter,
            target,
            text,
            lines,
            ..
        } = filed;
        let reason = match filed.reason {
            report::ABUSE => "abuse",
            report::SPAM => "spam",
            report::CHEATING => "cheating",
            _ => "other",
        };
        json!({
            "id": id, "at": at(filed.at), "reporter": reporter, "target": target,
            "reason": reason, "text": text, "lines": lines,
        })
    });
    Ok(Json(Reports {
        total,
        reports: reports.collect(),
    }))
}

async fn close_report(State(app): State<Arc<App>>, Path(id): Path<String>) -> Done {
    let id = id.parse().map_err(|_| Refusal::NoSuchReport)?;
    moderator(app).close_report(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn character(
    State(app): State<Arc<App>>,
    Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let (character, _) = moderator(Arc::clone(&app)).find(&name).await?;
    let profile = app.store.profile(character).await?;
    let profile = profile.ok_or(Refusal::NoSuchName)?;
    let (reply, online) = oneshot::channel();
    app.tell_game(Command::IsOnline { character, reply }).await;
    let standing = profile.standing;
    Ok(Json(json!({
        "name": profile.name,
        "online": online.await.unwrap_or(false),
        // 접속해 있으면 30초쯤 전의 값이다.
        "level": profile.level,
        "exp": profile.exp,
        "gold": profile.gold,
        "account": profile.account,
        "guest": standing.guest,
        "admin": standing.admin,
        "ban": penalty(standing.ban),
        "mute": penalty(standing.mute),
        "created_at": at(profile.created_at),
        "last_seen_at": at(profile.last_seen_at),
    })))
}

#[derive(Deserialize)]
struct KickRequest {
    #[serde(default)]
    reason: String,
}

async fn kick(
    State(app): State<Arc<App>>,
    Path(name): Path<String>,
    body: Body<KickRequest>,
) -> Done {
    let KickRequest { reason } = read(body)?;
    finish(async move { moderator(app).kick(&name, &reason).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct PenaltyRequest {
    /// 0이면 푼다.
    minutes: u32,
    #[serde(default)]
    reason: String,
}

async fn ban(app: State<Arc<App>>, name: Path<String>, body: Body<PenaltyRequest>) -> Done {
    punish(PenaltyKind::Ban, app, name, body).await
}

async fn mute(app: State<Arc<App>>, name: Path<String>, body: Body<PenaltyRequest>) -> Done {
    punish(PenaltyKind::Mute, app, name, body).await
}

async fn punish(
    kind: PenaltyKind,
    State(app): State<Arc<App>>,
    Path(name): Path<String>,
    body: Body<PenaltyRequest>,
) -> Done {
    let PenaltyRequest { minutes, reason } = read(body)?;
    finish(async move {
        let moderator = moderator(app);
        moderator.punish(kind, &name, minutes, &reason).await
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct AdminRequest {
    on: bool,
}

async fn set_admin(
    State(app): State<Arc<App>>,
    Path(name): Path<String>,
    body: Body<AdminRequest>,
) -> Done {
    let AdminRequest { on } = read(body)?;
    finish(async move { moderator(app).set_admin(&name, on).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn reset_password(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let client = ClientKey::from(peer.ip());
    let password =
        finish(async move { moderator(app).reset_password(client, &name).await }).await?;
    Ok(Json(json!({ "password": password })))
}

#[derive(Deserialize)]
struct NoticeRequest {
    text: String,
}

async fn notice(State(app): State<Arc<App>>, body: Body<NoticeRequest>) -> Done {
    let NoticeRequest { text } = read(body)?;
    if text.trim().is_empty() {
        return Err(ApiError::BAD_REQUEST);
    }
    moderator(app).notice(&text).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct SignupsRequest {
    open: bool,
}

async fn signups(State(app): State<Arc<App>>, body: Body<SignupsRequest>) -> Done {
    let SignupsRequest { open } = read(body)?;
    moderator(app).open_signups(open).await;
    Ok(StatusCode::NO_CONTENT)
}

/// 최근 것부터.
async fn log(State(app): State<Arc<App>>) -> Result<Json<Value>, ApiError> {
    let lines = app.store.read_log(MOST_LOG_LINES).await?;
    let lines = lines.into_iter().map(|line| {
        json!({
            "at": at(line.at), "actor": line.actor, "action": line.action,
            "target": line.target, "minutes": line.minutes, "reason": line.reason,
        })
    });
    Ok(Json(lines.collect()))
}
