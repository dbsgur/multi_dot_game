//! 보스. 몬스터 자리의 맨 끝 하나를 쓰고, 맞고 때리고 쫓는 것은 다른 몬스터와 같은 길로 한다.
//! 여기에는 언제 나타나는지, 누가 함께 싸우는지처럼 보스에게만 있는 규칙이 있다.

mod fighters;
mod reward;
mod slam;

use protocol::{ServerMsg, boss_state, hit_kind};

use crate::TICKS_PER_SEC;
use crate::data::GameData;
use crate::data::monster::Kind;
use crate::entry::name_key;
use crate::events::{Audience, Who};
use crate::map::square;
use crate::monster::Mood;
use crate::spawn::Home;
use crate::world::World;
use fighters::Fighters;
use slam::Slam;

/// 보스를 기다리는 동안 남은 시간을 다시 알리는 간격.
const REMIND_TICKS: u32 = 60 * TICKS_PER_SEC;
/// 떠나기 전에 이만큼 남으면 맵 전체에 알린다.
const LAST_CALL_TICKS: u32 = 60 * TICKS_PER_SEC;

pub(crate) struct BossFight {
    /// 보스의 몬스터 자리 번호.
    pub slot: u16,
    /// 다음에 나타날 틱.
    next_at: u32,
    /// 나타난 틱. 없으면 기다리는 중이다.
    since: Option<u32>,
    fighters: Fighters,
    /// 바닥에 표시해 둔 내려치기.
    slam: Option<Slam>,
    /// 나타나거나 사라진 것을 아직 알리지 않았다.
    changed: bool,
    /// 보이는 체력 비율이 달라진 것을 아직 모두에게 알리지 않았다.
    pub hp_moved: bool,
}

impl BossFight {
    pub fn new(slot: u16, data: &GameData) -> Self {
        Self {
            slot,
            next_at: data.boss.interval_ticks,
            since: None,
            fighters: Fighters::default(),
            slam: None,
            changed: false,
            hp_moved: false,
        }
    }

    /// 서버를 켜고 `ticks` 뒤에 처음 나타나게 한다.
    pub fn comes_after(&mut self, ticks: u32) {
        self.next_at = ticks;
    }

    /// 몬스터 자리의 맨 끝에 넣을 보스의 자리.
    pub fn home(&self, data: &GameData) -> Home {
        let kind = data.monsters.iter().position(|kind| kind.is_boss());
        Home {
            kind: kind.expect("the boss is one of the monsters"),
            pos: data.boss.altar(),
            pack: self.slot..self.slot + 1,
        }
    }

    /// 탈퇴한 사람의 점수를 잊는다.
    pub fn forget_points(&mut self, name: &str) {
        self.fighters.forget_points(name);
    }

    /// 죽었거나 사라졌다.
    fn end(&mut self) {
        self.since = None;
        self.fighters = Fighters::default();
        self.slam = None;
        self.changed = true;
        self.hp_moved = false;
    }
}

impl World {
    /// 보스의 한 틱. 다른 몬스터와 달리 근처에 사람이 없어도 시간이 흐른다.
    pub(crate) fn run_boss(&mut self) {
        let now = self.tick;
        match self.boss.since {
            None if now >= self.boss.next_at => self.boss_appears(),
            None => {}
            Some(since) if now - since >= self.data.boss.lifetime_ticks => self.boss_leaves(),
            Some(since) => {
                if (now - since).is_multiple_of(TICKS_PER_SEC) {
                    self.forget_idle_fighters();
                }
                self.run_slam(now - since);
                // 내려친 피해가 되돌아와 쓰러졌을 수 있다.
                if self.boss.since.is_some() {
                    self.move_boss();
                }
            }
        }

        if std::mem::take(&mut self.boss.hp_moved) {
            self.show_boss_hp();
        }
        if self.boss.since.is_some() && self.boss_time_left() == LAST_CALL_TICKS {
            self.boss_notice(&format!("{}가 1분 뒤 떠납니다", self.data.boss.name));
        }
        let due = match self.boss.since {
            Some(since) => (now - since).is_multiple_of(TICKS_PER_SEC),
            None => self.boss.next_at.abs_diff(now).is_multiple_of(REMIND_TICKS),
        };
        if std::mem::take(&mut self.boss.changed) || due {
            self.events.push(Audience::Everyone, self.boss_msg());
        }
    }

