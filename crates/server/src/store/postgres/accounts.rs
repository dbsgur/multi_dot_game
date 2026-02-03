use sqlx::{Connection, PgConnection};

use super::characters::penalty;
use super::{Postgres, QUERY_TIMEOUT};
use crate::store::{
    Account, CharacterId, MAX_TOKENS, NewAccount, Owner, PasswordHash, Registered, TokenHash,
};

impl Postgres {
    /// 이미 있는 아이디면 `false`.
    pub(super) async fn add_account(
        conn: &mut PgConnection,
        character: CharacterId,
        account: &NewAccount,
    ) -> sqlx::Result<bool> {
        let added = sqlx::query(
            "INSERT INTO accounts (id, character_id, password_hash) VALUES ($1, $2, $3)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(&account.id)
        .bind(character)
        .bind(&account.password.0)
        .execute(conn)
        .await?;
        Ok(added.rows_affected() == 1)
    }

    pub(super) async fn insert_token(
        conn: &mut PgConnection,
        character: CharacterId,
        token: TokenHash,
    ) -> sqlx::Result<()> {
        sqlx::query("INSERT INTO tokens (hash, character_id) VALUES ($1, $2)")
            .bind(token.0)
            .bind(character)
            .execute(conn)
            .await?;
        Ok(())
    }

    /// 있던 토큰을 모두 없애고 `token` 하나만 남긴다.
    async fn replace_tokens(
        conn: &mut PgConnection,
        character: CharacterId,
        token: TokenHash,
    ) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM tokens WHERE character_id = $1")
            .bind(character)
            .execute(&mut *conn)
            .await?;
        Self::insert_token(conn, character, token).await
    }

    pub async fn account(&self, id: &str) -> sqlx::Result<Option<Account>> {
        let query = sqlx::query_as(
            "SELECT c.id, c.name, a.password_hash,
                 extract(epoch FROM c.banned_until - now())::float8, c.ban_reason
             FROM accounts AS a JOIN characters AS c ON c.id = a.character_id
             WHERE a.id = $1",
        )
        .bind(id);
        let row: Option<(CharacterId, String, String, Option<f64>, String)> = self
            .run(QUERY_TIMEOUT, async |conn| query.fetch_optional(conn).await)
            .await?;
        Ok(
            row.map(|(character, name, password, left, reason)| Account {
                character,
                name,
                password: PasswordHash(password),
                ban: penalty(left, reason),
            }),
        )
    }

    pub async fn owner(&self, token: TokenHash) -> sqlx::Result<Option<Owner>> {
        let query = sqlx::query_as(
            "SELECT c.id, c.name, a.id, a.password_hash
             FROM tokens AS t JOIN characters AS c ON c.id = t.character_id
                 LEFT JOIN accounts AS a ON a.character_id = c.id
             WHERE t.hash = $1",
        )
        .bind(token.0);
        let row: Option<(CharacterId, String, Option<String>, Option<String>)> = self
            .run(QUERY_TIMEOUT, async |conn| query.fetch_optional(conn).await)
            .await?;
        Ok(row.map(|(character, name, id, password)| Owner {
            character,
            name,
            account: id.zip(password.map(PasswordHash)),
        }))
    }

    pub async fn register(
        &self,
        token: TokenHash,
        account: &NewAccount,
        new_token: TokenHash,
    ) -> sqlx::Result<Registered> {
        self.run(QUERY_TIMEOUT, async |conn| {
            let mut tx = conn.begin().await?;
            let guest: Option<CharacterId> = sqlx::query_scalar(
                "UPDATE characters AS c SET guest = false
                 FROM tokens AS t WHERE t.hash = $1 AND c.id = t.character_id AND c.guest
                 RETURNING c.id",
            )
            .bind(token.0)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(character) = guest else {
                tx.rollback().await?;
                return Ok(Registered::NotGuest);
            };
            if !Self::add_account(&mut tx, character, account).await? {
                tx.rollback().await?;
                return Ok(Registered::IdTaken);
            }
            Self::replace_tokens(&mut tx, character, new_token).await?;
            tx.commit().await?;
            Ok(Registered::Yes)
        })
        .await
    }

    pub async fn add_token(
        &self,
        character: CharacterId,
        checked: &PasswordHash,
        token: TokenHash,
    ) -> sqlx::Result<bool> {
        self.run(QUERY_TIMEOUT, async |conn| {
            let mut tx = conn.begin().await?;
            let added = sqlx::query(
                "INSERT INTO tokens (hash, character_id)
                 SELECT $1, character_id FROM accounts
                 WHERE character_id = $2 AND password_hash = $3",
            )
            .bind(token.0)
            .bind(character)
            .bind(&checked.0)
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "DELETE FROM tokens WHERE character_id = $1 AND seq NOT IN (
                     SELECT seq FROM tokens WHERE character_id = $1 ORDER BY seq DESC LIMIT $2)",
            )
            .bind(character)
            .bind(MAX_TOKENS as i64)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            Ok(added.rows_affected() == 1)
        })
        .await
    }

    pub async fn remove_token(&self, token: TokenHash) -> sqlx::Result<bool> {
        let query = sqlx::query("DELETE FROM tokens WHERE hash = $1").bind(token.0);
        let removed = self
            .run(QUERY_TIMEOUT, async |conn| query.execute(conn).await)
            .await?;
        Ok(removed.rows_affected() == 1)
    }

    pub async fn change_password(
        &self,
        character: CharacterId,
        checked: &PasswordHash,
        password: &PasswordHash,
        token: TokenHash,
    ) -> sqlx::Result<bool> {
        self.run(QUERY_TIMEOUT, async |conn| {
            let mut tx = conn.begin().await?;
            let changed = sqlx::query(
                "UPDATE accounts SET password_hash = $3
                 WHERE character_id = $1 AND password_hash = $2",
            )
            .bind(character)
            .bind(&checked.0)
            .bind(&password.0)
            .execute(&mut *tx)
            .await?;
            if changed.rows_affected() == 0 {
                tx.rollback().await?;
                return Ok(false);
            }
            Self::replace_tokens(&mut tx, character, token).await?;
            tx.commit().await?;
            Ok(true)
        })
        .await
    }

    /// 계정과 토큰은 캐릭터를 따라 지워진다.
    pub async fn withdraw(
        &self,
        character: CharacterId,
        checked: &PasswordHash,
    ) -> sqlx::Result<bool> {
        let query = sqlx::query(
            "DELETE FROM characters WHERE id = $1 AND EXISTS (
                 SELECT FROM accounts WHERE character_id = $1 AND password_hash = $2)",
        )
        .bind(character)
        .bind(&checked.0);
        let deleted = self
            .run(QUERY_TIMEOUT, async |conn| query.execute(conn).await)
            .await?;
        Ok(deleted.rows_affected() == 1)
    }
}
