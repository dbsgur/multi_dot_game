//! 캐릭터, 계정, 신고가 저장되는 곳. 메모리와 PostgreSQL이 똑같이 움직인다.

mod memory;
mod postgres;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant, SystemTime};

use anyhow::Result;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};
use world::CharacterSave;

use crate::config::StoreConfig;
use memory::MemoryStore;
use postgres::Postgres;

pub type CharacterId = i64;

/// 캐릭터 하나에 살아 있을 수 있는 토큰 수. 넘으면 오래전에 만든 것부터 무효가 된다.
const MAX_TOKENS: usize = 5;
/// 한 사람이 1시간에 신고할 수 있는 횟수.
const REPORTS_PER_HOUR: usize = 5;

const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// 이만큼 접속하지 않은 게스트는 지운다.
const GUEST_LIFE: Duration = Duration::from_secs(30 * DAY.as_secs());
/// 경험치를 한 번도 얻지 못한 게스트는 이만큼만 남긴다.
const UNUSED_GUEST_LIFE: Duration = DAY;

/// 접속용 토큰의 SHA-256. 원래 값은 어디에도 저장하지 않는다.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct TokenHash([u8; 32]);

impl TokenHash {
    pub fn of(token: &str) -> Self {
        Self(Sha256::digest(token.as_bytes()).into())
    }
}

/// 추측할 수 없는 새 토큰.
pub fn new_token() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// 저장된 비밀번호 해시. 비밀번호를 확인한 뒤에 바뀌지 않았는지 비교하는 데도 쓴다.
#[derive(Clone, PartialEq, Eq)]
pub struct PasswordHash(pub String);

/// 만들 계정. `id`는 소문자로 바꾼 것이다.
pub struct NewAccount {
    pub id: String,
    pub password: PasswordHash,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Created {
    Yes,
    NameTaken,
    IdTaken,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Registered {
    Yes,
    IdTaken,
    /// 토큰이 그사이 무효가 되었거나 이미 가입했다.
    NotGuest,
}

/// 아이디로 찾은 계정.
pub struct Account {
    pub character: CharacterId,
    pub name: String,
    pub password: PasswordHash,
    pub ban: Option<Penalty>,
}

/// 토큰의 주인.
pub struct Owner {
    pub character: CharacterId,
    pub name: String,
    /// 가입했으면 아이디와 비밀번호 해시.
    pub account: Option<(String, PasswordHash)>,
}

/// 게임 밖에서 바뀌는 것. 게임이 들고 있던 값과 다르면 언제나 이쪽이 맞다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    pub guest: bool,
    pub admin: bool,
    pub ban: Option<Penalty>,
    pub mute: Option<Penalty>,
}

/// 아직 끝나지 않은 정지나 채금.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Penalty {
    pub left: Duration,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PenaltyKind {
    Ban,
    Mute,
}

/// 운영자가 보는 캐릭터.
#[derive(Debug)]
pub struct Profile {
    pub name: String,
    pub level: u8,
    pub exp: u32,
    pub gold: u32,
    pub account: Option<String>,
    pub standing: Standing,
    pub created_at: SystemTime,
    pub last_seen_at: SystemTime,
}

/// 운영자가 한 일.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub actor: String,
    pub action: &'static str,
    pub target: Option<String>,
    pub minutes: Option<u32>,
    pub reason: String,
}

impl LogEntry {
    fn report_closed(id: i64, actor: &str, target: Option<String>) -> Self {
        Self {
            actor: actor.to_owned(),
            action: "close_report",
            target,
            minutes: None,
            reason: format!("#{id}"),
        }
    }
}

