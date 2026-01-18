use std::time::Duration;

use anyhow::{Context, Result};
use sqlx::migrate::Migrator;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Connection, FromRow, PgConnection, PgPool};
use tokio::time::timeout;
use world::{CharacterSave, Pos};

use super::{CharacterId, Created, SaveError, SaveRequest, TokenHash};

static MIGRATOR: Migrator = sqlx::migrate!();

const CONNECTIONS: u32 = 10;
/// 서버를 켤 때 DB가 답하기를 기다리는 시간.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// 연결을 하나 얻기까지 기다리는 시간. DB가 꺼져 있으면 이만큼 뒤에 실패한다.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(2);
/// 로그인 한 번에 두 번까지 묻는다. 모두 더해도 로그인 제한 시간을 넘지 않아야 한다.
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
}

#[derive(FromRow)]
struct Row {
    name: String,
    #[sqlx(try_from = "i16")]
    job: u8,
    #[sqlx(try_from = "i16")]
    level: u8,
    #[sqlx(try_from = "i64")]
    exp: u32,
    #[sqlx(try_from = "i32")]
    hp: u16,
    #[sqlx(try_from = "i32")]
    mp: u16,
    guest: bool,
    admin: bool,
    x: Option<i16>,
    y: Option<i16>,
    #[sqlx(try_from = "i16")]
    dir: u8,
}

impl Postgres {
    /// 표를 최신 구조로 바꾸고 연다.
    pub async fn open(options: &PgConnectOptions) -> Result<Self> {
        let options = options
            .clone()
            .application_name("mdg-server")
            .options([("lock_timeout", LOCK_TIMEOUT)]);

        // 풀은 연결이 안 되는 이유를 숨기므로 처음 한 번은 직접 연결한다.
        let mut conn = timeout(CONNECT_TIMEOUT, options.connect())
            .await
            .context("PostgreSQL이 답하지 않습니다")?
            .context("PostgreSQL에 연결하지 못했습니다")?;
        MIGRATOR
            .run(&mut conn)
            .await
            .context("DB 표를 최신 구조로 바꾸지 못했습니다")?;
        conn.close().await?;

        let pool = PgPoolOptions::new()
            .max_connections(CONNECTIONS)
            .acquire_timeout(ACQUIRE_TIMEOUT)
            .connect_lazy_with(options);
        Ok(Self { pool })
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
            return Err(std::io::Error::from(std::io::ErrorKind::TimedOut).into());
        };
        result
    }

    pub async fn seq_base(&self) -> sqlx::Result<u64> {
        let query = sqlx::query_scalar("SELECT coalesce(max(save_seq), 0) FROM characters");
        let last: i64 = self
            .run(QUERY_TIMEOUT, async |conn| query.fetch_one(conn).await)
            .await?;
        Ok(last.cast_unsigned() + SEQ_GAP)
    }

    /// 캐릭터와 토큰을 한 문장으로 만들어 한쪽만 남는 일이 없다.
    pub async fn create_guest(
        &self,
        token: TokenHash,
        save: &CharacterSave,
    ) -> sqlx::Result<Created> {
        let query = sqlx::query(
            "WITH created AS (
                 INSERT INTO characters (name, job, level, exp, hp, mp, x, y, dir, guest, admin)
                 VALUES ($2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
                 ON CONFLICT (lower(name)) DO NOTHING
                 RETURNING id
             )
             INSERT INTO tokens (hash, character_id) SELECT $1, id FROM created",
        )
        .bind(token.0)
        .bind(&save.name)
        .bind(i16::from(save.job))
        .bind(i16::from(save.level))
        .bind(i64::from(save.exp))
        .bind(i32::from(save.hp))
        .bind(i32::from(save.mp))
        .bind(save.pos.map(|pos| i16::from(pos.x)))
        .bind(save.pos.map(|pos| i16::from(pos.y)))
        .bind(i16::from(save.dir))
        .bind(save.guest)
        .bind(save.admin);
        let created = self
            .run(QUERY_TIMEOUT, async |conn| query.execute(conn).await)
            .await?;
        Ok(match created.rows_affected() {
            0 => Created::NameTaken,
            _ => Created::Yes,
        })
    }

    pub async fn find(&self, token: &TokenHash) -> sqlx::Result<Option<CharacterId>> {
        let query =
            sqlx::query_scalar("SELECT character_id FROM tokens WHERE hash = $1").bind(token.0);
        self.run(QUERY_TIMEOUT, async |conn| query.fetch_optional(conn).await)
            .await
    }

    /// 읽으면서 마지막 접속 시각을 함께 바꾼다. 그래서 오래된 게스트를 지우는 작업과 겹치면
    /// 먼저 지워져 `None`이 되거나, 지우는 쪽이 새 시각을 보고 남겨 둔다.
    pub async fn load(&self, id: CharacterId) -> sqlx::Result<Option<CharacterSave>> {
        let query = sqlx::query_as(
            "UPDATE characters SET last_seen_at = now() WHERE id = $1
             RETURNING name, job, level, exp, hp, mp, x, y, dir, guest, admin",
        )
        .bind(id);
        let row: Option<Row> = self
            .run(QUERY_TIMEOUT, async |conn| query.fetch_optional(conn).await)
            .await?;
        Ok(row.map(CharacterSave::from))
    }

    /// 게임이 바꾸는 값만 쓴다. 나머지를 함께 쓰면 접속 중에 DB에서 준 운영자 권한이
    /// 다음 저장 때 사라진다.
    pub async fn save(&self, batch: &[&SaveRequest]) -> Result<(), SaveError> {
        fn column<T>(batch: &[&SaveRequest], value: impl Fn(&SaveRequest) -> T) -> Vec<T> {
            batch.iter().map(|request| value(request)).collect()
        }

        let query = sqlx::query(
            "UPDATE characters AS c
             SET level = s.level, exp = s.exp, hp = s.hp, mp = s.mp, x = s.x, y = s.y, dir = s.dir,
                 last_seen_at = now(), save_seq = s.seq
             FROM unnest($1::bigint[], $2::bigint[], $3::smallint[], $4::bigint[], $5::integer[],
                         $6::integer[], $7::smallint[], $8::smallint[], $9::smallint[])
                 AS s (id, seq, level, exp, hp, mp, x, y, dir)
             WHERE c.id = s.id AND c.save_seq < s.seq",
        )
        .bind(column(batch, |r| r.character))
        .bind(column(batch, |r| r.seq.cast_signed()))
        .bind(column(batch, |r| i16::from(r.save.level)))
        .bind(column(batch, |r| i64::from(r.save.exp)))
        .bind(column(batch, |r| i32::from(r.save.hp)))
        .bind(column(batch, |r| i32::from(r.save.mp)))
        .bind(column(batch, |r| r.save.pos.map(|pos| i16::from(pos.x))))
        .bind(column(batch, |r| r.save.pos.map(|pos| i16::from(pos.y))))
        .bind(column(batch, |r| i16::from(r.save.dir)));
        self.run(SAVE_TIMEOUT, async |conn| query.execute(conn).await)
            .await?;
        Ok(())
    }

    pub async fn delete_stale_guests(&self, keep: &[CharacterId]) -> sqlx::Result<u64> {
        let query = sqlx::query(
            "DELETE FROM characters
             WHERE guest AND last_seen_at < now() - interval '30 days' AND id <> ALL ($1)",
        )
        .bind(keep);
        let deleted = self
            .run(CLEANUP_TIMEOUT, async |conn| query.execute(conn).await)
            .await?;
        Ok(deleted.rows_affected())
    }
}

