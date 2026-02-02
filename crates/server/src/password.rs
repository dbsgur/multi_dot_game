//! 비밀번호 해시. 한 번에 19MiB와 수십 ms가 들어서 동시에 두 개까지만 계산한다.

use std::sync::Arc;

use anyhow::{Result, anyhow};
use argon2::{Algorithm, Argon2, Params, PasswordHasher, PasswordVerifier, Version};
use tokio::sync::Semaphore;

use crate::limits::{ClientKey, ConnectionLimiter};
use crate::secret::Secret;
use crate::store::PasswordHash;

/// 매개변수. 메모리(KiB), 반복, 병렬.
const COST: (u32, u32, u32) = (19 * 1024, 2, 1);
const RUNNING: usize = 2;
/// 차례를 기다릴 수 있는 수. 마지막 사람도 1초 안에 차례가 온다.
const WAITING: usize = 30;
/// 한 주소에서 함께 맡길 수 있는 수. 한 곳에서 줄을 다 차지하지 못하게 한다.
const PER_CLIENT: u32 = 4;

pub struct Passwords {
    argon: Argon2<'static>,
    /// 없는 아이디를 확인하는 데 쓰는, 아무도 모르는 비밀번호의 해시.
    /// 이것이 없으면 답이 빨리 오는 것으로 없는 아이디를 알아낼 수 있다.
    nobody: PasswordHash,
    /// 계산 중이거나 기다리는 자리.
    places: Arc<Semaphore>,
    turns: Arc<Semaphore>,
    per_client: ConnectionLimiter,
}

/// 줄이 길어서 받지 못했다.
#[derive(Debug)]
pub struct Busy;

impl Passwords {
    pub fn new() -> Result<Self> {
        let (memory, times, lanes) = COST;
        let params = Params::new(memory, times, lanes, None).map_err(|error| anyhow!("{error}"))?;
        let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut nobody = [0; 32];
        getrandom::fill(&mut nobody)?;
        Ok(Self {
            nobody: hash(&argon, &nobody)?,
            argon,
            places: Arc::new(Semaphore::new(RUNNING + WAITING)),
            turns: Arc::new(Semaphore::new(RUNNING)),
            per_client: ConnectionLimiter::new(PER_CLIENT),
        })
    }

    pub async fn hash(
        &self,
        client: ClientKey,
        password: Secret,
    ) -> Result<Result<PasswordHash>, Busy> {
        let argon = self.argon.clone();
        self.run(client, move || hash(&argon, password.expose().as_bytes()))
            .await
    }

    /// `known`이 없으면 언제나 틀린 것이고, 걸리는 시간은 같다.
    pub async fn verify(
        &self,
        client: ClientKey,
        password: Secret,
        known: Option<&PasswordHash>,
    ) -> Result<bool, Busy> {
        let argon = self.argon.clone();
        let exists = known.is_some();
        let known = known.unwrap_or(&self.nobody).clone();
        let matches = move || {
            let password = password.expose().as_bytes();
            argon.verify_password(password, known.0.as_str()).is_ok()
        };
        Ok(self.run(client, matches).await? && exists)
    }

    async fn run<T: Send + 'static>(
        &self,
        client: ClientKey,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, Busy> {
        let mine = self.per_client.acquire(client).ok_or(Busy)?;
        let place = Arc::clone(&self.places).try_acquire_owned();
        let place = place.map_err(|_| Busy)?;
        let turn = Arc::clone(&self.turns).acquire_owned().await;
        let turn = turn.map_err(|_| Busy)?;
        let done = tokio::task::spawn_blocking(move || {
            // 요청이 끊겨도 계산은 끝까지 하므로 자리도 그때까지 차지한다.
            let _held = (mine, place, turn);
            work()
        });
        done.await.map_err(|_| Busy)
    }
}

fn hash(argon: &Argon2<'_>, password: &[u8]) -> Result<PasswordHash> {
    // 오류에는 비밀번호가 들어 있지 않다.
    let hash = argon.hash_password(password).map_err(|e| anyhow!("{e}"))?;
    Ok(PasswordHash(hash.to_string()))
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;
    use std::time::{Duration, Instant};

    use super::*;

    fn client(n: u32) -> ClientKey {
        ClientKey::from(std::net::IpAddr::from(Ipv4Addr::from_bits(n)))
    }

    #[tokio::test]
    async fn only_the_same_password_matches() {
        let passwords = Passwords::new().unwrap();
        let hash = async |text: &str| {
            let hashed = passwords.hash(client(1), text.into()).await;
            hashed.unwrap().unwrap()
        };
        let (a, b) = (hash("비밀번호12").await, hash("비밀번호12").await);
        assert!(
            a.0.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
            "{}",
            a.0
        );
        assert!(a != b, "소금이 달라야 한다");
        for (text, right) in [("비밀번호12", true), ("비밀번호1", false), ("", false)] {
            let matches = passwords.verify(client(1), text.into(), Some(&a)).await;
            assert_eq!(matches.unwrap(), right);
        }
    }

    #[tokio::test]
    async fn an_unknown_id_takes_as_long_as_a_wrong_password() {
        let passwords = Passwords::new().unwrap();
        let hashed = passwords.hash(client(1), "비밀번호12".into()).await;
        let known = hashed.unwrap().unwrap();
        let mut took = [Duration::ZERO; 2];
        for _ in 0..20 {
            for (took, known) in took.iter_mut().zip([Some(&known), None]) {
                let started = Instant::now();
                let matches = passwords.verify(client(1), "틀린비밀번호".into(), known);
                assert!(!matches.await.unwrap());
                *took += started.elapsed();
            }
        }
        let ratio = took[0].as_secs_f64() / took[1].as_secs_f64();
        assert!((0.7..1.4).contains(&ratio), "{took:?}");
    }

    #[tokio::test]
    async fn two_run_at_once_and_a_long_queue_is_refused() {
        let passwords = Arc::new(Passwords::new().unwrap());
        let running = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let ask = |n: u32| {
            let (passwords, running) = (Arc::clone(&passwords), Arc::clone(&running));
            tokio::spawn(async move {
                let work = move || {
                    use std::sync::atomic::Ordering::SeqCst;
                    let now = running.fetch_add(1, SeqCst) + 1;
                    std::thread::sleep(Duration::from_millis(20));
                    running.fetch_sub(1, SeqCst);
                    now
                };
                passwords.run(client(n), work).await
            })
        };
        let most = RUNNING + WAITING;
        let asked: Vec<_> = (0..most as u32 + 20).map(ask).collect();
        let mut refused = 0;
        for answer in asked {
            match answer.await.unwrap() {
                Ok(at_once) => assert!(at_once <= RUNNING),
                Err(Busy) => refused += 1,
            }
        }
        assert_eq!(refused, 20);

        // 한 곳에서는 넷까지만 맡긴다.
        let asked: Vec<_> = (0..10).map(|_| ask(7)).collect();
        let mut refused = 0;
        for answer in asked {
            refused += u32::from(answer.await.unwrap().is_err());
        }
        assert_eq!(refused, 10 - PER_CLIENT);
        assert!(ask(7).await.unwrap().is_ok(), "끝나면 자리가 빈다");
    }
}
