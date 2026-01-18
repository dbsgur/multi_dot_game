mod postgres;

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use anyhow::Result;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};
use world::CharacterSave;

use crate::config::StoreConfig;
use postgres::Postgres;

pub type CharacterId = i64;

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

#[derive(Debug, PartialEq, Eq)]
pub enum Created {
    Yes,
    NameTaken,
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

/// 캐릭터가 저장되는 곳.
pub enum Store {
    Memory(MemoryStore),
    Postgres(Postgres),
}

impl Store {
    pub async fn open(config: &StoreConfig) -> Result<Self> {
        match config {
            StoreConfig::Memory => {
                tracing::warn!("메모리에만 저장합니다. 서버를 끄면 캐릭터가 모두 사라집니다");
                Ok(Self::Memory(MemoryStore::default()))
            }
            StoreConfig::Postgres(options) => {
                let store = Postgres::open(options).await?;
                tracing::info!("PostgreSQL에 저장합니다");
                Ok(Self::Postgres(store))
            }
        }
    }

    /// 이번에 켠 서버는 이보다 큰 [`SaveRequest::seq`]를 쓴다. 전에 쓴 어떤 번호보다도 크다.
    pub async fn seq_base(&self) -> Result<u64> {
        match self {
            Self::Memory(_) => Ok(0),
            Self::Postgres(store) => Ok(store.seq_base().await?),
        }
    }

    /// 이름은 대소문자를 가리지 않고 하나뿐이어야 한다.
    pub async fn create_guest(&self, token: TokenHash, save: CharacterSave) -> Result<Created> {
        match self {
            Self::Memory(store) => Ok(store.create_guest(token, save)),
            Self::Postgres(store) => Ok(store.create_guest(token, &save).await?),
        }
    }

    pub async fn find(&self, token: &TokenHash) -> Result<Option<CharacterId>> {
        match self {
            Self::Memory(store) => Ok(store.lock().by_token.get(token).copied()),
            Self::Postgres(store) => Ok(store.find(token).await?),
        }
    }

    /// 게임에 들어갈 캐릭터를 읽는다. 그사이 지워졌으면 `None`.
    pub async fn load(&self, id: CharacterId) -> Result<Option<CharacterSave>> {
        match self {
            Self::Memory(store) => Ok(store.lock().characters.get(&id).cloned()),
            Self::Postgres(store) => Ok(store.load(id).await?),
        }
    }

    /// 전부 저장하거나 하나도 저장하지 않는다. 한 캐릭터는 한 번만 들어 있어야 한다.
    pub async fn save(&self, batch: &[&SaveRequest]) -> Result<(), SaveError> {
        match self {
            Self::Memory(store) => {
                let mut data = store.lock();
                for request in batch {
                    data.characters
                        .insert(request.character, request.save.clone());
                }
                Ok(())
            }
            Self::Postgres(store) => store.save(batch).await,
        }
    }

    /// 오래 들어오지 않은 게스트를 지우고 그 수를 돌려준다. `keep`은 지우지 않는다.
    pub async fn delete_stale_guests(&self, keep: &[CharacterId]) -> Result<u64> {
        match self {
            // 서버를 끄면 어차피 모두 사라진다.
            Self::Memory(_) => Ok(0),
            Self::Postgres(store) => Ok(store.delete_stale_guests(keep).await?),
        }
    }
}

/// 개발용. 서버를 끄면 사라진다.
#[derive(Default)]
pub struct MemoryStore(Mutex<Data>);

#[derive(Default)]
struct Data {
    characters: HashMap<CharacterId, CharacterSave>,
    by_token: HashMap<TokenHash, CharacterId>,
    by_name: HashMap<String, CharacterId>,
}

impl MemoryStore {
    fn lock(&self) -> MutexGuard<'_, Data> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn create_guest(&self, token: TokenHash, save: CharacterSave) -> Created {
        let mut data = self.lock();
        let name = save.name.to_lowercase();
        if data.by_name.contains_key(&name) {
            return Created::NameTaken;
        }
        let id = data.characters.len() as CharacterId + 1;
        data.characters.insert(id, save);
        data.by_token.insert(token, id);
        data.by_name.insert(name, id);
        Created::Yes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_long_and_unique() {
        let (a, b) = (new_token().unwrap(), new_token().unwrap());
        assert_eq!(a.len(), 43);
        assert_ne!(a, b);
    }

    #[tokio::test]
    async fn names_are_unique_ignoring_case() {
        let store = Store::Memory(MemoryStore::default());
        let guest = |name: &str| CharacterSave::new_guest(name.to_owned(), 0);
        let (a, b) = (TokenHash::of("a"), TokenHash::of("b"));
        assert_eq!(
            store.create_guest(a, guest("Hero")).await.unwrap(),
            Created::Yes
        );
        assert_eq!(
            store.create_guest(b, guest("hERO")).await.unwrap(),
            Created::NameTaken
        );
        let id = store.find(&a).await.unwrap().unwrap();
        assert_eq!(store.load(id).await.unwrap().unwrap().name, "Hero");
        assert_eq!(store.find(&b).await.unwrap(), None);
    }
}
