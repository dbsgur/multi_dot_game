use std::collections::VecDeque;

/// 캐릭터와 몬스터가 함께 쓰는 번호. 0은 "없음"이라 나눠 주지 않는다.
///
/// 가장 오래전에 반납된 번호부터 다시 쓴다. 늦게 도착한 데이터그램이
/// 같은 번호를 물려받은 다른 캐릭터에게 적용되는 것을 막기 위해서다.
pub(crate) struct IdPool {
    free: VecDeque<u16>,
}

impl IdPool {
    pub fn new() -> Self {
        Self {
            free: (1..=u16::MAX).collect(),
        }
    }

    pub fn take(&mut self) -> Option<u16> {
        self.free.pop_front()
    }

    pub fn give_back(&mut self, id: u16) {
        debug_assert!(id != 0);
        self.free.push_back(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returned_ids_wait_behind_every_other_free_id() {
        let mut pool = IdPool::new();
        let first = pool.take().unwrap();
        let second = pool.take().unwrap();
        assert_ne!(first, 0);
        pool.give_back(second);
        pool.give_back(first);

        let rest: Vec<u16> = std::iter::from_fn(|| pool.take()).collect();
        assert_eq!(rest.len(), usize::from(u16::MAX));
        assert!(!rest.contains(&0));
        assert_eq!(rest[rest.len() - 2..], [second, first]);
    }
}
