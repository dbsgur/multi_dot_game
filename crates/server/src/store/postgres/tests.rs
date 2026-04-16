use std::sync::Arc;
use std::time::Instant;

use protocol::{ItemStack, look};
use sqlx::{AssertSqlSafe, Connection, Executor};
use world::{Boons, CharacterSave, Focus, Look};

use super::*;
use crate::store::{
    CharacterId, Created, NewAccount, PasswordHash, Registered, SaveRequest, TokenHash,
};
use crate::test_database::Database;

async fn open(db: &Database) -> Postgres {
    Postgres::open(&db.options()).await.unwrap()
}

async fn add(store: &Postgres, name: &str) -> CharacterId {
    let token = TokenHash::of(name);
    let guest = CharacterSave::new_guest(name.to_owned(), 1);
    let created = store.create(token, &guest, None).await.unwrap();
    assert_eq!(created, Created::Yes);
    store.find(token).await.unwrap().unwrap()
}

async fn level_of(store: &Postgres, name: &str) -> u8 {
    let loaded = store.load(TokenHash::of(name)).await.unwrap();
    loaded.unwrap().0.level
}

/// 가방이 가득 찬 캐릭터.
fn request(character: CharacterId, seq: u64, level: u8) -> SaveRequest {
    let items = (1..=34).map(|uid| ItemStack {
        uid,
        item: 1 + (uid % 66) as u8,
        plus: 10,
        slot: 0,
    });
    SaveRequest {
        character,
        seq,
        save: CharacterSave {
            level,
            items: items.collect(),
            blocked: vec!["여덟글자이름이다".to_owned(); 5],
            ..CharacterSave::new_guest(String::new(), 1)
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
async fn characters_from_before_weapons_get_one_that_suits_their_job() {
    let db = Database::new().await;
    let mut conn = db.connect().await;
    MIGRATOR.run_to(1, &mut conn).await.unwrap();
    for (name, job) in [("검객", 0_i16), ("도사", 1)] {
        sqlx::query(
            "WITH old AS (
                 INSERT INTO characters
                     (name, job, level, exp, hp, mp, x, y, dir, guest, admin, save_seq)
                 VALUES ($1, $2, 12, 345, 100, 50, 7, 8, 2, true, false, 42) RETURNING id
             ) INSERT INTO tokens SELECT $3, id FROM old",
        )
        .bind(name)
        .bind(job)
        .bind(TokenHash::of(name).0)
        .execute(&mut conn)
        .await
        .unwrap();
    }

    let store = open(&db).await;
    assert_eq!(store.seq_base().await.unwrap(), 42 + SEQ_GAP);
    for (name, weapon) in [("검객", 2), ("도사", 6)] {
        let (save, standing) = store.load(TokenHash::of(name)).await.unwrap().unwrap();
        let new = CharacterSave::new_guest(name.to_owned(), weapon);
        let expected = CharacterSave {
            level: 12,
            exp: 345,
            hp: 100,
            mp: 50,
            pos: Some(world::Pos::new(7, 8)),
            dir: 2,
            ..new
        };
        assert_eq!(save, expected);
        assert!(standing.ban.is_none() && standing.mute.is_none());
    }
    let member = add(&store, "새사람").await;
    let account = NewAccount {
        id: "hero".to_owned(),
        password: PasswordHash("$argon2id$a".to_owned()),
    };
    let registered = store.register(TokenHash::of("검객"), &account, TokenHash::of("x"));
    assert_eq!(registered.await.unwrap(), Registered::Yes);
    assert!(store.profile(member).await.unwrap().is_some());
}

#[tokio::test]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn characters_from_before_rebirth_keep_the_band_they_were_in() {
    let db = Database::new().await;
    let mut conn = db.connect().await;
    MIGRATOR.run_to(2, &mut conn).await.unwrap();
    // 0은 아직 없음, 1~9는 무기 번호, 255는 깨짐이었다.
    let bands = [
        (0_i16, 0),
        (1, 1),
        (2, 2),
        (3, 4),
        (4, 8),
        (5, 16),
        (6, 32),
        (7, 64),
        (8, 128),
        (9, 256),
        (255, 511),
    ];
    for (old, _) in bands {
        sqlx::query(
            r#"WITH old AS (
                 INSERT INTO characters
                     (name, level, exp, hp, mp, x, y, dir, guest, admin, save_seq, gold, hp_potion,
                      mp_potion, items, next_uid, focus, focus_band, blocked)
                 VALUES ($1, 12, 345, 100, 50, 7, 8, 2, true, false, 42, 900, 3,
                     4, '[[1,7,2,1],[5,43,0,2]]', 6, '[0,1,0,0,0,0,0,2,0]', $2, '["철수"]')
                 RETURNING id
             ) INSERT INTO tokens SELECT $3, id FROM old"#,
        )
        .bind(format!("옛사람{old}"))
        .bind(old)
        .bind(TokenHash::of(&old.to_string()).0)
        .execute(&mut conn)
        .await
        .unwrap();
    }

    let store = open(&db).await;
    let stack = |uid, item, plus, slot| ItemStack {
        uid,
        item,
        plus,
        slot,
    };
    for (old, band) in bands {
        let token = TokenHash::of(&old.to_string());
        let (save, _) = store.load(token).await.unwrap().unwrap();
        let expected = CharacterSave {
            level: 12,
            exp: 345,
            hp: 100,
            mp: 50,
            pos: Some(world::Pos::new(7, 8)),
            dir: 2,
            gold: 900,
            hp_potion: 3,
            mp_potion: 4,
            items: vec![stack(1, 7, 2, 1), stack(5, 43, 0, 2)],
            next_uid: 6,
            focus: Focus {
                counts: [0, 1, 0, 0, 0, 0, 0, 2, 0],
                band,
            },
            blocked: vec!["철수".to_owned()],
            boons: Boons::default(),
            ..CharacterSave::new_guest(format!("옛사람{old}"), 1)
        };
        assert_eq!(save, expected);
    }
    // 새 줄의 은혜는 서버가 언제나 적는다. 빠뜨리면 조용히 없는 것이 되지 않고 실패한다.
    let copy = "INSERT INTO characters
                    (name, level, exp, hp, mp, dir, guest, admin, gold, hp_potion, mp_potion,
                     items, next_uid, focus, focus_band, blocked)
                SELECT '새줄', level, exp, hp, mp, dir, guest, admin, gold, hp_potion, mp_potion,
                     items, next_uid, focus, focus_band, blocked FROM characters LIMIT 1";
    let refused = conn.execute(copy).await.unwrap_err().to_string();
    assert!(refused.contains("boons"), "{refused}");
}