impl From<Row> for CharacterSave {
    fn from(row: Row) -> Self {
        // 0~255라는 것은 표의 CHECK가 보장한다.
        let pos = row.x.zip(row.y).map(|(x, y)| Pos::new(x as u8, y as u8));
        Self {
            name: row.name,
            job: row.job,
            level: row.level,
            exp: row.exp,
            hp: row.hp,
            mp: row.mp,
            guest: row.guest,
            admin: row.admin,
            pos,
            dir: row.dir,
        }
    }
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Instant;

    use sqlx::{AssertSqlSafe, Executor};

    use super::*;
    use crate::test_database::Database;

    async fn open(db: &Database) -> Postgres {
        Postgres::open(&db.options()).await.unwrap()
    }

    async fn add(store: &Postgres, name: &str) -> CharacterId {
        let token = TokenHash::of(name);
        let guest = CharacterSave::new_guest(name.to_owned(), 0);
        assert_eq!(
            store.create_guest(token, &guest).await.unwrap(),
            Created::Yes
        );
        store.find(&token).await.unwrap().unwrap()
    }

    /// 이름은 저장되지 않으므로 비워 둔다.
    fn request(character: CharacterId, seq: u64, level: u8) -> SaveRequest {
        SaveRequest {
            character,
            seq,
            save: CharacterSave {
                level,
                exp: 1000 + u32::from(level),
                hp: 90,
                mp: 0,
                pos: Some(Pos::new(level, 255)),
                dir: 3,
                ..CharacterSave::new_guest(String::new(), 0)
            },
            since: Instant::now(),
        }
    }

    async fn set(conn: &mut PgConnection, id: CharacterId, assignment: &str) {
        let sql = format!("UPDATE characters SET {assignment} WHERE id = {id}");
        let result = conn.execute(AssertSqlSafe(sql)).await.unwrap();
        assert_eq!(result.rows_affected(), 1);
    }

