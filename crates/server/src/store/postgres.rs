mod accounts;
mod characters;
mod lease;
mod moderation;
#[cfg(test)]
mod tests;

use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};
use sqlx::migrate::Migrator;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, PgConnection, PgPool};
use tokio::time::timeout;

use super::SaveError;
use lease::Lease;

static MIGRATOR: Migrator = sqlx::migrate!();

const CONNECTIONS: u32 = 10;
/// 서버를 켤 때 DB가 답하기를 기다리는 시간.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// 연결을 하나 얻기까지 기다리는 시간. DB가 꺼져 있으면 이만큼 뒤에 실패한다.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(2);
/// 접속 한 번에 두 번까지 묻는다. 모두 더해도 접속 제한 시간을 넘지 않아야 한다.
const QUERY_TIMEOUT: Duration = Duration::from_millis(2500);
const SAVE_TIMEOUT: Duration = Duration::from_secs(8);
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(60);
/// 사람이 손으로 잠가 둔 줄 하나 때문에 나머지 저장까지 늦어지지 않게 한다.
const LOCK_TIMEOUT: &str = "2s";
/// 갑자기 꺼진 서버가 마지막으로 보낸 저장은 새 서버가 뜬 뒤에 반영될 수도 있다.
/// 번호를 이만큼 건너뛰어 그보다 항상 크게 한다.
const SEQ_GAP: u64 = 1_000_000;

pub struct Postgres {
    pool: PgPool,
    lease: Lease,
}

impl Postgres {
    /// 이 DB를 혼자 쓰기로 하고, 표를 최신 구조로 바꾸고 연다.
    pub async fn open(options: &PgConnectOptions) -> Result<Self> {
        let options = options.clone().options([
            ("lock_timeout", LOCK_TIMEOUT),
            // 말없이 사라진 서버의 연결을 DB가 25초 안에 알아챈다. 그래야 새 서버가 뜰 수 있다.
            ("tcp_keepalives_idle", "10"),
            ("tcp_keepalives_interval", "5"),
            ("tcp_keepalives_count", "3"),
        ]);

        // 풀은 연결이 안 되는 이유를 숨기므로 처음 한 번은 직접 연결한다.
        let lease = Lease::take(options.clone()).await?;
        let mut conn = timeout(CONNECT_TIMEOUT, options.connect())
            .await
            .context("PostgreSQL이 답하지 않습니다")?
            .context("PostgreSQL에 연결하지 못했습니다")?;
        MIGRATOR
            .run(&mut conn)
            .await
            .context("DB 표를 최신 구조로 바꾸지 못했습니다")?;
        sqlx::Connection::close(conn).await?;

        let pool = PgPoolOptions::new()
            .max_connections(CONNECTIONS)
            .acquire_timeout(ACQUIRE_TIMEOUT)
            .connect_lazy_with(options.application_name("mdg-server"));
        Ok(Self { pool, lease })
    }

    pub async fn taken_over(&self) {
        self.lease.lost().await;
    }

    pub async fn close(&self) {
        self.pool.close().await;
        self.lease.release().await;
    }

    /// 연결 하나를 빌려 일을 시킨다.
    async fn run<T>(
        &self,
        limit: Duration,
        work: impl AsyncFnOnce(&mut PgConnection) -> sqlx::Result<T>,
    ) -> sqlx::Result<T> {
        let mut conn = self.pool.acquire().await?;
        let Ok(result) = timeout(limit, work(&mut conn)).await else {
            // 상대가 말없이 사라진 연결을 돌려놓으면 다음 사람도 같은 일을 겪는다.
            conn.close_on_drop();
            return Err(timed_out());
        };
        result
    }
}

fn timed_out() -> sqlx::Error {
    std::io::Error::from(std::io::ErrorKind::TimedOut).into()
}

/// `extract(epoch FROM …)`으로 읽은 시각.
fn moment(epoch: f64) -> SystemTime {
    let since = Duration::try_from_secs_f64(epoch).unwrap_or_default();
    SystemTime::UNIX_EPOCH + since
}

impl From<sqlx::Error> for SaveError {
    /// 앞 두 글자가 오류의 종류다. <https://www.postgresql.org/docs/current/errcodes-appendix.html>
    fn from(error: sqlx::Error) -> Self {
        let code = error.as_database_error().and_then(|error| error.code());
        match code.as_deref().and_then(|code| code.get(..2)) {
            // 값의 범위나 형식이 틀림, 제약 조건 위반.
            Some("22" | "23") => Self::Rejected(error),
            // 교착, 잠긴 줄, 깨진 줄.
            Some("40" | "55" | "XX") => Self::Stuck(error),
            _ => Self::Unavailable(error),
        }
    }
}