    /// 제단에 나타난다. 쫓아 들어온 몬스터가 제단에 서 있으면 가장 가까운 빈칸에 나타난다.
    fn boss_appears(&mut self) {
        let (now, slot) = (self.tick, self.boss.slot);
        let rules = &self.data.boss;
        let altar = rules.altar();
        let spot = square(altar, rules.roam_radius)
            .filter(|&pos| self.monsters.is_open(&self.map, pos))
            .min_by_key(|pos| pos.distance(altar));
        // 빈칸이 없으면 다음 틱에 다시 찾는다.
        let Some(spot) = spot else {
            return;
        };
        let id = self.ids.take().expect("more ids than players and monsters");
        self.monsters.appear(slot, id, spot, self.boss_kind(), now);
        self.boss.since = Some(now);
        self.boss.next_at = now + rules.interval_ticks;
        self.boss.changed = true;
        self.boss_notice(&format!("{}가 나타났습니다 (20레벨 이상 추천)", rules.name));
    }

    /// 제때 잡지 못해 사라진다. 죽은 것이 아니므로 보고 있던 사람에게 `Leave`로 알린다.
    fn boss_leaves(&mut self) {
        let slot = self.boss.slot;
        let boss = &mut self.monsters.all[usize::from(slot)];
        let id = boss.id;
        boss.damage.clear();
        self.monsters.views.remove_target(slot, |viewer| {
            if let Some(viewer) = &mut self.players[usize::from(viewer)] {
                viewer.send(&ServerMsg::Leave { ids: vec![id] });
            }
        });
        self.monsters.remove(slot, self.boss.next_at);
        self.ids.give_back(id);
        self.boss_notice(&format!("{}가 떠났습니다", self.data.boss.name));
        self.boss.end();
    }

    /// 누가 잡았다. 맵에서는 이미 빠졌다.
    pub(crate) fn boss_falls(&mut self) {
        self.boss_notice(&format!("{}를 쓰러뜨렸습니다", self.data.boss.name));
        self.reward_fighters();
        self.boss.end();
    }

    fn move_boss(&mut self) {
        let (now, slot) = (self.tick, self.boss.slot);
        self.monsters.settle(slot, now);
        let boss = &self.monsters.all[usize::from(slot)];
        // 나타나자마자 덤비지는 않지만, 먼저 때리면 바로 싸운다.
        if now < boss.rest_until && boss.damage.is_empty() {
            return;
        }
        let at_altar = boss.pos == boss.home.pos;
        let target = self.pick_target(slot);
        // 제단으로 돌아가는 동안에도 맞으므로 `Mood::Return`은 쓰지 않는다.
        self.monsters.all[usize::from(slot)].mood = match target {
            Some(_) => Mood::Chase,
            None => Mood::Idle,
        };
        if target.is_some() {
            self.chase(slot);
        } else if !at_altar {
            self.go_home(slot);
        }
    }