/// 남아 있는 기록.
#[derive(Debug, Clone)]
pub struct LogLine {
    pub at: SystemTime,
    pub actor: String,
    pub action: String,
    pub target: Option<String>,
    pub minutes: Option<u32>,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct NewReport {
    pub reporter: CharacterId,
    pub target: String,
    /// `protocol::report`의 이유.
    pub reason: u8,
    pub text: String,
    /// 대상이 마지막으로 한 말. 오래된 것부터.
    pub lines: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Reported {
    Yes,
    NoSuchName,
    Myself,
    /// 같은 사람을 하루 안에 이미 신고했다.
    Again,
    TooMany,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub id: i64,
    pub at: SystemTime,
    pub reporter: String,
    pub target: String,
    pub reason: u8,
    pub text: String,
    pub lines: Vec<String>,
}

/// 캐릭터 하나를 저장해 달라는 요청.
#[derive(Debug, Clone)]
pub struct SaveRequest {
    pub character: CharacterId,
    /// 요청마다 커지는 번호. 서버를 다시 켜도 이어진다.
    /// 어느 요청이 끝났는지, 어느 상태가 더 새것인지 이 값으로 안다.
    pub seq: u64,
    pub save: CharacterSave,
    pub since: Instant,
}

#[derive(Debug)]
pub enum SaveError {
    /// 저장소에 닿지 못했다. 기다렸다가 모두 다시 하면 된다.
    Unavailable(sqlx::Error),
    /// 일부 때문에 전체가 실패했다. 다른 작업이 잠가 둔 줄이 있는 경우 등이고, 나중에는 될 수 있다.
    Stuck(sqlx::Error),
    /// 저장할 수 없는 값이 있다. 다시 해도 똑같이 실패한다.
    Rejected(sqlx::Error),
}

pub enum Store {
    Memory(Box<MemoryStore>),
    Postgres(Box<Postgres>),
}

/// 두 저장소에 같은 일을 시킨다.
macro_rules! each {
    ($self:ident, $store:ident => $work:expr) => {
        match $self {
            Self::Memory($store) => Ok($work),
            Self::Postgres($store) => Ok($work.await?),
        }
    };
}

impl Store {
    pub async fn open(config: &StoreConfig) -> Result<Self> {
        match config {
            StoreConfig::Memory => {
                tracing::warn!("메모리에만 저장합니다. 서버를 끄면 캐릭터가 모두 사라집니다");
                Ok(Self::Memory(Box::default()))
            }
            StoreConfig::Postgres(options) => {
                let store = Postgres::open(options).await?;
                tracing::info!("PostgreSQL에 저장합니다");
                Ok(Self::Postgres(Box::new(store)))
            }
        }
    }

    /// 다른 서버가 이 저장소를 빼앗으면 돌아온다. 그때는 더 저장하면 안 된다.
    pub async fn taken_over(&self) {
        match self {
            Self::Memory(_) => std::future::pending().await,
            Self::Postgres(store) => store.taken_over().await,
        }
    }

    /// 다음 서버가 바로 쓸 수 있게 놓아준다.
    pub async fn close(&self) {
        if let Self::Postgres(store) = self {
            store.close().await;
        }
    }

    /// 이번에 켠 서버는 이보다 큰 [`SaveRequest::seq`]를 쓴다. 전에 쓴 어떤 번호보다도 크다.
    pub async fn seq_base(&self) -> Result<u64> {
        match self {
            Self::Memory(_) => Ok(0),
            Self::Postgres(store) => Ok(store.seq_base().await?),
        }
    }

    /// 새 캐릭터. `account`가 있으면 가입한 캐릭터, 없으면 게스트가 된다.
    /// 이름은 대소문자를 가리지 않고 하나뿐이어야 한다.
    pub async fn create(
        &self,
        token: TokenHash,
        save: &CharacterSave,
        account: Option<&NewAccount>,
    ) -> Result<Created> {
        each!(self, store => store.create(token, save, account))
    }

    pub async fn find(&self, token: TokenHash) -> Result<Option<CharacterId>> {
        each!(self, store => store.find(token))
    }

    /// 게임에 들어갈 캐릭터를 읽는다. 그사이 지워졌거나 토큰이 무효가 되었으면 `None`.
    pub async fn load(&self, token: TokenHash) -> Result<Option<(CharacterSave, Standing)>> {
        each!(self, store => store.load(token))
    }

    /// 상태는 이미 알 때, 게임 밖에서 바뀌는 것만 읽는다. 저장 중인 캐릭터에도 기다리지 않는다.
    pub async fn standing(&self, token: TokenHash) -> Result<Option<Standing>> {
        each!(self, store => store.standing(token))
    }

    /// 전부 저장하거나 하나도 저장하지 않는다. 한 캐릭터는 한 번만 들어 있어야 한다.
    /// 지워진 캐릭터는 되살리지 않는다.
    pub async fn save(&self, batch: &[&SaveRequest]) -> Result<(), SaveError> {
        match self {
            Self::Memory(store) => {
                store.save(batch);
                Ok(())
            }
            Self::Postgres(store) => store.save(batch).await,
        }
    }

    /// 오래 들어오지 않은 게스트를 지우고 그 수를 돌려준다. `keep`은 지우지 않는다.
    pub async fn delete_stale_guests(&self, keep: &[CharacterId]) -> Result<u64> {
        each!(self, store => store.delete_stale_guests(keep))
    }

    pub async fn account(&self, id: &str) -> Result<Option<Account>> {
        each!(self, store => store.account(id))
    }

    pub async fn owner(&self, token: TokenHash) -> Result<Option<Owner>> {
        each!(self, store => store.owner(token))
    }

    /// `token`을 가진 게스트를 가입시킨다. 그 캐릭터의 토큰은 `new_token` 하나만 남는다.
    pub async fn register(
        &self,
        token: TokenHash,
        account: &NewAccount,
        new_token: TokenHash,
    ) -> Result<Registered> {
        each!(self, store => store.register(token, account, new_token))
    }

    /// 로그인한 토큰을 더한다. 확인한 뒤에 비밀번호가 바뀌었으면 `false`.
    pub async fn add_token(
        &self,
        character: CharacterId,
        checked: &PasswordHash,
        token: TokenHash,
    ) -> Result<bool> {
        each!(self, store => store.add_token(character, checked, token))
    }

    /// 없는 토큰이면 `false`.
    pub async fn remove_token(&self, token: TokenHash) -> Result<bool> {
        each!(self, store => store.remove_token(token))
    }

    /// 비밀번호를 바꾸고 `token` 하나만 남긴다. 확인한 뒤에 비밀번호가 바뀌었으면 `false`.
    pub async fn change_password(
        &self,
        character: CharacterId,
        checked: &PasswordHash,
        password: &PasswordHash,
        token: TokenHash,
    ) -> Result<bool> {
        each!(self, store => store.change_password(character, checked, password, token))
    }

    /// 캐릭터, 계정, 토큰을 지운다. 확인한 뒤에 비밀번호가 바뀌었으면 `false`.
    pub async fn withdraw(&self, character: CharacterId, checked: &PasswordHash) -> Result<bool> {
        each!(self, store => store.withdraw(character, checked))
    }

    /// 이름으로 찾은 캐릭터와 그 이름의 원래 모양.
    pub async fn find_name(&self, name: &str) -> Result<Option<(CharacterId, String)>> {
        each!(self, store => store.find_name(name))
    }

    pub async fn profile(&self, character: CharacterId) -> Result<Option<Profile>> {
        each!(self, store => store.profile(character))
    }

    /// `entry.minutes`분 동안 막는다. 0이면 푼다. 지워진 캐릭터면 `false`.
    pub async fn punish(
        &self,
        kind: PenaltyKind,
        character: CharacterId,
        entry: &LogEntry,
    ) -> Result<bool> {
        each!(self, store => store.punish(kind, character, entry))
    }

    /// 지워진 캐릭터면 `false`.
    pub async fn set_admin(
        &self,
        character: CharacterId,
        admin: bool,
        entry: &LogEntry,
    ) -> Result<bool> {
        each!(self, store => store.set_admin(character, admin, entry))
    }

    /// 비밀번호를 새로 정하고 토큰을 모두 무효로 한다. 가입하지 않은 캐릭터면 `false`.
    pub async fn reset_password(
        &self,
        character: CharacterId,
        password: &PasswordHash,
        entry: &LogEntry,
    ) -> Result<bool> {
        each!(self, store => store.reset_password(character, password, entry))
    }

    pub async fn report(&self, report: &NewReport) -> Result<Reported> {
        each!(self, store => store.report(report))
    }

    /// 처리하지 않은 신고의 수와, 오래된 것부터 `limit`개.
    pub async fn open_reports(&self, limit: u16) -> Result<(u64, Vec<Report>)> {
        each!(self, store => store.open_reports(limit))
    }

    /// 처리한 것으로 표시한다. 없거나 이미 처리했으면 `false`.
    pub async fn close_report(&self, id: i64, actor: &str) -> Result<bool> {
        each!(self, store => store.close_report(id, actor))
    }

    pub async fn write_log(&self, entry: &LogEntry) -> Result<()> {
        each!(self, store => store.write_log(entry))
    }

    /// 최근 것부터 `limit`개.
    pub async fn read_log(&self, limit: u16) -> Result<Vec<LogLine>> {
        each!(self, store => store.read_log(limit))
    }
}
