//! 접속자를 막는 한도. IP는 메모리에만 있고 저장하거나 기록하지 않는다.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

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

/// 게스트를 만들 수 있는 횟수.
pub struct GuestLimiter {
    per_hour: u32,
    per_day: u32,
    state: Mutex<GuestState>,
}

struct GuestState {
    counts: HashMap<ClientKey, GuestCount>,
    cleaned_at: Instant,
}

struct GuestCount {
    hour: (Instant, u32),
    day: (Instant, u32),
}

impl GuestLimiter {
    pub fn new(per_hour: u32, per_day: u32) -> Self {
        Self {
            per_hour,
            per_day,
            state: Mutex::new(GuestState {
                counts: HashMap::new(),
                cleaned_at: Instant::now(),
            }),
        }
    }

    /// 한 번을 미리 쓴다. 만들지 못했으면 [`Self::give_back`]으로 돌려준다.
    pub fn take(&self, client: ClientKey, now: Instant) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if now.duration_since(state.cleaned_at) > HOUR {
            state
                .counts
                .retain(|_, count| now.duration_since(count.day.0) < DAY);
            state.cleaned_at = now;
        }

        let count = state.counts.entry(client).or_insert(GuestCount {
            hour: (now, 0),
            day: (now, 0),
        });
        if now.duration_since(count.hour.0) >= HOUR {
            count.hour = (now, 0);
        }
        if now.duration_since(count.day.0) >= DAY {
            count.day = (now, 0);
        }
        if count.hour.1 >= self.per_hour || count.day.1 >= self.per_day {
            return false;
        }
        count.hour.1 += 1;
        count.day.1 += 1;
        true
    }

    pub fn give_back(&self, client: ClientKey) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = state.counts.get_mut(&client) {
            count.hour.1 = count.hour.1.saturating_sub(1);
            count.day.1 = count.day.1.saturating_sub(1);
        }
    }
}

/// 주소마다 동시에 열 수 있는 접속 수.
pub struct ConnectionLimiter {
    per_client: u32,
    open: Arc<Mutex<HashMap<ClientKey, u32>>>,
}

/// 들고 있는 동안 접속 하나로 센다.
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
    fn guests_are_limited_by_hour_and_day() {
        let limiter = GuestLimiter::new(2, 3);
        let (a, b) = (key("10.0.0.1"), key("10.0.0.2"));
        let start = Instant::now();
        assert!(limiter.take(a, start));
        assert!(limiter.take(a, start));
        assert!(!limiter.take(a, start));
        assert!(limiter.take(b, start));

        limiter.give_back(a);
        assert!(limiter.take(a, start));

        assert!(limiter.take(a, start + HOUR));
        assert!(!limiter.take(a, start + HOUR), "하루 한도");
        assert!(limiter.take(a, start + DAY));
        assert!(!limiter.state.lock().unwrap().counts.contains_key(&b));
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
