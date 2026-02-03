use sqlx::FromRow;

use super::characters::StandingRow;
use super::{Postgres, QUERY_TIMEOUT, moment};
use crate::store::{
    CharacterId, DAY, HOUR, LogEntry, LogLine, NewReport, PasswordHash, PenaltyKind, Profile,
    REPORTS_PER_HOUR, Report, Reported,
};

#[derive(FromRow)]
struct ProfileRow {
    name: String,
    #[sqlx(try_from = "i16")]
    level: u8,
    #[sqlx(try_from = "i64")]
    exp: u32,
    #[sqlx(try_from = "i64")]
    gold: u32,
    account: Option<String>,
    #[sqlx(flatten)]
    standing: StandingRow,
    created_at: f64,
    last_seen_at: f64,
}

#[derive(FromRow)]
struct ReportRow {
    id: i64,
    at: f64,
    reporter: String,
    target: String,
    #[sqlx(try_from = "i16")]
    reason: u8,
    text: String,
    lines: Vec<String>,
    total: i64,
}

#[derive(FromRow)]
struct LogRow {
    at: f64,
    actor: String,
    action: String,
    target: Option<String>,
    minutes: Option<i32>,
    reason: String,
}

impl Postgres {
    pub async fn find_name(&self, name: &str) -> sqlx::Result<Option<(CharacterId, String)>> {
        let query = sqlx::query_as(
            r#"SELECT id, name FROM characters WHERE lower(name) COLLATE "C" = lower($1)"#,
        )
        .bind(name);
        self.run(QUERY_TIMEOUT, async |conn| query.fetch_optional(conn).await)
            .await
    }

    pub async fn profile(&self, character: CharacterId) -> sqlx::Result<Option<Profile>> {
        let query = sqlx::query_as(
            "SELECT c.name, c.level, c.exp, c.gold, a.id AS account, c.guest, c.admin,
                 extract(epoch FROM c.banned_until - now())::float8 AS ban_left, c.ban_reason,
                 extract(epoch FROM c.muted_until - now())::float8 AS mute_left, c.mute_reason,
                 extract(epoch FROM c.created_at)::float8 AS created_at,
                 extract(epoch FROM c.last_seen_at)::float8 AS last_seen_at
             FROM characters AS c LEFT JOIN accounts AS a ON a.character_id = c.id
             WHERE c.id = $1",
        )
        .bind(character);
        let row: Option<ProfileRow> = self
            .run(QUERY_TIMEOUT, async |conn| query.fetch_optional(conn).await)
            .await?;
        Ok(row.map(|row| Profile {
            name: row.name,
            level: row.level,
            exp: row.exp,
            gold: row.gold,
            account: row.account,
            standing: row.standing.into(),
            created_at: moment(row.created_at),
            last_seen_at: moment(row.last_seen_at),
        }))
    }

