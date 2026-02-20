//! 게임에서 온 신고와 운영자의 명령을 처리하는 창구. 저장소를 기다려야 해서 게임 루프 밖에서 한다.

mod order;

use std::sync::Arc;

use protocol::report;
use tokio::sync::mpsc;

use crate::app::App;
use crate::game::{Command, SessionKey};
use crate::moderation::{MAX_MINUTES, Moderator, Refusal};
use crate::store::{NewReport, PenaltyKind, Report, Reported};
use crate::text::{is_valid_nickname, length_text};
use order::Order;

const QUEUE: usize = 256;
/// `/신고`로 한 번에 보여 줄 수.
const SHOWN_REPORTS: u16 = 5;

/// 게임 루프가 일을 맡기는 쪽. 신고가 밀려도 운영자의 명령은 늦어지지 않게 줄을 나눈다.
pub struct Desk {
    orders: mpsc::Sender<Request>,
    reports: mpsc::Sender<Request>,
}

pub struct Inbox {
    orders: mpsc::Receiver<Request>,
    reports: mpsc::Receiver<Request>,
}

pub struct Request {
    pub session: SessionKey,
    pub job: Job,
}

pub enum Job {
    /// `by`는 명령한 운영자의 이름.
    Order {
        by: String,
        line: String,
    },
    Report(NewReport),
    /// 운영자가 들어왔다. 밀린 신고가 있으면 알려 준다.
    Backlog,
}

pub fn open() -> (Desk, Inbox) {
    let (orders, order_rx) = mpsc::channel(QUEUE);
    let (reports, report_rx) = mpsc::channel(QUEUE);
    let inbox = Inbox {
        orders: order_rx,
        reports: report_rx,
    };
    (Desk { orders, reports }, inbox)
}

impl Desk {
    /// 줄이 가득 찼으면 `false`.
    pub fn try_send(&self, request: Request) -> bool {
        let line = match request.job {
            Job::Order { .. } => &self.orders,
            // 밀린 신고도 같은 줄에서 센다. 새 신고를 알린 뒤에 그 전에 센 수를 말하지 않는다.
            Job::Report(_) | Job::Backlog => &self.reports,
        };
        line.try_send(request).is_ok()
    }
}

#[cfg(test)]
impl Inbox {
    pub fn next_order(&mut self) -> Option<Request> {
        self.orders.try_recv().ok()
    }

    pub fn next_report(&mut self) -> Option<Request> {
        self.reports.try_recv().ok()
    }
}

pub async fn run(app: Arc<App>, inbox: Inbox) {
    tokio::join!(serve(&app, inbox.orders), serve(&app, inbox.reports));
}

async fn serve(app: &Arc<App>, mut requests: mpsc::Receiver<Request>) {
    while let Some(Request { session, job }) = requests.recv().await {
        let lines = match job {
            Job::Order { by, line } => {
                let app = Arc::clone(app);
                follow(&Moderator { app, actor: by }, &line).await
            }
            Job::Report(report) => vec![file(app, &report).await.to_owned()],
            Job::Backlog => waiting_reports(app).await.into_iter().collect(),
        };
        app.tell_game(Command::Answer { session, lines }).await;
    }
}

/// 신고를 저장해 운영자에게 알리고, 신고한 사람에게 보여 줄 말을 돌려준다.
async fn file(app: &App, report: &NewReport) -> &'static str {
    const NO_SUCH_NAME: &str = "없는 이름입니다. 신고하지 못했습니다.";
    if !is_valid_nickname(&report.target) {
        return NO_SUCH_NAME;
    }
    match app.store.report(report).await {
        Ok(Reported::Yes) => {
            if let Some(waiting) = waiting_reports(app).await {
                let news = format!("새 신고가 들어왔습니다. {waiting}");
                app.tell_game(Command::TellOperators(news)).await;
            }
            "신고했습니다. 운영자가 확인합니다."
        }
        Ok(Reported::NoSuchName) => NO_SUCH_NAME,
        Ok(Reported::Myself) => "자신은 신고할 수 없습니다.",
        Ok(Reported::Again) => "같은 사람은 하루에 한 번만 신고할 수 있습니다.",
        Ok(Reported::TooMany) => "신고는 1시간에 5번까지 할 수 있습니다.",
        Err(error) => {
            tracing::error!(%error, "신고 저장 실패");
            "지금은 신고할 수 없습니다. 잠시 뒤 다시 해 주세요."
        }
    }
}

