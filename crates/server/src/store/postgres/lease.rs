//! DB 하나를 서버 하나만 쓰게 한다. 둘이 같은 캐릭터를 저장하면 서로의 것을 덮는다.

use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use sqlx::postgres::PgConnectOptions;
use sqlx::{ConnectOptions, Connection, PgConnection};
use tokio::sync::Mutex;
use tokio::time::{sleep, timeout};

use super::{CONNECT_TIMEOUT, QUERY_TIMEOUT, timed_out};

/// advisory lock의 번호. DB마다 따로 센다.
const KEY: i64 = 0x006d_6467;
/// 방금 끝난 서버의 연결이 정리될 때까지 기다리는 시간.
const TAKE_TIMEOUT: Duration = Duration::from_secs(5);
const RETRY_EVERY: Duration = Duration::from_millis(200);
const CHECK_EVERY: Duration = Duration::from_secs(5);

/// 잠금은 연결에 붙어 있어서, 이 연결이 살아 있는 동안만 이어진다.
pub struct Lease {
    /// 이름에 서버마다 다른 값을 넣어 둔다. 내 옛 연결과 다른 서버를 구분하는 데 쓴다.
    options: PgConnectOptions,
    name: String,
    /// 끊겨서 다시 잠그기 전이면 `None`.
    conn: Mutex<Option<PgConnection>>,
}

impl Lease {
    pub async fn take(options: PgConnectOptions) -> Result<Self> {
        let name = format!("mdg-lease-{:016x}", getrandom::u64()?);
        let options = options.application_name(&name);
        let mut conn = timeout(CONNECT_TIMEOUT, options.connect())
            .await
            .context("PostgreSQL이 답하지 않습니다")?
            .context("PostgreSQL에 연결하지 못했습니다")?;
        let started = Instant::now();
        while !try_lock(&mut conn).await? {
            if started.elapsed() > TAKE_TIMEOUT {
                bail!(
                    "다른 서버가 이 DB를 쓰고 있습니다. 그 서버를 먼저 끄세요. \
                     갑자기 꺼진 서버라면 30초 뒤에 다시 켜면 됩니다"
                );
            }
            sleep(RETRY_EVERY).await;
        }
        Ok(Self {
            options,
            name,
            conn: Mutex::new(Some(conn)),
        })
    }

    /// 연결이 끊기면 다시 잠그고, 그사이 다른 서버가 잠갔으면 돌아온다.
    pub async fn lost(&self) {
        loop {
            sleep(CHECK_EVERY).await;
            let mut held = self.conn.lock().await;
            if let Some(conn) = held.as_mut()
                && matches!(timeout(QUERY_TIMEOUT, conn.ping()).await, Ok(Ok(())))
            {
                continue;
            }
            *held = None;
            match timeout(CONNECT_TIMEOUT, self.retake()).await {
                Ok(Ok(Retaken::Yes(conn))) => {
                    tracing::info!("끊긴 DB 잠금을 다시 얻었습니다");
                    *held = Some(conn);
                }
                Ok(Ok(Retaken::Later)) => {}
                Ok(Ok(Retaken::TakenOver)) => return,
                Ok(Err(error)) => tracing::warn!(%error, "DB 잠금이 끊겨 다시 얻는 중입니다"),
                Err(_) => tracing::warn!(error = %timed_out(), "DB 잠금이 끊겨 다시 얻는 중입니다"),
            }
        }
    }

    async fn retake(&self) -> sqlx::Result<Retaken> {
        let mut conn = self.options.connect().await?;
        if try_lock(&mut conn).await? {
            return Ok(Retaken::Yes(conn));
        }
        let holder: Option<(i32, Option<String>)> = sqlx::query_as(
            "SELECT a.pid, a.application_name
             FROM pg_locks AS l JOIN pg_stat_activity AS a USING (pid)
             WHERE l.locktype = 'advisory' AND l.granted AND a.datname = current_database()
                 AND l.classid = 0 AND l.objid::bigint = $1 AND l.objsubid = 1",
        )
        .bind(KEY)
        .fetch_optional(&mut conn)
        .await?;
        match holder {
            // 확인하는 사이에 풀렸다.
            None => Ok(Retaken::Later),
            // 네트워크가 끊긴 것을 DB가 아직 모르는 내 옛 연결이다.
            Some((pid, Some(name))) if name == self.name => {
                sqlx::query("SELECT pg_terminate_backend($1)")
                    .bind(pid)
                    .execute(&mut conn)
                    .await?;
                Ok(Retaken::Later)
            }
            Some(_) => Ok(Retaken::TakenOver),
        }
    }

    pub async fn release(&self) {
        if let Some(conn) = self.conn.lock().await.take() {
            _ = timeout(QUERY_TIMEOUT, conn.close()).await;
        }
    }
}

enum Retaken {
    Yes(PgConnection),
    Later,
    TakenOver,
}

async fn try_lock(conn: &mut PgConnection) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT pg_try_advisory_lock($1)")
        .bind(KEY)
        .fetch_one(conn)
        .await
}