#[tokio::test]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn every_corner_of_the_wide_map_is_remembered() {
    let db = Database::new().await;
    let store = open(&db).await;
    let id = add(&store, "나그네").await;
    let mut seq = store.seq_base().await.unwrap();
    for (x, y) in [(-448, -352), (703, -352), (-448, 607), (703, 607)] {
        let mut request = request(id, seq, 30);
        request.save.pos = Some(world::Pos::new(x, y));
        store.save(&[&request]).await.unwrap();
        let (save, _) = store.load(TokenHash::of("나그네")).await.unwrap().unwrap();
        assert_eq!(save.pos, request.save.pos);
        seq += 1;
    }
    let mut conn = db.connect().await;
    for outside in ["x = -449", "x = 704", "y = -353", "y = 608"] {
        let sql = format!("UPDATE characters SET {outside}");
        let refused = conn.execute(AssertSqlSafe(sql)).await.unwrap_err();
        assert!(refused.to_string().contains("check"), "{refused}");
    }
}

#[tokio::test]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn a_look_is_remembered_and_one_no_longer_offered_goes_back_to_the_first() {
    let db = Database::new().await;
    let store = open(&db).await;
    let token = TokenHash::of("나그네");
    let look = |bits| Look::parse(bits).unwrap();
    let elf = CharacterSave {
        look: look(look::RACE.put(1)),
        ..CharacterSave::new_guest("나그네".to_owned(), 1)
    };
    assert_eq!(store.create(token, &elf, None).await.unwrap(), Created::Yes);
    let id = store.find(token).await.unwrap().unwrap();
    let worn = async || store.load(token).await.unwrap().unwrap().0.look;
    assert_eq!(worn().await, elf.look);

    let mut request = request(id, store.seq_base().await.unwrap(), 30);
    request.save.look = look(look::RACE.put(2) | look::SEX.put(1));
    store.save(&[&request]).await.unwrap();
    assert_eq!(worn().await, request.save.look);

    let mut conn = db.connect().await;
    // 목록이 줄어 이제는 없는 넷째 인종이다.
    set(&mut conn, id, "look = 3").await;
    assert_eq!(worn().await, Look::default());
    for outside in ["look = -1", "look = 262144"] {
        let sql = format!("UPDATE characters SET {outside}");
        let refused = conn.execute(AssertSqlSafe(sql)).await.unwrap_err();
        assert!(refused.to_string().contains("check"), "{refused}");
    }
}