/// 처리하지 않은 신고가 있으면 운영자에게 보여 줄 말.
async fn waiting_reports(app: &App) -> Option<String> {
    match app.store.open_reports(1).await {
        Ok((0, _)) => None,
        Ok((total, _)) => Some(format!("처리할 신고 {total}건 (/신고)")),
        Err(error) => {
            tracing::error!(%error, "밀린 신고를 세지 못했습니다");
            None
        }
    }
}

/// 명령을 따르고, 명령한 사람에게 보여 줄 줄들을 돌려준다.
async fn follow(moderator: &Moderator, line: &str) -> Vec<String> {
    let order = match order::parse(line) {
        Ok(order) => order,
        Err(help) => return vec![help],
    };
    let is_actor = |name: &str| name.to_lowercase() == moderator.actor.to_lowercase();
    if order.target().is_some_and(is_actor) {
        return vec!["자신에게는 쓸 수 없습니다.".to_owned()];
    }
    let done = match order {
        Order::Help => return order::help(),
        Order::Reports => list_reports(moderator).await,
        Order::Kick { name, reason } => {
            let kicked = moderator.kick(name, &reason).await;
            kicked.map(|name| vec![format!("{name} 님의 접속을 끊었습니다.")])
        }
        Order::Ban(sentence) => punish(moderator, PenaltyKind::Ban, sentence).await,
        Order::Mute(sentence) => punish(moderator, PenaltyKind::Mute, sentence).await,
        Order::Notice(text) => {
            moderator.notice(&text).await;
            return Vec::new();
        }
        Order::Close(id) => {
            let closed = moderator.close_report(id).await;
            closed.map(|()| vec![format!("신고 {id}번을 처리했습니다.")])
        }
    };
    done.unwrap_or_else(|refusal| {
        let text = match refusal {
            Refusal::NoSuchName => "없는 이름입니다.",
            Refusal::Offline => "접속해 있지 않습니다.",
            Refusal::NoSuchReport => "없거나 이미 처리한 신고입니다.",
            Refusal::Guest | Refusal::Busy => "지금은 할 수 없습니다.",
            Refusal::Failed(error) => {
                tracing::error!(%error, "운영자 명령 실패");
                "저장소에 문제가 있어 하지 못했습니다. 잠시 뒤 다시 해 주세요."
            }
        };
        vec![text.to_owned()]
    })
}

async fn punish(
    moderator: &Moderator,
    kind: PenaltyKind,
    sentence: order::Sentence<'_>,
) -> Result<Vec<String>, Refusal> {
    let order::Sentence {
        name,
        minutes,
        reason,
    } = sentence;
    let minutes = minutes.min(MAX_MINUTES);
    let name = moderator.punish(kind, name, minutes, &reason).await?;
    let what = match kind {
        PenaltyKind::Ban => "접속",
        PenaltyKind::Mute => "채팅",
    };
    let text = if minutes == 0 {
        format!("{name} 님이 다시 {what}할 수 있습니다.")
    } else {
        let length = length_text(std::time::Duration::from_secs(60 * u64::from(minutes)));
        format!("{name} 님의 {what}을 {length} 동안 막았습니다.")
    };
    Ok(vec![text])
}

async fn list_reports(moderator: &Moderator) -> Result<Vec<String>, Refusal> {
    let store = &moderator.app.store;
    let (total, reports) = store.open_reports(SHOWN_REPORTS).await?;
    if total == 0 {
        return Ok(vec!["처리할 신고가 없습니다.".to_owned()]);
    }
    let mut lines: Vec<String> = reports.iter().flat_map(report_lines).collect();
    lines.push(format!(
        "처리할 신고 {total}건 가운데 {}건입니다. 처리했으면 /처리 번호",
        reports.len()
    ));
    Ok(lines)
}

fn report_lines(filed: &Report) -> Vec<String> {
    let reason = match filed.reason {
        report::ABUSE => "욕설",
        report::SPAM => "도배",
        report::CHEATING => "부정행위",
        _ => "기타",
    };
    let Report {
        id,
        target,
        reporter,
        text,
        ..
    } = filed;
    let mut lines = vec![format!(
        "[{id}번] {target} — {reason} (신고: {reporter}) {text}"
    )];
    lines.extend(filed.lines.iter().map(|line| format!("  {target}: {line}")));
    lines
}
