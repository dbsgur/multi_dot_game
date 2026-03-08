use crate::player::Player;
use crate::stats::Stats;

pub(crate) const MAX_LEVEL: u8 = 30;

/// 다음 레벨까지 필요한 경험치.
pub(crate) fn exp_need(level: u8) -> u32 {
    20 * u32::from(level).pow(2)
}

/// 몬스터 하나가 주는 경험치 전체.
pub(crate) fn exp_of(monster_level: u8) -> u32 {
    5 + 3 * u32::from(monster_level)
}

impl Player {
    /// 레벨이 올랐으면 `true`.
    pub fn gain_exp(&mut self, gained: u32, now: u32) -> bool {
        let before = self.level;
        self.exp += gained;
        while self.level < MAX_LEVEL && self.exp >= exp_need(self.level) {
            self.exp -= exp_need(self.level);
            self.level += 1;
            self.focus.level_up(self.level, now);
        }
        if self.level == MAX_LEVEL {
            self.exp = 0;
        }
        if self.level == before {
            return false;
        }
        self.stats = Stats::of(self.level, &self.bag, &self.boons);
        // 죽어 있을 때 오른 레벨은 부활하면서 채운다.
        if !self.is_dead() {
            self.fill();
        }
        true
    }

    pub fn lose_exp(&mut self) {
        self.exp -= self.exp / 20;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_from_the_rules() {
        assert_eq!([1, 2, 29].map(exp_need), [20, 80, 16_820]);
        assert_eq!([2, 28].map(exp_of), [11, 89]);
    }
}
