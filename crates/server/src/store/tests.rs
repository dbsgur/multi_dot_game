//! 같은 일을 두 저장소에 시켜 본다. 메모리 저장소로 확인한 화면과 테스트가 진짜와 달라지지 않게 한다.

use protocol::{ItemStack, look};
use sqlx::{AssertSqlSafe, Executor};
use world::{Boons, Focus, Look, Pos};

use super::*;
use crate::test_database::Database;

struct Fixture {
    store: Store,
    db: Option<Database>,
}

impl Fixture {
    async fn memory() -> Self {
        let store = Store::open(&StoreConfig::Memory).await.unwrap();
        Self { store, db: None }
    }

    async fn postgres() -> Self {
        let db = Database::new().await;
        let config = StoreConfig::Postgres(Box::new(db.options()));
        let store = Store::open(&config).await.unwrap();
        Self {
            store,
            db: Some(db),
        }
    }

    /// 시간이 `by`만큼 지난 것처럼 만든다.
    async fn pass(&self, by: Duration) {
        if let Store::Memory(store) = &self.store {
            store.pass(by);
        }
        if let Some(db) = &self.db {
            let by = format!("interval '{} seconds'", by.as_secs());
            let sql = format!(
                "UPDATE characters SET last_seen_at = last_seen_at - {by},
                     banned_until = banned_until - {by}, muted_until = muted_until - {by};
                 UPDATE reports SET created_at = created_at - {by};"
            );
            db.connect()
                .await
                .execute(AssertSqlSafe(sql))
                .await
                .unwrap();
        }
    }

    /// 새 게스트. 토큰은 이름과 같다.
    async fn guest(&self, name: &str) -> CharacterId {
        let save = CharacterSave::new_guest(name.to_owned(), 1);
        let created = self.store.create(token(name), &save, None).await;
        assert_eq!(created.unwrap(), Created::Yes);
        self.store.find(token(name)).await.unwrap().unwrap()
    }

    /// 가입한 캐릭터. 토큰은 이름과 같고 비밀번호는 `password("a")`다.
    async fn member(&self, name: &str, id: &str) -> CharacterId {
        let save = CharacterSave {
            guest: false,
            ..CharacterSave::new_guest(name.to_owned(), 1)
        };
        let account = account(id);
        let created = self.store.create(token(name), &save, Some(&account)).await;
        assert_eq!(created.unwrap(), Created::Yes);
        self.store.find(token(name)).await.unwrap().unwrap()
    }

    /// 비밀번호가 `checked`인 것을 확인하고 로그인한다.
    async fn add_token(&self, id: CharacterId, checked: &str, name: &str) -> bool {
        let checked = password(checked);
        let added = self.store.add_token(id, &checked, token(name));
        added.await.unwrap()
    }

    async fn set_admin(&self, id: CharacterId, admin: bool) -> bool {
        let entry = entry("admin", None, "");
        self.store.set_admin(id, admin, &entry).await.unwrap()
    }

    async fn works(&self, token_name: &str) -> bool {
        self.store.find(token(token_name)).await.unwrap().is_some()
    }

    async fn log(&self) -> Vec<(String, String, Option<String>, Option<u32>, String)> {
        let lines = self.store.read_log(100).await.unwrap().into_iter();
        lines
            .map(|l| (l.actor, l.action, l.target, l.minutes, l.reason))
            .collect()
    }
}

fn token(name: &str) -> TokenHash {
    TokenHash::of(name)
}

fn password(text: &str) -> PasswordHash {
    PasswordHash(format!("$argon2id${text}"))
}

fn account(id: &str) -> NewAccount {
    NewAccount {
        id: id.to_owned(),
        password: password("a"),
    }
}

fn entry(action: &'static str, minutes: Option<u32>, reason: &str) -> LogEntry {
    LogEntry {
        actor: "운영".to_owned(),
        action,
        target: Some("나그네".to_owned()),
        minutes,
        reason: reason.to_owned(),
    }
}

/// 모든 값이 기본값과 다르다. 이름과 자격은 저장되지 않아야 하므로 엉뚱한 값을 넣는다.
fn played(character: CharacterId, seq: u64, level: u8) -> SaveRequest {
    let item = |uid, item, slot| ItemStack {
        uid,
        item,
        plus: 10,
        slot,
    };
    SaveRequest {
        character,
        seq,
        save: CharacterSave {
            name: "다른이름".to_owned(),
            guest: true,
            admin: true,
            level,
            exp: u32::MAX,
            hp: 0,
            mp: u16::MAX,
            pos: Some(Pos::new(0, 255)),
            dir: 3,
            gold: u32::MAX,
            hp_potion: 0,
            mp_potion: u8::MAX,
            items: vec![item(1, 7, 1), item(u32::MAX, 66, 0), item(3, 60, 3)],
            next_uid: u32::MAX,
            focus: Focus {
                counts: [6, 0, 1, 2, 3, 4, 5, 0, 1],
                band: 511,
            },
            blocked: vec!["철수".to_owned(), "\"따옴표\"".to_owned()],
            visited: 0b10111,
            look: Look::parse(look::RACE.put(2) | look::SEX.put(1)).unwrap(),
            boons: Boons {
                slots: 7,
                speed: 2,
                cooldowns: [0, 1, 2, 3, 4, 5, 6, 7, u8::MAX],
                powers: [0, 300, 2, 3, 4, 5, 6, 7, u16::MAX],
            },
        },
        since: Instant::now(),
    }
}

macro_rules! on_both_stores {
    ($($name:ident),* $(,)?) => {$(
        mod $name {
            #[tokio::test]
            async fn memory() {
                super::$name(super::Fixture::memory().await).await;
            }

            #[tokio::test]
            #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
            async fn postgres() {
                super::$name(super::Fixture::postgres().await).await;
            }
        }
    )*};
}

mod accounts;
mod characters;
mod moderation;