    #[tokio::test]
    #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
    async fn characters_come_back_exactly_as_they_were_saved() {
        let db = Database::new().await;
        let store = open(&db).await;
        assert_eq!(store.seq_base().await.unwrap(), SEQ_GAP);
        let save = CharacterSave {
            exp: u32::MAX,
            admin: true,
            ..CharacterSave::new_guest("검객Aa1".to_owned(), 1)
        };
        let token = TokenHash::of("a");
        store.create_guest(token, &save).await.unwrap();
        let id = store.find(&token).await.unwrap().unwrap();
        assert_eq!(store.load(id).await.unwrap(), Some(save));

        store.save(&[&request(id, 7, 30)]).await.unwrap();
        // 다시 켜도 표를 건드리지 않고 이어서 쓴다.
        let store = open(&db).await;
        assert_eq!(store.seq_base().await.unwrap(), 7 + SEQ_GAP);
        let expected = CharacterSave {
            name: "검객Aa1".to_owned(),
            job: 1,
            admin: true,
            ..request(id, 7, 30).save
        };
        assert_eq!(store.load(id).await.unwrap(), Some(expected));
        assert_eq!(store.find(&TokenHash::of("b")).await.unwrap(), None);
        assert_eq!(store.load(id + 1).await.unwrap(), None);
    }

