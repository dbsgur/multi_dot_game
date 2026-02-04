//! 운영자가 하는 일. 채팅 명령과 `/admin` API가 함께 쓴다. 한 일은 모두 `admin_log`에 남는다.

use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use anyhow::anyhow;
use protocol::kick;
use tokio::sync::oneshot;

use crate::app::App;
use crate::game::{Command, Goodbye};
use crate::limits::ClientKey;
use crate::password::Busy;
use crate::secret::Secret;
use crate::store::{CharacterId, LogEntry, Penalty, PenaltyKind};
use crate::text::{MAX_NOTE, is_valid_nickname, one_line, penalty_text, with_reason};

/// 정지와 채금의 최대 길이. 10년이면 끝나지 않는 것과 같다.
pub const MAX_MINUTES: u32 = 10 * 365 * 24 * 60;
const MAX_NOTICE: usize = 200;
/// 헷갈리는 글자(0과 o, 1과 l)를 뺀 32개.
const PASSWORD_LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
const PASSWORD_LENGTH: usize = 12;

pub struct Moderator {
    pub app: Arc<App>,
    /// 기록에 남을 이름.
    pub actor: String,
}

#[derive(Debug)]
pub enum Refusal {
    NoSuchName,
    Offline,
    NoSuchReport,
    /// 가입하지 않아 비밀번호가 없다.
    Guest,
    /// 비밀번호 해시의 줄이 길다.
    Busy,
    Failed(anyhow::Error),
}

impl From<anyhow::Error> for Refusal {
    fn from(error: anyhow::Error) -> Self {
        Self::Failed(error)
    }
}

impl From<Busy> for Refusal {
    fn from(_: Busy) -> Self {
        Self::Busy
    }
}

pub fn ban_goodbye(ban: &Penalty) -> Goodbye {
    Goodbye {
        reason: kick::BANNED,
        text: ban_text(ban).into(),
    }
}

pub fn ban_text(ban: &Penalty) -> String {
    penalty_text("운영자가 접속을 막았습니다.", ban)
}

impl Moderator {
    /// 접속을 끊고 그 사람의 이름을 돌려준다.
    pub async fn kick(&self, name: &str, reason: &str) -> Result<String, Refusal> {
        let reason = one_line(reason, MAX_NOTE);
        let (reply, name_of) = oneshot::channel();
        let goodbye = Goodbye {
            reason: kick::ADMIN,
            text: with_reason("운영자가 접속을 끊었습니다.", &reason).into(),
        };
        let expel = Command::Expel {
            name: name.to_owned(),
            goodbye,
            reply,
        };
        self.app.tell_game(expel).await;
        let name = name_of.await.ok().flatten().ok_or(Refusal::Offline)?;
        self.log(self.entry("kick", Some(name.clone()), reason))
            .await;
        Ok(name)
    }

    /// `minutes`분 동안 막는다. 0이면 푼다. 접속하지 않은 사람에게도 걸린다.
    pub async fn punish(
        &self,
        kind: PenaltyKind,
        name: &str,
        minutes: u32,
        reason: &str,
    ) -> Result<String, Refusal> {
        let (character, name) = self.find(name).await?;
        let minutes = minutes.min(MAX_MINUTES);
        let action = match kind {
            PenaltyKind::Ban => "ban",
            PenaltyKind::Mute => "mute",
        };
        let entry = LogEntry {
            minutes: Some(minutes),
            ..self.entry(action, Some(name.clone()), one_line(reason, MAX_NOTE))
        };

        let _turn = self.app.turn(character).await;
        if !self.app.store.punish(kind, character, &entry).await? {
            return Err(Refusal::NoSuchName);
        }
        let penalty = (minutes > 0).then(|| Penalty {
            left: Duration::from_secs(60 * u64::from(minutes)),
            reason: entry.reason,
        });
        match (kind, penalty) {
            (PenaltyKind::Ban, Some(ban)) => {
                let goodbye = ban_goodbye(&ban);
                let kick = Command::Kick { character, goodbye };
                self.app.tell_game(kick).await;
            }
            // 접속해 있지 않으니 알릴 것이 없다.
            (PenaltyKind::Ban, None) => {}
            (PenaltyKind::Mute, mute) => {
                self.app.tell_game(Command::Mute { character, mute }).await;
            }
        }
        Ok(name)
    }

