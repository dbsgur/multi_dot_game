use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use anyhow::{Context, Result};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};
use world::CharacterSave;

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

/// 캐릭터가 저장되는 곳.
pub enum Store {
    Memory(MemoryStore),
}

impl Store {
    /// 이름은 대소문자를 가리지 않고 하나뿐이어야 한다.
    pub async fn create_guest(&self, token: TokenHash, save: CharacterSave) -> Result<Created> {
        match self {
            Self::Memory(store) => Ok(store.create_guest(token, save)),
        }
    }

    pub async fn find(&self, token: &TokenHash) -> Result<Option<CharacterId>> {
        match self {
            Self::Memory(store) => Ok(store.lock().by_token.get(token).copied()),
        }
    }

    pub async fn load(&self, id: CharacterId) -> Result<CharacterSave> {
        match self {
            Self::Memory(store) => {
                let data = store.lock();
                let save = data.characters.get(&id).context("없는 캐릭터입니다")?;
                Ok(save.clone())
            }
        }
    }

    pub async fn save(&self, batch: &HashMap<CharacterId, CharacterSave>) -> Result<()> {
        match self {
            Self::Memory(store) => {
                let mut data = store.lock();
                for (&id, save) in batch {
                    data.characters.insert(id, save.clone());
                }
                Ok(())
            }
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
        assert_eq!(store.load(id).await.unwrap().name, "Hero");
        assert_eq!(store.find(&b).await.unwrap(), None);
    }
}
