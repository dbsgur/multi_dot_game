//! 접속자를 막는 한도. IP는 메모리에만 있고 저장하거나 기록하지 않는다.

use std::collections::HashMap;
use std::hash::Hash;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::store::TokenHash;

const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// 비밀번호를 틀린 횟수를 세는 시간.
const LOGIN_WINDOW: Duration = Duration::from_secs(15 * 60);

/// 한 사람으로 볼 주소. IPv6는 한 집에 /64가 통째로 주어지므로 앞 64비트만 쓴다.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClientKey {
    V4(u32),
    V6(u64),
}

impl From<IpAddr> for ClientKey {
    fn from(ip: IpAddr) -> Self {
        match ip.to_canonical() {
            IpAddr::V4(ip) => Self::V4(ip.to_bits()),
            IpAddr::V6(ip) => Self::V6((ip.to_bits() >> 64) as u64),
        }
    }
}

/// 정해진 시간마다 할 수 있는 횟수.
pub struct Quota<K> {
    /// (시간, 횟수)
    windows: Vec<(Duration, u32)>,
    state: Mutex<QuotaState<K>>,
}

struct QuotaState<K> {
    /// 누구마다, `windows`의 순서대로 (처음 센 때, 센 횟수).
    counts: HashMap<K, Vec<(Instant, u32)>>,
    cleaned_at: Instant,
}

impl<K: Eq + Hash> Quota<K> {
    pub fn new(windows: impl Into<Vec<(Duration, u32)>>) -> Self {
        Self {
            windows: windows.into(),
            state: Mutex::new(QuotaState {
                counts: HashMap::new(),
                cleaned_at: Instant::now(),
            }),
        }
    }

    /// 한 번을 미리 쓴다. 세지 않을 일이었으면 [`Self::give_back`]으로 돌려준다.
    pub fn take(&self, key: K, now: Instant) -> bool {
        let mut state = self.lock();
        let is_over = |&(from, _): &(Instant, u32), window: Duration| {
            now.saturating_duration_since(from) >= window
        };
        if now.saturating_duration_since(state.cleaned_at) > HOUR {
            state.counts.retain(|_, counts| {
                let mut each = counts.iter().zip(&self.windows);
                each.any(|(count, &(window, _))| !is_over(count, window))
            });
            state.cleaned_at = now;
        }

        let fresh = || vec![(now, 0); self.windows.len()];
        let counts = state.counts.entry(key).or_insert_with(fresh);
        for (count, &(window, _)) in counts.iter_mut().zip(&self.windows) {
            if is_over(count, window) {
                *count = (now, 0);
            }
        }
        let mut each = counts.iter().zip(&self.windows);
        if each.any(|((_, used), (_, most))| used >= most) {
            return false;
        }
        counts.iter_mut().for_each(|(_, used)| *used += 1);
        true
    }

    pub fn give_back(&self, key: &K) {
        let mut state = self.lock();
        let Some(counts) = state.counts.get_mut(key) else {
            return;
        };
        for (_, used) in counts.iter_mut() {
            *used = used.saturating_sub(1);
        }
        // 센 것이 없으면 바로 잊는다. 처음 보는 이름을 계속 대서 표를 키울 수 없다.
        if counts.iter().all(|&(_, used)| used == 0) {
            state.counts.remove(key);
        }
    }

    fn lock(&self) -> MutexGuard<'_, QuotaState<K>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 새 캐릭터를 만들 수 있는 횟수.
pub fn new_characters(per_hour: u32, per_day: u32) -> Quota<ClientKey> {
    Quota::new([(HOUR, per_hour), (DAY, per_day)])
}

/// 누구의 비밀번호를 확인하는지.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Claimant {
    /// 아이디만 댔다. 남일 수도 있고, 없는 아이디일 수도 있다.
    Login(String),
    /// 토큰을 댔다. 토큰마다 따로 세므로, 남이 아이디나 훔친 토큰으로 많이 틀려도
    /// 본인은 막히지 않는다.
    Owner(TokenHash),
}

/// 비밀번호를 틀릴 수 있는 횟수. 아이디 하나를 여러 곳에서 맞혀 보는 것과,
/// 한 곳에서 여러 아이디를 맞혀 보는 것을 함께 막는다.
pub struct LoginLimiter {
    by_claimant: Quota<Claimant>,
    by_client: Quota<ClientKey>,
}

/// 맞는지 확인하는 중인 비밀번호 하나. 틀렸다고 하지 않으면 세지 않는다.
/// 결과를 보기 전에는 센 것으로 쳐서, 한꺼번에 보내도 한도를 넘지 못한다.
pub struct LoginAttempt<'a> {
    limiter: &'a LoginLimiter,
    client: ClientKey,
    claimant: Claimant,
    failed: bool,
}

