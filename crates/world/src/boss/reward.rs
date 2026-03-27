use crate::TICKS_PER_SEC;
use crate::data::floor;
use crate::growth::exp_need;
use crate::loot::{pick_grade, tier_of};
use crate::world::World;

impl World {
    /// 보스가 죽는 순간 접속해 있는 사람에게 준다. 충분히 싸웠으면 쓰러져 있어도, 멀리 가 있어도 받는다.
    pub(super) fn reward_fighters(&mut self) {
        let (now, rules) = (self.tick, &self.data.boss);
        let since = self.boss.since.unwrap_or(now);
        let window = (now - since) / rules.reward_window_ticks;
        let fighters = std::mem::take(&mut self.boss.fighters);
        for (name, lacking) in fighters.results(window, rules.reward_min_windows) {
            let Some(id) = self.find(&name) else {
                continue;
            };
            if let Some(need) = lacking {
                let seconds = u32::from(need) * rules.reward_window_ticks / TICKS_PER_SEC;
                let text = format!("{seconds}초 이상 함께 싸우면 보상을 받습니다");
                self.tell(id, &text);
            } else if let Some(slot) = self.slot(id) {
                self.give_boss_prize(slot);
            }
        }
    }

    fn give_boss_prize(&mut self, slot: u16) {
        let rules = &self.data.boss;
        // 이 보상으로 레벨이 올라도 잡을 때의 레벨로 계산한다.
        let level = self.player(slot).level;
        let exp = floor(f64::from(exp_need(level)) * rules.reward_exp_ratio);
        let gold = rules.reward_gold_per_level * u32::from(level);
        // 확률을 모두 더하면 1이라 언제나 하나가 나온다.
        let grade = pick_grade(rules.reward_grade_chance, 1.0, self.rng.unit()).unwrap_or(0);
        let gear_level = (level + self.data.share.level_gap).min(self.boss_kind().level);
        let item = self.pick_item(slot, tier_of(gear_level), grade);

        self.reward(slot, exp.max(rules.reward_exp_min), gold, false);
        self.give_item(slot, item);
    }
}