#[tokio::test]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn save_numbers_go_on_after_a_restart() {
    let db = Database::new().await;
    let store = open(&db).await;
    assert_eq!(store.seq_base().await.unwrap(), SEQ_GAP);
    let id = add(&store, "나그네").await;
    store.save(&[&request(id, 7, 30)]).await.unwrap();
    store.close().await;
    // 다시 켜도 표를 건드리지 않고 이어서 쓴다.
    let store = open(&db).await;
    assert_eq!(store.seq_base().await.unwrap(), 7 + SEQ_GAP);
    assert_eq!(level_of(&store, "나그네").await, 30);
}

#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn a_name_and_an_id_can_be_taken_only_once_at_the_same_time() {
    let db = Database::new().await;
    let store = Arc::new(open(&db).await);
    // 앞의 16명은 같은 이름, 뒤의 16명은 같은 아이디를 얻으려 한다.
    let attempts = (0..32).map(|i| {
        let (name, id) = match i {
            0..8 => ("Hero".to_owned(), format!("hero_{i}")),
            8..16 => ("hERO".to_owned(), format!("hero_{i}")),
            _ => (format!("사람{i}"), "same".to_owned()),
        };
        let save = CharacterSave::new_guest(name, 1);
        let store = Arc::clone(&store);
        tokio::spawn(async move {
            let account = NewAccount {
                id,
                password: PasswordHash("$argon2id$a".to_owned()),
            };
            let token = TokenHash::of(&i.to_string());
            store.create(token, &save, Some(&account)).await.unwrap()
        })
    });
    let mut results = Vec::new();
    for attempt in attempts.collect::<Vec<_>>() {
        results.push(attempt.await.unwrap());
    }
    let count = |results: &[Created], what: Created| results.iter().filter(|r| **r == what).count();
    assert_eq!(count(&results[..16], Created::Yes), 1);
    assert_eq!(count(&results[..16], Created::NameTaken), 15);
    assert_eq!(count(&results[16..], Created::Yes), 1);
    assert_eq!(count(&results[16..], Created::IdTaken), 15);
    let rows: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM characters), (SELECT count(*) FROM tokens),
             (SELECT count(*) FROM accounts)",
    )
    .fetch_one(&store.pool)
    .await
    .unwrap();
    assert_eq!(rows, (2, 2, 2), "얻지 못한 사람의 것은 남지 않는다");
}

#[tokio::test]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn a_thousand_characters_are_saved_at_once() {
    let db = Database::new().await;
    let store = open(&db).await;
    let mut ids = Vec::new();
    for i in 0..1000 {
        ids.push(add(&store, &format!("봇{i}번")).await);
    }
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
        "SELECT count(*) FROM characters WHERE level = 5 AND jsonb_array_length(items) = 34",
    )
    .fetch_one(&store.pool)
    .await
    .unwrap();
    assert_eq!(saved, 1000);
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
    assert_eq!(level_of(&store, "하나").await, 1);

    let mut other = db.connect().await;
    let mut held = other.begin().await.unwrap();
    set(&mut held, b, "level = level").await;
    let batch = [request(a, 3, 5), request(b, 4, 5)];
    let result = store.save(&[&batch[0], &batch[1]]).await;
    assert!(matches!(result, Err(SaveError::Stuck(_))), "{result:?}");
    assert_eq!(level_of(&store, "하나").await, 1);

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
async fn a_blocked_name_postgres_refuses_does_not_stop_the_save() {
    let db = Database::new().await;
    let store = open(&db).await;
    let id = add(&store, "나그네").await;
    let mut request = request(id, 1, 5);
    request.save.blocked = vec!["a\0b".to_owned(), "정상".to_owned()];
    store.save(&[&request]).await.unwrap();
    let loaded = store.load(TokenHash::of("나그네")).await.unwrap();
    let (save, _) = loaded.unwrap();
    assert_eq!((save.level, save.blocked), (5, vec!["정상".to_owned()]));
}