    #[tokio::test(flavor = "multi_thread")]
    #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
    async fn a_name_can_be_taken_only_once() {
        let db = Database::new().await;
        let store = Arc::new(open(&db).await);
        let attempts = (0..16).map(|i| {
            let name = if i % 2 == 0 { "Hero" } else { "hERO" };
            let save = CharacterSave::new_guest(name.to_owned(), 0);
            let store = Arc::clone(&store);
            tokio::spawn(async move {
                let token = TokenHash::of(&i.to_string());
                store.create_guest(token, &save).await.unwrap()
            })
        });
        let mut created = 0;
        for attempt in attempts.collect::<Vec<_>>() {
            created += u32::from(attempt.await.unwrap() == Created::Yes);
        }
        assert_eq!(created, 1);
        let count: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM characters), (SELECT count(*) FROM tokens)",
        )
        .fetch_one(&store.pool)
        .await
        .unwrap();
        assert_eq!(count, (1, 1), "이름을 못 얻은 토큰은 남지 않는다");
    }

    #[tokio::test]
    #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
    async fn a_thousand_characters_are_saved_at_once() {
        let db = Database::new().await;
        let store = open(&db).await;
        for i in 0..1000 {
            add(&store, &format!("봇{i}번")).await;
        }
        let ids: Vec<CharacterId> = sqlx::query_scalar("SELECT id FROM characters")
            .fetch_all(&store.pool)
            .await
            .unwrap();
        for round in 1..=5_u8 {
            let requests: Vec<_> = (1..)
                .zip(&ids)
                .map(|(i, &id)| request(id, u64::from(round) * 1000 + i, round))
                .collect();
            let started = Instant::now();
            store
                .save(&requests.iter().collect::<Vec<_>>())
                .await
                .unwrap();
            let took = started.elapsed();
            println!("1,000명 저장: {took:?}");
            assert!(took < Duration::from_secs(1), "{took:?}");
        }
        let saved: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM characters WHERE level = 5 AND exp = 1005 AND x = 5 AND y = 255",
        )
        .fetch_one(&store.pool)
        .await
        .unwrap();
        assert_eq!(saved, 1000);
    }

    #[tokio::test]
    #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
    async fn a_late_save_does_not_undo_a_newer_one() {
        let db = Database::new().await;
        let store = open(&db).await;
        let id = add(&store, "나그네").await;
        store.save(&[&request(id, 5, 9)]).await.unwrap();
        store.save(&[&request(id, 4, 8)]).await.unwrap();
        assert_eq!(store.load(id).await.unwrap().unwrap().level, 9);
    }

    #[tokio::test]
    #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
    async fn rights_given_in_the_database_survive_a_save() {
        let db = Database::new().await;
        let store = open(&db).await;
        let id = add(&store, "나그네").await;
        set(&mut db.connect().await, id, "admin = true, guest = false").await;
        store.save(&[&request(id, 1, 2)]).await.unwrap();
        let save = store.load(id).await.unwrap().unwrap();
        assert!(save.admin && !save.guest);
        assert_eq!(save.name, "나그네");
    }

    #[tokio::test]
    #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
    async fn a_failed_batch_saves_nobody_and_says_why() {
        let db = Database::new().await;
        let store = open(&db).await;
        let (a, b) = (add(&store, "하나").await, add(&store, "둘이").await);

        let batch = [request(a, 1, 5), request(b, 2, 31)];
        let result = store.save(&[&batch[0], &batch[1]]).await;
        assert!(matches!(result, Err(SaveError::Rejected(_))), "{result:?}");
        assert_eq!(store.load(a).await.unwrap().unwrap().level, 1);

        let mut other = db.connect().await;
        let mut held = other.begin().await.unwrap();
        set(&mut held, b, "level = level").await;
        let batch = [request(a, 3, 5), request(b, 4, 5)];
        let result = store.save(&[&batch[0], &batch[1]]).await;
        assert!(matches!(result, Err(SaveError::Stuck(_))), "{result:?}");
        assert_eq!(store.load(a).await.unwrap().unwrap().level, 1);

        held.execute("ALTER TABLE characters RENAME TO gone")
            .await
            .unwrap();
        held.commit().await.unwrap();
        let result = store.save(&[&batch[0]]).await;
        // 표가 없는 것은 캐릭터의 값과 상관없으므로 버리면 안 된다.
        assert!(
            matches!(result, Err(SaveError::Unavailable(_))),
            "{result:?}"
        );
    }

    #[tokio::test]
    #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
    async fn queries_that_never_return_do_not_use_up_the_connections() {
        let db = Database::new().await;
        let store = Arc::new(open(&db).await);
        let stuck = (0..CONNECTIONS).map(|_| {
            let store = Arc::clone(&store);
            tokio::spawn(async move {
                let sleep =
                    async |conn: &mut PgConnection| conn.execute("SELECT pg_sleep(60)").await;
                store.run(Duration::from_millis(300), sleep).await
            })
        });
        for query in stuck.collect::<Vec<_>>() {
            let result = query.await.unwrap();
            assert!(matches!(result, Err(sqlx::Error::Io(_))), "{result:?}");
        }
        assert_eq!(store.find(&TokenHash::of("a")).await.unwrap(), None);
    }

    #[tokio::test]
    #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
    async fn only_guests_unseen_for_30_days_are_deleted() {
        const OLD: &str = "last_seen_at = now() - interval '30 days 1 minute'";
        let db = Database::new().await;
        let store = open(&db).await;
        let mut conn = db.connect().await;
        let stale = add(&store, "오래됨").await;
        let recent = add(&store, "최근").await;
        let member = add(&store, "회원").await;
        let online = add(&store, "접속중").await;
        set(&mut conn, stale, OLD).await;
        let almost = "last_seen_at = now() - interval '29 days 23 hours'";
        set(&mut conn, recent, almost).await;
        set(&mut conn, member, &format!("guest = false, {OLD}")).await;
        set(&mut conn, online, OLD).await;

        assert_eq!(store.delete_stale_guests(&[online]).await.unwrap(), 1);
        assert_eq!(store.find(&TokenHash::of("오래됨")).await.unwrap(), None);
        let left: Vec<CharacterId> = sqlx::query_scalar("SELECT id FROM characters ORDER BY id")
            .fetch_all(&mut conn)
            .await
            .unwrap();
        assert_eq!(left, [recent, member, online]);
        // 지워진 이름은 다시 쓸 수 있다.
        add(&store, "오래됨").await;
    }

    #[tokio::test(flavor = "multi_thread")]
    #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
    async fn deleting_and_logging_in_at_once_never_lose_a_character_in_play() {
        const OLD: &str = "last_seen_at = now() - interval '31 days'";
        /// 상대가 잠금에 걸려 기다리게 될 만한 시간.
        const MOMENT: Duration = Duration::from_millis(300);
        let db = Database::new().await;
        let store = open(&db).await;
        let mut other = db.connect().await;
        let id = add(&store, "나그네").await;

        // 로그인이 먼저면, 지우는 쪽은 기다렸다가 새 접속 시각을 보고 남겨 둔다.
        set(&mut other, id, OLD).await;
        let mut login = other.begin().await.unwrap();
        set(&mut login, id, "last_seen_at = now()").await;
        let (deleted, ()) = tokio::join!(store.delete_stale_guests(&[]), async {
            tokio::time::sleep(MOMENT).await;
            login.commit().await.unwrap();
        });
        assert_eq!(deleted.unwrap(), 0);

        // 지우기가 먼저면, 로그인은 없는 캐릭터로 게임에 들어가지 않는다.
        let mut delete = other.begin().await.unwrap();
        delete.execute("DELETE FROM characters").await.unwrap();
        let (loaded, ()) = tokio::join!(store.load(id), async {
            tokio::time::sleep(MOMENT).await;
            delete.commit().await.unwrap();
        });
        assert_eq!(loaded.unwrap(), None);
    }
}