    /// 맵 전체에 알린다.
    pub async fn notice(&self, text: &str) {
        let text = one_line(text, MAX_NOTICE);
        self.app.tell_game(Command::Notice(text.clone())).await;
        self.log(self.entry("notice", None, text)).await;
    }

    pub async fn close_report(&self, id: i64) -> Result<(), Refusal> {
        let closed = self.app.store.close_report(id, &self.actor).await?;
        closed.then_some(()).ok_or(Refusal::NoSuchReport)
    }

    pub async fn set_admin(&self, name: &str, admin: bool) -> Result<(), Refusal> {
        let (character, name) = self.find(name).await?;
        let action = if admin { "admin_on" } else { "admin_off" };
        let entry = self.entry(action, Some(name), String::new());

        let _turn = self.app.turn(character).await;
        let set = self.app.store.set_admin(character, admin, &entry).await?;
        if !set {
            return Err(Refusal::NoSuchName);
        }
        self.app
            .tell_game(Command::SetAdmin { character, admin })
            .await;
        Ok(())
    }

    /// 임시 비밀번호를 만들어 돌려준다. 쓰고 있던 접속과 토큰은 모두 끊긴다.
    pub async fn reset_password(&self, client: ClientKey, name: &str) -> Result<String, Refusal> {
        let (character, name) = self.find(name).await?;
        let password = temporary_password()?;
        let secret = Secret::from(password.as_str());
        let hash = self.app.passwords.hash(client, secret).await??;
        let entry = self.entry("reset_password", Some(name), String::new());

        let _turn = self.app.turn(character).await;
        let store = &self.app.store;
        if !store.reset_password(character, &hash, &entry).await? {
            return Err(Refusal::Guest);
        }
        let goodbye = Goodbye {
            reason: kick::BAD_TOKEN,
            text: "비밀번호가 바뀌었습니다. 새 비밀번호로 다시 로그인해 주세요.".into(),
        };
        let kick = Command::Kick { character, goodbye };
        self.app.tell_game(kick).await;
        Ok(password)
    }

    /// 새 캐릭터를 받을지 정한다. 서버를 다시 켜면 설정의 값으로 돌아간다.
    pub async fn open_signups(&self, open: bool) {
        self.app.signups_open.store(open, Relaxed);
        let action = if open {
            "open_signups"
        } else {
            "close_signups"
        };
        self.log(self.entry(action, None, String::new())).await;
    }

    pub async fn find(&self, name: &str) -> Result<(CharacterId, String), Refusal> {
        if !is_valid_nickname(name) {
            return Err(Refusal::NoSuchName);
        }
        let found = self.app.store.find_name(name).await?;
        found.ok_or(Refusal::NoSuchName)
    }

    fn entry(&self, action: &'static str, target: Option<String>, reason: String) -> LogEntry {
        LogEntry {
            actor: self.actor.clone(),
            action,
            target,
            minutes: None,
            reason,
        }
    }

    /// 저장소가 멈춰도 할 수 있는 일은 하고 나서 적는다. 적지 못하면 서버 로그에라도 남긴다.
    async fn log(&self, entry: LogEntry) {
        if let Err(error) = self.app.store.write_log(&entry).await {
            tracing::error!(%error, ?entry, "운영자가 한 일을 기록하지 못했습니다");
        }
    }
}

fn temporary_password() -> anyhow::Result<String> {
    let mut bytes = [0; PASSWORD_LENGTH];
    getrandom::fill(&mut bytes).map_err(|error| anyhow!("{error}"))?;
    let letter = |byte| char::from(PASSWORD_LETTERS[usize::from(byte) % PASSWORD_LETTERS.len()]);
    Ok(bytes.map(letter).iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporary_passwords_can_be_read_aloud() {
        let (a, b) = (temporary_password().unwrap(), temporary_password().unwrap());
        assert_eq!(a.len(), PASSWORD_LENGTH);
        assert_ne!(a, b);
        assert!(!a.contains(['0', 'o', '1', 'l']));
    }
}