#[tokio::test]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn queries_that_never_return_do_not_use_up_the_connections() {
    let db = Database::new().await;
    let store = Arc::new(open(&db).await);
    let stuck = (0..CONNECTIONS).map(|_| {
        let store = Arc::clone(&store);
        tokio::spawn(async move {
            let sleep = async |conn: &mut PgConnection| conn.execute("SELECT pg_sleep(60)").await;
            store.run(Duration::from_millis(300), sleep).await
        })
    });
    for query in stuck.collect::<Vec<_>>() {
        let result = query.await.unwrap();
        assert!(matches!(result, Err(sqlx::Error::Io(_))), "{result:?}");
    }
    assert_eq!(store.find(TokenHash::of("a")).await.unwrap(), None);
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

    // 접속이 먼저면, 지우는 쪽은 기다렸다가 새 접속 시각을 보고 남겨 둔다.
    set(&mut other, id, OLD).await;
    let mut login = other.begin().await.unwrap();
    set(&mut login, id, "last_seen_at = now()").await;
    let (deleted, ()) = tokio::join!(store.delete_stale_guests(&[]), async {
        tokio::time::sleep(MOMENT).await;
        login.commit().await.unwrap();
    });
    assert_eq!(deleted.unwrap(), 0);

    // 가입이 먼저여도 마찬가지다.
    set(&mut other, id, OLD).await;
    let mut register = other.begin().await.unwrap();
    set(&mut register, id, "guest = false").await;
    let (deleted, ()) = tokio::join!(store.delete_stale_guests(&[]), async {
        tokio::time::sleep(MOMENT).await;
        register.commit().await.unwrap();
    });
    assert_eq!(deleted.unwrap(), 0);

    // 지우기가 먼저면, 없는 캐릭터로 게임에 들어가지 않는다.
    let mut delete = other.begin().await.unwrap();
    delete.execute("DELETE FROM characters").await.unwrap();
    let (loaded, ()) = tokio::join!(store.load(TokenHash::of("나그네")), async {
        tokio::time::sleep(MOMENT).await;
        delete.commit().await.unwrap();
    });
    assert!(loaded.unwrap().is_none());
}

async fn holders(conn: &mut PgConnection) -> Vec<i32> {
    let sql = "SELECT pid FROM pg_stat_activity
               WHERE application_name LIKE 'mdg-lease-%' AND datname = current_database()";
    sqlx::query_scalar(sql).fetch_all(conn).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
async fn only_one_server_uses_a_database() {
    let db = Database::new().await;
    let mut admin = db.connect().await;
    let first = open(&db).await;
    let refused = Postgres::open(&db.options()).await.err().unwrap();
    assert!(refused.to_string().contains("다른 서버"), "{refused}");

    // 다른 서버가 없으면, 끊긴 잠금은 저절로 다시 얻는다.
    let old = holders(&mut admin).await;
    let watch = async |store: &Postgres, seconds| {
        let limit = Duration::from_secs(seconds);
        timeout(limit, store.taken_over()).await.is_ok()
    };
    let cut = format!("SELECT pg_terminate_backend({})", old[0]);
    admin.execute(AssertSqlSafe(cut)).await.unwrap();
    assert!(!watch(&first, 8).await);
    let new = holders(&mut admin).await;
    assert!(new.len() == 1 && new != old, "{old:?} {new:?}");
    assert!(Postgres::open(&db.options()).await.is_err());

    // 잠금이 끊긴 사이에 다른 서버가 들어왔으면 물러난다.
    let cut = format!("SELECT pg_terminate_backend({})", new[0]);
    admin.execute(AssertSqlSafe(cut)).await.unwrap();
    let second = open(&db).await;
    assert!(watch(&first, 8).await);
    first.close().await;
    second.close().await;
    open(&db).await.close().await;
}