    /// `slot`이 `weapon`으로 보스를 때리거나, 그것을 들고 제단 근처에서 맞거나 도왔다.
    /// 새로 참여하거나 더 센 무기를 꺼내면 보스의 체력이 늘어나므로 피해를 넣기 전에 부른다.
    /// 화면 전체를 때리는 스킬은 멀리서도 닿으므로 때리는 것은 어디서든 센다. 세지 않으면 멀리서
    /// 여럿이 때려 둔 보스가, 싸우러 온 사람이 보상을 받기도 전에 쓰러진다.
    pub(crate) fn fight_boss(&mut self, slot: u16, weapon: u8) {
        let (now, rules) = (self.tick, &self.data.boss);
        let Some(since) = self.boss.since else {
            return;
        };
        let player = self.player(slot);
        let power = player.boons.power_percent(weapon);
        let reborn = player.boons.rebirths() > 0;
        let (key, weight) = (name_key(&player.name), (player.level, power));
        let window = (now - since) / rules.reward_window_ticks;
        let need = rules.reward_min_windows;
        let joins = !self.boss.fighters.is_active(&key);
        self.boss.fighters.reborn |= reborn;
        let news = self
            .boss
            .fighters
            .fought(key.clone(), weight, now, window, need);
        if news.reweighed {
            self.resize_boss();
        }
        // 막판에 와서 한 대 때린 사람과 처음부터 싸운 사람을 가른다. 먼저 건드려 보고 일행과
        // 돌아온 사람은 돌아온 때부터 센다.
        let boss = &self.monsters.all[usize::from(self.boss.slot)];
        if (joins || news.points == Some(1)) && boss.hp > boss.max_hp / 2 {
            self.boss.fighters.starts_early(&key, window);
        }
        if let Some(points) = news.points {
            let msg = ServerMsg::BossPoints { points, need };
            self.events.push(Audience::Only(slot), msg);
        }
    }

    /// `slot`이 환생했다. 그 사람의 몫을 바로 뺀다. 점수는 남고, 다시 싸우면 1레벨로 참여한다.
    pub(crate) fn boss_forgets_weight(&mut self, slot: u16) {
        let key = name_key(&self.player(slot).name);
        // 보스가 없으면 최대 체력이 0일 수 있어 비율을 셈할 수 없다.
        if self.boss.since.is_some() && self.boss.fighters.drop_out(&key) {
            self.resize_boss();
        }
    }

    /// `by`가 `to`에게 도움 표시를 붙였다. 제단 근처에서, 보스에게 붙이거나 역시 제단 근처에서
    /// 참여 중인 다른 사람에게 붙인 것만 함께 싸운 것이다.
    pub(crate) fn boss_helped(&mut self, by: u16, to: Who) {
        let counts = match to {
            Who::Monster(target) => target == self.boss.slot,
            Who::Player(friend) => {
                let name = &self.player(friend).name;
                friend != by
                    && self.in_arena(friend)
                    && self.boss.fighters.is_active(&name_key(name))
            }
        };
        if counts && self.in_arena(by) {
            let weapon = self.player(by).bag.weapon().id;
            self.fight_boss(by, weapon);
        }
    }

    /// 제단에서 함께 싸우는 것으로 치는 거리 안에 있는지.
    pub(crate) fn in_arena(&self, slot: u16) -> bool {
        let rules = &self.data.boss;
        self.player(slot).pos.distance(rules.altar()) <= rules.arena_radius
    }

    /// 한동안 싸우지 않은 사람의 몫만큼 체력을 줄인다. 모두 쓰러져도 돌아와 이어서 싸울 수 있게,
    /// 처음으로 되돌리는 것은 더 기다렸다가 한다.
    fn forget_idle_fighters(&mut self) {
        let (now, rules) = (self.tick, &self.data.boss);
        let oldest = (now + 1).saturating_sub(rules.active_ticks);
        if self.boss.fighters.drop_idle(oldest) {
            self.resize_boss();
        }
        let last_at = self.boss.fighters.last_at();
        if last_at.is_some_and(|at| now - at >= rules.reset_ticks) {
            self.boss_starts_over();
        }
    }