    /// 한 일과 기록을 한 문장으로 적어 한쪽만 남는 일이 없다. 아래의 것들도 같다.
    pub async fn punish(
        &self,
        kind: PenaltyKind,
        character: CharacterId,
        entry: &LogEntry,
    ) -> sqlx::Result<bool> {
        let sql = match kind {
            PenaltyKind::Ban => {
                "WITH done AS (
                     UPDATE characters SET ban_reason = $5,
                         banned_until = CASE WHEN $4 > 0 THEN now() + make_interval(mins => $4) END
                     WHERE id = $6 RETURNING id
                 )
                 INSERT INTO admin_log (actor, action, target, minutes, reason)
                 SELECT $1, $2, $3, $4, $5 FROM done"
            }
            PenaltyKind::Mute => {
                "WITH done AS (
                     UPDATE characters SET mute_reason = $5,
                         muted_until = CASE WHEN $4 > 0 THEN now() + make_interval(mins => $4) END
                     WHERE id = $6 RETURNING id
                 )
                 INSERT INTO admin_log (actor, action, target, minutes, reason)
                 SELECT $1, $2, $3, $4, $5 FROM done"
            }
        };
        let query = bind_entry(sql, entry).bind(character);
        self.happened(query).await
    }

    pub async fn set_admin(
        &self,
        character: CharacterId,
        admin: bool,
        entry: &LogEntry,
    ) -> sqlx::Result<bool> {
        let sql = "WITH done AS (
                       UPDATE characters SET admin = $7 WHERE id = $6 RETURNING id
                   )
                   INSERT INTO admin_log (actor, action, target, minutes, reason)
                   SELECT $1, $2, $3, $4, $5 FROM done";
        self.happened(bind_entry(sql, entry).bind(character).bind(admin))
            .await
    }

    pub async fn reset_password(
        &self,
        character: CharacterId,
        password: &PasswordHash,
        entry: &LogEntry,
    ) -> sqlx::Result<bool> {
        let sql = "WITH done AS (
                       UPDATE accounts SET password_hash = $7 WHERE character_id = $6
                       RETURNING character_id
                   ), dropped AS (
                       DELETE FROM tokens WHERE character_id IN (SELECT character_id FROM done)
                   )
                   INSERT INTO admin_log (actor, action, target, minutes, reason)
                   SELECT $1, $2, $3, $4, $5 FROM done";
        self.happened(bind_entry(sql, entry).bind(character).bind(&password.0))
            .await
    }

    pub async fn report(&self, report: &NewReport) -> sqlx::Result<Reported> {
        let check = sqlx::query_as(
            r#"SELECT c.id, c.name,
                   EXISTS (SELECT FROM reports WHERE reporter_id = $2 AND target_id = c.id
                       AND created_at > now() - make_interval(secs => $3)),
                   (SELECT count(*) FROM reports WHERE reporter_id = $2
                       AND created_at > now() - make_interval(secs => $4))
               FROM characters AS c WHERE lower(c.name) COLLATE "C" = lower($1)"#,
        )
        .bind(&report.target)
        .bind(report.reporter)
        .bind(DAY.as_secs_f64())
        .bind(HOUR.as_secs_f64());
        let target: Option<(CharacterId, String, bool, i64)> = self
            .run(QUERY_TIMEOUT, async |conn| check.fetch_optional(conn).await)
            .await?;
        let Some((target, name, again, recent)) = target else {
            return Ok(Reported::NoSuchName);
        };
        if target == report.reporter {
            return Ok(Reported::Myself);
        }
        if again {
            return Ok(Reported::Again);
        }
        if recent >= REPORTS_PER_HOUR as i64 {
            return Ok(Reported::TooMany);
        }

        let file = sqlx::query(
            "INSERT INTO reports (reporter_id, reporter, target_id, target, reason, text, lines)
             SELECT id, name, $2, $3, $4, $5, $6 FROM characters WHERE id = $1",
        )
        .bind(report.reporter)
        .bind(target)
        .bind(name)
        .bind(i16::from(report.reason))
        .bind(&report.text)
        .bind(&report.lines);
        self.run(QUERY_TIMEOUT, async |conn| file.execute(conn).await)
            .await?;
        Ok(Reported::Yes)
    }

    pub async fn open_reports(&self, limit: u16) -> sqlx::Result<(u64, Vec<Report>)> {
        let query = sqlx::query_as(
            "SELECT id, extract(epoch FROM created_at)::float8 AS at, reporter, target, reason,
                 text, lines, count(*) OVER () AS total
             FROM reports WHERE closed_at IS NULL ORDER BY id LIMIT $1",
        )
        .bind(i64::from(limit));
        let rows: Vec<ReportRow> = self
            .run(QUERY_TIMEOUT, async |conn| query.fetch_all(conn).await)
            .await?;
        let total = rows.first().map_or(0, |row| row.total.cast_unsigned());
        let reports = rows.into_iter().map(|row| Report {
            id: row.id,
            at: moment(row.at),
            reporter: row.reporter,
            target: row.target,
            reason: row.reason,
            text: row.text,
            lines: row.lines,
        });
        Ok((total, reports.collect()))
    }

    pub async fn close_report(&self, id: i64, actor: &str) -> sqlx::Result<bool> {
        // 대상의 이름은 닫으면서 읽는다.
        let entry = LogEntry::report_closed(id, actor, None);
        let sql = "WITH done AS (
                       UPDATE reports SET closed_at = now() WHERE id = $6 AND closed_at IS NULL
                       RETURNING target
                   )
                   INSERT INTO admin_log (actor, action, target, minutes, reason)
                   SELECT $1, $2, coalesce($3, done.target), $4, $5 FROM done";
        self.happened(bind_entry(sql, &entry).bind(id)).await
    }

    pub async fn write_log(&self, entry: &LogEntry) -> sqlx::Result<()> {
        let sql = "INSERT INTO admin_log (actor, action, target, minutes, reason)
                   VALUES ($1, $2, $3, $4, $5)";
        self.happened(bind_entry(sql, entry)).await?;
        Ok(())
    }

    pub async fn read_log(&self, limit: u16) -> sqlx::Result<Vec<LogLine>> {
        let query = sqlx::query_as(
            "SELECT extract(epoch FROM created_at)::float8 AS at, actor, action, target, minutes,
                 reason
             FROM admin_log ORDER BY id DESC LIMIT $1",
        )
        .bind(i64::from(limit));
        let rows: Vec<LogRow> = self
            .run(QUERY_TIMEOUT, async |conn| query.fetch_all(conn).await)
            .await?;
        let lines = rows.into_iter().map(|row| LogLine {
            at: moment(row.at),
            actor: row.actor,
            action: row.action,
            target: row.target,
            minutes: row.minutes.map(i32::cast_unsigned),
            reason: row.reason,
        });
        Ok(lines.collect())
    }

    /// 기록이 한 줄 남았으면 일어난 일이다.
    async fn happened(&self, query: Query<'_>) -> sqlx::Result<bool> {
        let logged = self
            .run(QUERY_TIMEOUT, async |conn| query.execute(conn).await)
            .await?;
        Ok(logged.rows_affected() == 1)
    }
}

type Query<'q> = sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments>;

/// `$1`~`$5`에 기록할 값을 넣는다.
fn bind_entry<'q>(sql: &'static str, entry: &'q LogEntry) -> Query<'q> {
    sqlx::query(sql)
        .bind(&entry.actor)
        .bind(entry.action)
        .bind(&entry.target)
        .bind(entry.minutes.map(u32::cast_signed))
        .bind(&entry.reason)
}
