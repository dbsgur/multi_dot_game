use protocol::ItemStack;
use serde::de::DeserializeOwned;
use sqlx::{Connection, FromRow};
use world::{Boons, CharacterSave, Focus, Look, Pos};

use super::{CLEANUP_TIMEOUT, Postgres, QUERY_TIMEOUT, SAVE_TIMEOUT, SEQ_GAP};
use crate::store::{
    CharacterId, Created, GUEST_LIFE, NewAccount, Penalty, SaveError, SaveRequest, Standing,
    TokenHash, UNUSED_GUEST_LIFE,
};

#[derive(FromRow)]
struct Row {
    name: String,
    #[sqlx(try_from = "i16")]
    level: u8,
    #[sqlx(try_from = "i64")]
    exp: u32,
    #[sqlx(try_from = "i32")]
    hp: u32,
    #[sqlx(try_from = "i32")]
    mp: u16,
    x: Option<i16>,
    y: Option<i16>,
    #[sqlx(try_from = "i16")]
    dir: u8,
    #[sqlx(try_from = "i64")]
    gold: u32,
    #[sqlx(try_from = "i16")]
    hp_potion: u8,
    #[sqlx(try_from = "i16")]
    mp_potion: u8,
    items: String,
    #[sqlx(try_from = "i64")]
    next_uid: u32,
    focus: String,
    #[sqlx(try_from = "i16")]
    focus_band: u16,
    blocked: String,
    boons: String,
    #[sqlx(try_from = "i16")]
    visited: u8,
    #[sqlx(try_from = "i32")]
    look: u32,
    #[sqlx(flatten)]
    standing: StandingRow,
}

#[derive(FromRow)]
pub(super) struct StandingRow {
    guest: bool,
    admin: bool,
    ban_left: Option<f64>,
    ban_reason: String,
    mute_left: Option<f64>,
    mute_reason: String,
}

/// 남은 시간. 지난 것은 풀린 것이다.
pub(super) fn penalty(left: Option<f64>, reason: String) -> Option<Penalty> {
    let left = std::time::Duration::try_from_secs_f64(left?).ok()?;
    (!left.is_zero()).then_some(Penalty { left, reason })
}

impl From<StandingRow> for Standing {
    fn from(row: StandingRow) -> Self {
        Self {
            guest: row.guest,
            admin: row.admin,
            ban: penalty(row.ban_left, row.ban_reason),
            mute: penalty(row.mute_left, row.mute_reason),
        }
    }
}

impl TryFrom<Row> for (CharacterSave, Standing) {
    type Error = sqlx::Error;

    fn try_from(row: Row) -> sqlx::Result<Self> {
        let items: Vec<(u32, u8, u16, u8)> = read_json(&row.items)?;
        let items = items.into_iter().map(|(uid, item, plus, slot)| ItemStack {
            uid,
            item,
            plus,
            slot,
        });
        let standing = Standing::from(row.standing);
        let save = CharacterSave {
            name: row.name,
            level: row.level,
            exp: row.exp,
            hp: row.hp,
            mp: row.mp,
            guest: standing.guest,
            admin: standing.admin,
            pos: row.x.zip(row.y).map(|(x, y)| Pos::new(x, y)),
            dir: row.dir,
            gold: row.gold,
            hp_potion: row.hp_potion,
            mp_potion: row.mp_potion,
            items: items.collect(),
            next_uid: row.next_uid,
            focus: Focus {
                counts: read_json(&row.focus)?,
                band: row.focus_band,
            },
            blocked: read_json(&row.blocked)?,
            boons: read_boons(&row.boons)?,
            visited: row.visited,
            // 고를 수 있는 것이 줄어 없어진 겉모습은 기본으로 돌아간다.
            look: Look::parse(row.look).unwrap_or_default(),
        };
        Ok((save, standing))
    }
}

fn read_json<T: DeserializeOwned>(text: &str) -> sqlx::Result<T> {
    serde_json::from_str(text).map_err(|error| sqlx::Error::Decode(error.into()))
}

fn items_json(save: &CharacterSave) -> String {
    let items = save.items.iter();
    let items: Vec<_> = items.map(|s| (s.uid, s.item, s.plus, s.slot)).collect();
    to_json(&items)
}

fn boons_json(boons: &Boons) -> String {
    to_json(&(boons.slots, boons.speed, boons.cooldowns, boons.powers))
}

fn read_boons(text: &str) -> sqlx::Result<Boons> {
    let (slots, speed, cooldowns, powers) = read_json(text)?;
    Ok(Boons {
        slots,
        speed,
        cooldowns,
        powers,
    })
}