impl LoginLimiter {
    pub fn new(per_id: u32, per_client: u32) -> Self {
        Self {
            by_claimant: Quota::new([(LOGIN_WINDOW, per_id)]),
            by_client: Quota::new([(LOGIN_WINDOW, per_client)]),
        }
    }

    /// 너무 많이 틀렸으면 `None`. 없는 아이디도 똑같이 센다.
    pub fn begin(
        &self,
        client: ClientKey,
        claimant: Claimant,
        now: Instant,
    ) -> Option<LoginAttempt<'_>> {
        if !self.by_client.take(client, now) {
            return None;
        }
        if !self.by_claimant.take(claimant.clone(), now) {
            self.by_client.give_back(&client);
            return None;
        }
        Some(LoginAttempt {
            limiter: self,
            client,
            claimant,
            failed: false,
        })
    }
}

impl LoginAttempt<'_> {
    pub fn failed(mut self) {
        self.failed = true;
    }
}

impl Drop for LoginAttempt<'_> {
    fn drop(&mut self) {
        if !self.failed {
            self.limiter.by_client.give_back(&self.client);
            self.limiter.by_claimant.give_back(&self.claimant);
        }
    }
}

/// 주소마다 동시에 할 수 있는 일의 수.
pub struct ConnectionLimiter {
    per_client: u32,
    open: Arc<Mutex<HashMap<ClientKey, u32>>>,
}

/// 들고 있는 동안 하나로 센다.
pub struct ConnectionPermit {
    client: ClientKey,
    open: Arc<Mutex<HashMap<ClientKey, u32>>>,
}

impl ConnectionLimiter {
    pub fn new(per_client: u32) -> Self {
        Self {
            per_client,
            open: Arc::default(),
        }
    }

    pub fn acquire(&self, client: ClientKey) -> Option<ConnectionPermit> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let count = open.entry(client).or_insert(0);
        if *count >= self.per_client {
            return None;
        }
        *count += 1;
        Some(ConnectionPermit {
            client,
            open: Arc::clone(&self.open),
        })
    }
}

impl Drop for ConnectionPermit {
    fn drop(&mut self) {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = open.get_mut(&self.client) {
            *count -= 1;
            if *count == 0 {
                open.remove(&self.client);
            }
        }
    }
}

/// 초당 `rate`개씩 차오르고 `burst`개까지 모이는 메시지 허용량.
pub struct TokenBucket {
    rate: f64,
    burst: f64,
    tokens: f64,
    filled_at: Instant,
}

impl TokenBucket {
    pub fn new(rate: u32, burst: u32, now: Instant) -> Self {
        Self {
            rate: f64::from(rate),
            burst: f64::from(burst),
            tokens: f64::from(burst),
            filled_at: now,
        }
    }