    /// 체력과 점수를 처음으로 되돌리고, 점수를 잃은 사람에게 까닭을 알린다.
    fn boss_starts_over(&mut self) {
        let rules = &self.data.boss;
        let need = rules.reward_min_windows;
        let text = format!("싸우는 사람이 없어 {}가 기운을 되찾았습니다", rules.name);
        for name in std::mem::take(&mut self.boss.fighters).names() {
            if let Some(id) = self.find(&name)
                && let Some(slot) = self.slot(id)
            {
                self.tell(id, &text);
                let msg = ServerMsg::BossPoints { points: 0, need };
                self.events.push(Audience::Only(slot), msg);
            }
        }
        self.restore(self.boss.slot);
    }

    /// 최대 체력을 지금 참여 중인 사람에 맞춘다. 남은 체력의 비율은 그대로다.
    fn resize_boss(&mut self) {
        let slot = self.boss.slot;
        let max_hp = self.boss.fighters.boss_hp(&self.data.boss);
        let boss = &mut self.monsters.all[usize::from(slot)];
        let before = boss.hp_pct();
        boss.hp = keep_ratio(boss.hp, boss.max_hp, max_hp);
        boss.max_hp = max_hp;
        // 반올림 때문에 보이는 비율이 1% 달라질 수 있다.
        self.boss.hp_moved |= boss.hp_pct() != before;
    }

    /// 보스를 보는 모두에게 체력을 한 번에 알린다. 화면은 `Hit`으로만 체력을 아는데, 보스를 때린
    /// `Hit`은 때린 사람이 보이는 사람에게만 간다. 천 명이 때리는 것을 모두에게 다 보낼 수는 없다.
    fn show_boss_hp(&mut self) {
        let slot = self.boss.slot;
        let boss = &self.monsters.all[usize::from(slot)];
        let msg = ServerMsg::Hit {
            src: boss.id,
            dst: boss.id,
            amount: 0,
            kind: hit_kind::HEAL,
            hp_pct: boss.hp_pct(),
        };
        self.events.push(Audience::seeing(Who::Monster(slot)), msg);
    }

    /// 접속한 `slot`에게 알릴 보스의 상태. 싸우다 나갔던 사람에게는 점수도 알린다.
    pub(crate) fn boss_news(&self, slot: u16) -> Vec<ServerMsg> {
        let mut news = vec![self.boss_msg()];
        let key = name_key(&self.player(slot).name);
        if let Some(points) = self.boss.fighters.points(&key) {
            let need = self.data.boss.reward_min_windows;
            news.push(ServerMsg::BossPoints { points, need });
        }
        news
    }

    /// 나타날 때까지, 나와 있으면 떠날 때까지 남은 틱.
    fn boss_time_left(&self) -> u32 {
        let until = match self.boss.since {
            Some(since) => since + self.data.boss.lifetime_ticks,
            None => self.boss.next_at,
        };
        until.saturating_sub(self.tick)
    }

    fn boss_msg(&self) -> ServerMsg {
        let boss = &self.monsters.all[usize::from(self.boss.slot)];
        let next_in = self.boss_time_left().div_ceil(TICKS_PER_SEC) as u16;
        match self.boss.since {
            Some(_) => ServerMsg::Boss {
                state: boss_state::ALIVE,
                next_in,
                id: boss.id,
                x: boss.pos.x,
                y: boss.pos.y,
                hp: boss.hp,
                max_hp: boss.max_hp,
            },
            None => ServerMsg::Boss {
                state: boss_state::WAITING,
                next_in,
                id: 0,
                x: 0,
                y: 0,
                hp: 0,
                max_hp: 0,
            },
        }
    }

    fn boss_kind(&self) -> &'static Kind {
        &self.data.monsters[self.monsters.all[usize::from(self.boss.slot)].kind]
    }
}

/// 최대치가 바뀌어도 비율을 지킨다(반올림, 최소 1).
fn keep_ratio(hp: u32, old_max: u32, new_max: u32) -> u32 {
    let (hp, old_max, new_max) = (u64::from(hp), u64::from(old_max), u64::from(new_max));
    ((hp * new_max * 2 + old_max) / (old_max * 2)).max(1) as u32
}

#[cfg(test)]
pub(crate) mod tests;