/// jsonb는 `\0`이 든 글을 받지 않는다. 그런 이름 하나 때문에 캐릭터 전체가 저장되지 않으면 안 된다.
fn blocked_json(save: &CharacterSave) -> String {
    let names = save.blocked.iter().filter(|name| !name.contains('\0'));
    to_json(&names.collect::<Vec<_>>())
}

fn to_json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).expect("numbers and strings always serialize")
}

impl Postgres {
    pub async fn seq_base(&self) -> sqlx::Result<u64> {
        let query = sqlx::query_scalar("SELECT coalesce(max(save_seq), 0) FROM characters");
        let last: i64 = self
            .run(QUERY_TIMEOUT, async |conn| query.fetch_one(conn).await)
            .await?;
        Ok(last.cast_unsigned() + SEQ_GAP)
    }

    /// 캐릭터, 계정, 토큰을 함께 만들어 일부만 남는 일이 없다.
    pub async fn create(
        &self,
        token: TokenHash,
        save: &CharacterSave,
        account: Option<&NewAccount>,
    ) -> sqlx::Result<Created> {
        let character = sqlx::query_scalar(
            "INSERT INTO characters (name, level, exp, hp, mp, x, y, dir, guest, admin, gold,
                 hp_potion, mp_potion, items, next_uid, focus, focus_band, blocked, boons, visited,
                 look)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11,
                 $12, $13, $14::jsonb, $15, $16::jsonb, $17, $18::jsonb, $19::jsonb, $20, $21)
             ON CONFLICT (lower(name)) DO NOTHING
             RETURNING id",
        )
        .bind(&save.name)
        .bind(i16::from(save.level))
        .bind(i64::from(save.exp))
        .bind(save.hp.cast_signed())
        .bind(i32::from(save.mp))
        .bind(save.pos.map(|pos| pos.x))
        .bind(save.pos.map(|pos| pos.y))
        .bind(i16::from(save.dir))
        .bind(save.guest)
        .bind(save.admin)
        .bind(i64::from(save.gold))
        .bind(i16::from(save.hp_potion))
        .bind(i16::from(save.mp_potion))
        .bind(items_json(save))
        .bind(i64::from(save.next_uid))
        .bind(to_json(&save.focus.counts))
        .bind(save.focus.band.cast_signed())
        .bind(blocked_json(save))
        .bind(boons_json(&save.boons))
        .bind(i16::from(save.visited))
        .bind(save.look.bits().cast_signed());

        self.run(QUERY_TIMEOUT, async |conn| {
            let mut tx = conn.begin().await?;
            let id: Option<CharacterId> = character.fetch_optional(&mut *tx).await?;
            let Some(id) = id else {
                tx.rollback().await?;
                return Ok(Created::NameTaken);
            };
            if let Some(account) = account
                && !Self::add_account(&mut tx, id, account).await?
            {
                tx.rollback().await?;
                return Ok(Created::IdTaken);
            }
            Self::insert_token(&mut tx, id, token).await?;
            tx.commit().await?;
            Ok(Created::Yes)
        })
        .await
    }

    pub async fn find(&self, token: TokenHash) -> sqlx::Result<Option<CharacterId>> {
        let query =
            sqlx::query_scalar("SELECT character_id FROM tokens WHERE hash = $1").bind(token.0);
        self.run(QUERY_TIMEOUT, async |conn| query.fetch_optional(conn).await)
            .await
    }

    /// 읽으면서 마지막 접속 시각을 함께 바꾼다. 그래서 오래된 게스트를 지우는 작업과 겹치면
    /// 먼저 지워져 `None`이 되거나, 지우는 쪽이 새 시각을 보고 남겨 둔다.
    pub async fn load(&self, token: TokenHash) -> sqlx::Result<Option<(CharacterSave, Standing)>> {
        let query = sqlx::query_as(
            "UPDATE characters AS c SET last_seen_at = now()
             FROM tokens AS t WHERE t.hash = $1 AND c.id = t.character_id
             RETURNING name, level, exp, hp, mp, x, y, dir, gold, hp_potion, mp_potion,
                 items::text AS items, next_uid, focus::text AS focus, focus_band,
                 blocked::text AS blocked, boons::text AS boons, visited, look, guest, admin,
                 extract(epoch FROM banned_until - now())::float8 AS ban_left, ban_reason,
                 extract(epoch FROM muted_until - now())::float8 AS mute_left, mute_reason",
        )
        .bind(token.0);
        let row: Option<Row> = self
            .run(QUERY_TIMEOUT, async |conn| query.fetch_optional(conn).await)
            .await?;
        row.map(TryFrom::try_from).transpose()
    }

    pub async fn standing(&self, token: TokenHash) -> sqlx::Result<Option<Standing>> {
        let query = sqlx::query_as(
            "SELECT guest, admin,
                 extract(epoch FROM banned_until - now())::float8 AS ban_left, ban_reason,
                 extract(epoch FROM muted_until - now())::float8 AS mute_left, mute_reason
             FROM tokens AS t JOIN characters AS c ON c.id = t.character_id
             WHERE t.hash = $1",
        )
        .bind(token.0);
        let row: Option<StandingRow> = self
            .run(QUERY_TIMEOUT, async |conn| query.fetch_optional(conn).await)
            .await?;
        Ok(row.map(Standing::from))
    }

    /// 게임이 바꾸는 값만 쓴다. 나머지를 함께 쓰면 접속 중에 가입하거나 받은 운영자 권한이
    /// 다음 저장 때 사라진다.
    pub async fn save(&self, batch: &[&SaveRequest]) -> Result<(), SaveError> {
        fn column<T>(batch: &[&SaveRequest], value: impl Fn(&SaveRequest) -> T) -> Vec<T> {
            batch.iter().map(|request| value(request)).collect()
        }

        let query = sqlx::query(
            "UPDATE characters AS c
             SET level = s.level, exp = s.exp, hp = s.hp, mp = s.mp, x = s.x, y = s.y, dir = s.dir,
                 gold = s.gold, hp_potion = s.hp_potion, mp_potion = s.mp_potion,
                 items = s.items::jsonb, next_uid = s.next_uid, focus = s.focus::jsonb,
                 focus_band = s.focus_band, blocked = s.blocked::jsonb, boons = s.boons::jsonb,
                 visited = s.visited, look = s.look, last_seen_at = now(), save_seq = s.seq
             FROM unnest($1::bigint[], $2::bigint[], $3::smallint[], $4::bigint[], $5::integer[],
                         $6::integer[], $7::smallint[], $8::smallint[], $9::smallint[],
                         $10::bigint[], $11::smallint[], $12::smallint[], $13::text[],
                         $14::bigint[], $15::text[], $16::smallint[], $17::text[], $18::text[],
                         $19::smallint[], $20::integer[])
                 AS s (id, seq, level, exp, hp, mp, x, y, dir, gold, hp_potion, mp_potion, items,
                       next_uid, focus, focus_band, blocked, boons, visited, look)
             WHERE c.id = s.id AND c.save_seq < s.seq",
        )
        .bind(column(batch, |r| r.character))
        .bind(column(batch, |r| r.seq.cast_signed()))
        .bind(column(batch, |r| i16::from(r.save.level)))
        .bind(column(batch, |r| i64::from(r.save.exp)))
        .bind(column(batch, |r| r.save.hp.cast_signed()))
        .bind(column(batch, |r| i32::from(r.save.mp)))
        .bind(column(batch, |r| r.save.pos.map(|pos| pos.x)))
        .bind(column(batch, |r| r.save.pos.map(|pos| pos.y)))
        .bind(column(batch, |r| i16::from(r.save.dir)))
        .bind(column(batch, |r| i64::from(r.save.gold)))
        .bind(column(batch, |r| i16::from(r.save.hp_potion)))
        .bind(column(batch, |r| i16::from(r.save.mp_potion)))
        .bind(column(batch, |r| items_json(&r.save)))
        .bind(column(batch, |r| i64::from(r.save.next_uid)))
        .bind(column(batch, |r| to_json(&r.save.focus.counts)))
        .bind(column(batch, |r| r.save.focus.band.cast_signed()))
        .bind(column(batch, |r| blocked_json(&r.save)))
        .bind(column(batch, |r| boons_json(&r.save.boons)))
        .bind(column(batch, |r| i16::from(r.save.visited)))
        .bind(column(batch, |r| r.save.look.bits().cast_signed()));
        self.run(SAVE_TIMEOUT, async |conn| query.execute(conn).await)
            .await?;
        Ok(())
    }

    /// 갓 환생한 사람도 1레벨에 경험치가 없다. 은혜가 있으면 해 본 게스트다.
    pub async fn delete_stale_guests(&self, keep: &[CharacterId]) -> sqlx::Result<u64> {
        let query = sqlx::query(
            "DELETE FROM characters
             WHERE guest AND id <> ALL ($1)
                 AND last_seen_at < now() - make_interval(secs =>
                     CASE WHEN level = 1 AND exp = 0 AND boons = $4::jsonb THEN $2 ELSE $3 END)",
        )
        .bind(keep)
        .bind(UNUSED_GUEST_LIFE.as_secs_f64())
        .bind(GUEST_LIFE.as_secs_f64())
        .bind(boons_json(&Boons::default()));
        let deleted = self
            .run(CLEANUP_TIMEOUT, async |conn| query.execute(conn).await)
            .await?;
        Ok(deleted.rows_affected())
    }
}
