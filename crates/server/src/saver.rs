use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use tokio::sync::mpsc;
use tokio::time::{sleep, timeout};

use crate::game::Command;
use crate::metrics::Metrics;
use crate::store::{CharacterId, SaveError, SaveRequest, Store};

const RETRY_MIN: Duration = Duration::from_secs(1);
const RETRY_MAX: Duration = Duration::from_secs(10);

/// 저장 요청을 모아서 저장소에 쓴다.
pub struct Saver {
    store: Arc<Store>,
    metrics: Arc<Metrics>,
    /// 아직 저장하지 못한 캐릭터의 가장 새 상태.
    waiting: HashMap<CharacterId, SaveRequest>,
}

impl Saver {
    pub fn new(store: Arc<Store>, metrics: Arc<Metrics>) -> Self {
        Self {
            store,
            metrics,
            waiting: HashMap::new(),
        }
    }

    /// 저장소가 꺼져 있으면 켜질 때까지 다시 시도하고, 게임 루프가 끝나면 남은 것을 모두 쓴 뒤 끝난다.
    pub async fn run(
        mut self,
        mut requests: mpsc::UnboundedReceiver<SaveRequest>,
        game: mpsc::Sender<Command>,
    ) {
        let mut delay = RETRY_MIN;
        loop {
            if self.waiting.is_empty() {
                let Some(request) = requests.recv().await else {
                    return;
                };
                self.add(request);
            }
            while let Ok(request) = requests.try_recv() {
                self.add(request);
            }

            self.report();
            let saved = self.save_waiting().await;
            self.report();
            if !saved.is_empty() {
                delay = RETRY_MIN;
                _ = game.send(Command::Saved(saved)).await;
            }
            if !self.waiting.is_empty() {
                self.pause(delay, &mut requests).await;
                delay = (delay * 2).min(RETRY_MAX);
            }
        }
    }

    /// 같은 캐릭터는 나중 것만 남긴다.
    fn add(&mut self, request: SaveRequest) {
        match self.waiting.entry(request.character) {
            Entry::Vacant(entry) => _ = entry.insert(request),
            Entry::Occupied(mut entry) => {
                let since = entry.get().since;
                entry.insert(SaveRequest { since, ..request });
            }
        }
    }

    /// 저장된 것을 `waiting`에서 빼서 돌려준다.
    async fn save_waiting(&mut self) -> Vec<(CharacterId, u64)> {
        let everyone: Vec<&SaveRequest> = self.waiting.values().collect();
        match self.save(&everyone).await {
            Ok(()) => return self.waiting.drain().map(|(id, r)| (id, r.seq)).collect(),
            Err(SaveError::Unavailable(error)) => {
                let characters = everyone.len();
                tracing::error!(%error, characters, "저장 실패, 다시 시도합니다");
                return Vec::new();
            }
            Err(SaveError::Stuck(error) | SaveError::Rejected(error)) => {
                let characters = everyone.len();
                tracing::error!(%error, characters, "저장 실패, 한 명씩 나눠 저장합니다");
            }
        }

        // 한 명 때문에 나머지까지 저장하지 못하는 일이 없게 한다.
        let mut saved = Vec::new();
        let mut refused = Vec::new();
        for (&character, request) in &self.waiting {
            match self.save(&[request]).await {
                Ok(()) => saved.push((character, request.seq)),
                Err(SaveError::Unavailable(error)) => {
                    tracing::error!(%error, "저장 실패, 다시 시도합니다");
                    break;
                }
                Err(SaveError::Stuck(error)) => {
                    tracing::error!(%error, character, "캐릭터 저장 실패, 다시 시도합니다");
                }
                Err(SaveError::Rejected(error)) => {
                    // 손으로 되살릴 수 있게 값을 모두 남긴다.
                    let save = &request.save;
                    tracing::error!(%error, character, ?save, "저장할 수 없는 캐릭터입니다");
                    self.metrics.saves_refused.fetch_add(1, Relaxed);
                    refused.push(character);
                }
            }
        }
        for character in saved.iter().map(|(character, _)| character).chain(&refused) {
            self.waiting.remove(character);
        }
        saved
    }