    pub fn take(&mut self, now: Instant) -> bool {
        let elapsed = now.duration_since(self.filled_at).as_secs_f64();
        self.filled_at = now;
        self.tokens = (self.tokens + elapsed * self.rate).min(self.burst);
        if self.tokens < 1.0 {
            return false;
        }
        self.tokens -= 1.0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(ip: &str) -> ClientKey {
        ClientKey::from(ip.parse::<IpAddr>().unwrap())
    }

    #[test]
    fn ipv6_is_counted_by_64_bits_and_mapped_ipv4_as_ipv4() {
        assert!(key("2001:db8:1:2::1") == key("2001:db8:1:2:ffff::9"));
        assert!(key("2001:db8:1:2::1") != key("2001:db8:1:3::1"));
        assert!(key("::ffff:10.0.0.1") == key("10.0.0.1"));
        assert!(key("10.0.0.1") != key("10.0.0.2"));
    }

    #[test]
    fn new_characters_are_limited_by_hour_and_day() {
        let quota = new_characters(2, 3);
        let (a, b) = (key("10.0.0.1"), key("10.0.0.2"));
        let start = Instant::now();
        assert!(quota.take(a, start));
        assert!(quota.take(a, start));
        assert!(!quota.take(a, start));
        assert!(quota.take(b, start));

        quota.give_back(&a);
        assert!(quota.take(a, start));

        assert!(quota.take(a, start + HOUR));
        assert!(!quota.take(a, start + HOUR), "하루 한도");
        assert!(quota.take(a, start + DAY));
        assert!(!quota.lock().counts.contains_key(&b), "지난 것은 잊는다");
    }

    fn login(id: &str) -> Claimant {
        Claimant::Login(id.to_owned())
    }

    fn owner(token: &str) -> Claimant {
        Claimant::Owner(TokenHash::of(token))
    }

    /// 틀린다. 막혀 있으면 `false`.
    fn fail(limiter: &LoginLimiter, client: ClientKey, claimant: Claimant, at: Instant) -> bool {
        let attempt = limiter.begin(client, claimant, at);
        attempt.map(LoginAttempt::failed).is_some()
    }

    #[test]
    fn wrong_passwords_are_limited_by_id_and_by_address() {
        let limiter = LoginLimiter::new(2, 3);
        let (a, b) = (key("10.0.0.1"), key("10.0.0.2"));
        let start = Instant::now();
        let fail = |client, id, at| fail(&limiter, client, login(id), at);
        assert!(fail(a, "hero", start));
        assert!(fail(b, "hero", start));
        assert!(!fail(b, "hero", start), "주소를 바꿔도 아이디로 막힌다");
        assert!(fail(b, "other", start));
        assert!(
            fail(b, "third", start),
            "아이디로 막힌 것은 주소에 세지 않는다"
        );
        assert!(!fail(b, "fourth", start), "아이디를 바꿔도 주소로 막힌다");
        assert!(fail(a, "hero", start + LOGIN_WINDOW));
    }

    #[test]
    fn each_token_is_counted_apart_but_the_address_together() {
        let limiter = LoginLimiter::new(2, 3);
        let (home, elsewhere) = (key("10.0.0.1"), key("10.0.0.2"));
        let now = Instant::now();
        let fail = |client, claimant| fail(&limiter, client, claimant, now);
        assert!(fail(elsewhere, login("hero")));
        assert!(fail(elsewhere, login("hero")));
        assert!(!fail(elsewhere, login("hero")));

        assert!(fail(home, owner("stolen")));
        assert!(fail(home, owner("stolen")));
        assert!(!fail(home, owner("stolen")), "토큰이 있어도 한도가 있다");
        assert!(fail(home, owner("mine")));
        assert!(!fail(home, login("other")), "주소는 함께 센다");
    }

    #[test]
    fn counts_do_not_pile_up() {
        let limiter = LoginLimiter::new(2, 10_000);
        let (client, start) = (key("10.0.0.1"), Instant::now());
        let remembered = || limiter.by_claimant.lock().counts.len();
        for i in 0..1000 {
            let name = i.to_string();
            assert!(limiter.begin(client, owner(&name), start).is_some());
            assert!(limiter.begin(client, login(&name), start).is_some());
        }
        assert_eq!(remembered(), 0, "틀리지 않은 것은 남기지 않는다");
        assert!(limiter.by_client.lock().counts.is_empty());

        for i in 0..1000 {
            assert!(fail(&limiter, client, owner(&i.to_string()), start));
        }
        assert_eq!(remembered(), 1000);
        let later = start + HOUR + LOGIN_WINDOW;
        assert!(fail(&limiter, client, login("hero"), later));
        assert_eq!(remembered(), 1, "지난 것은 잊는다");
    }

    #[test]
    fn right_passwords_are_not_counted_but_unfinished_ones_are() {
        let limiter = LoginLimiter::new(1, 9);
        let (client, now) = (key("10.0.0.1"), Instant::now());
        for _ in 0..5 {
            assert!(limiter.begin(client, login("hero"), now).is_some());
        }
        let checking = limiter.begin(client, login("hero"), now);
        assert!(checking.is_some());
        assert!(limiter.begin(client, login("hero"), now).is_none());
    }

    #[test]
    fn connections_are_released_on_drop() {
        let limiter = ConnectionLimiter::new(2);
        let client = key("10.0.0.1");
        let first = limiter.acquire(client).unwrap();
        let _second = limiter.acquire(client).unwrap();
        assert!(limiter.acquire(client).is_none());
        drop(first);
        let third = limiter.acquire(client);
        assert!(third.is_some());
        drop((third, _second));
        assert!(limiter.open.lock().unwrap().is_empty());
    }

    #[test]
    fn bucket_allows_bursts_then_a_steady_rate() {
        let start = Instant::now();
        let mut bucket = TokenBucket::new(10, 5, start);
        assert_eq!((0..10).filter(|_| bucket.take(start)).count(), 5);
        let later = start + Duration::from_millis(250);
        assert_eq!((0..10).filter(|_| bucket.take(later)).count(), 2);
        let much_later = start + Duration::from_secs(100);
        assert_eq!((0..10).filter(|_| bucket.take(much_later)).count(), 5);
    }
}