    async fn save(&self, batch: &[&SaveRequest]) -> Result<(), SaveError> {
        let started = Instant::now();
        let result = self.store.save(batch).await;
        match result {
            Ok(()) => self.metrics.record_save(started.elapsed()),
            Err(_) => _ = self.metrics.save_failures.fetch_add(1, Relaxed),
        }
        result
    }

    /// 다시 시도하기 전에 쉬면서 새 요청을 받아 둔다. 서버를 끄는 중이면 오래 쉬지 않는다.
    async fn pause(
        &mut self,
        delay: Duration,
        requests: &mut mpsc::UnboundedReceiver<SaveRequest>,
    ) {
        let receive = async {
            while let Some(request) = requests.recv().await {
                self.add(request);
            }
        };
        if timeout(delay, receive).await.is_ok() {
            sleep(RETRY_MIN).await;
        }
    }

    fn report(&self) {
        let oldest = self.waiting.values().map(|request| request.since).min();
        self.metrics.set_unsaved(self.waiting.len(), oldest);
    }
}

#[cfg(test)]
mod tests {
    use sqlx::postgres::PgRow;
    use sqlx::{AssertSqlSafe, Connection, Executor, Row};
    use world::CharacterSave;

    use super::*;
    use crate::config::StoreConfig;
    use crate::store::TokenHash;
    use crate::test_database::Database;

    fn request(character: CharacterId, seq: u64, level: u8) -> SaveRequest {
        SaveRequest {
            character,
            seq,
            save: CharacterSave {
                level,
                ..CharacterSave::new_guest(String::new(), 1)
            },
            since: Instant::now(),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
    async fn one_bad_character_does_not_hold_back_the_others() {
        const PEOPLE: i64 = 50;
        const BAD: CharacterId = 10;
        const LOCKED: CharacterId = 20;
        let db = Database::new().await;
        let config = StoreConfig::Postgres(Box::new(db.options()));
        let store = Arc::new(Store::open(&config).await.unwrap());
        for i in 1..=PEOPLE {
            let name = format!("사람{i}");
            let token = TokenHash::of(&name);
            let save = CharacterSave::new_guest(name, 1);
            store.create(token, &save, None).await.unwrap();
        }
        let mut other = db.connect().await;
        let mut held = other.begin().await.unwrap();
        let lock = format!("SELECT FROM characters WHERE id = {LOCKED} FOR UPDATE");
        held.execute(AssertSqlSafe(lock)).await.unwrap();

        let metrics = Arc::new(Metrics::default());
        let (saves, requests) = mpsc::unbounded_channel();
        let (game, mut commands) = mpsc::channel(8);
        let mut seq = 0;
        for id in 1..=PEOPLE {
            seq += 1;
            let level = if id == BAD { 31 } else { 2 };
            saves.send(request(id, seq, level)).unwrap();
        }
        let saver = Saver::new(Arc::clone(&store), Arc::clone(&metrics));
        let saver = tokio::spawn(saver.run(requests, game));

        let mut saved = async || match commands.recv().await {
            Some(Command::Saved(saved)) => saved.into_iter().map(|(id, _)| id).collect(),
            _ => Vec::new(),
        };
        let mut others: Vec<CharacterId> = saved().await;
        others.sort_unstable();
        let healthy: Vec<_> = (1..=PEOPLE)
            .filter(|id| ![BAD, LOCKED].contains(id))
            .collect();
        assert_eq!(others, healthy);
        assert_eq!(metrics.unsaved.load(Relaxed), 1);
        assert_eq!(metrics.saves_refused.load(Relaxed), 1);

        // 잠긴 것이 풀리면 그동안 온 가장 새 상태로 저장한다.
        saves.send(request(LOCKED, seq + 1, 3)).unwrap();
        held.commit().await.unwrap();
        assert_eq!(saved().await, [LOCKED]);
        drop(saves);
        saver.await.unwrap();

        let level = |row: PgRow| row.get::<i16, _>(0);
        let levels: Vec<i16> = sqlx::query("SELECT level FROM characters ORDER BY id")
            .map(level)
            .fetch_all(&mut other)
            .await
            .unwrap();
        for (id, level) in (1..).zip(levels) {
            let expected = match id {
                BAD => 1,
                LOCKED => 3,
                _ => 2,
            };
            assert_eq!(level, expected, "{id}");
        }
        assert_eq!(metrics.unsaved.load(Relaxed), 0);
    }
}
