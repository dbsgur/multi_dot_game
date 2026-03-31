use crate::data::ticks;
use crate::events::Who;
use crate::map::Pos;
use crate::world::World;
use crate::zone::zone_at;

/// 사람이나 몬스터 하나에게 남아 있는 도움 표시.
///
/// 나간 사람의 것을 찾아 지우지 않고 셀 때 거른다. 천 명이 한꺼번에 나가면 저마다 모두의 표시를
/// 훑느라 한 틱을 넘긴다. 표시는 1분 남짓이면 사라지고 나간 번호는 다른 번호를 모두 쓴 뒤에야
/// 다시 쓰이므로([`crate::ids::IdPool`]) 물려받은 사람이 도운 것이 되지는 않는다.
#[derive(Default)]
pub(crate) struct HelpMarks(
    /// 도운 사람의 번호와, 표시가 사라지는 틱.
    Vec<(u16, u32)>,
);

impl HelpMarks {
    fn add(&mut self, by: u16, until: u32, now: u32) {
        self.0.retain(|&(_, at)| at > now);
        match self.0.iter_mut().find(|(helper, _)| *helper == by) {
            Some((_, at)) => *at = until.max(*at),
            None => self.0.push((by, until)),
        }
    }

    fn left(&self, now: u32) -> impl Iterator<Item = u16> {
        let left = self.0.iter().filter(move |&&(_, at)| at > now);
        left.map(|&(helper, _)| helper)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

impl World {
    /// `by`가 `on`을 도왔다는 표시를 붙인다. `ms`는 도운 효과의 시간이고, 곧바로 끝나는 것은 0이다.
    /// 자기를 도운 것은 세지 않는다.
    pub(crate) fn mark_help(&mut self, by: u16, on: Who, ms: u32) {
        self.boss_helped(by, on);
        let now = self.tick;
        let until = now + ticks(ms).max(self.data.share.help_ticks);
        let helper = self.player(by).id;
        let marks = match on {
            Who::Player(slot) if slot == by => return,
            Who::Player(slot) => &mut self.player_mut(slot).helped_by,
            Who::Monster(slot) => &mut self.monsters.all[usize::from(slot)].helped_by,
        };
        marks.add(helper, until, now);
    }

    /// 몬스터 `target`을 잡는 것을 도운, 아직 접속해 있는 사람들의 번호. 몬스터에 표시가 있는
    /// 사람과, 그 몬스터에게 피해를 주었거나 맞은 사람에게 표시를 붙여 둔 사람이다.
    /// `damage`는 [`crate::monster::Monster::damage`].
    pub(crate) fn helpers_of(&self, target: u16, damage: &[(u16, u32)]) -> Vec<u16> {
        let now = self.tick;
        let monster = &self.monsters.all[usize::from(target)];
        let outer = self.data.monsters[monster.kind].zone.outer().is_some();
        // `at`에 있는 상대에게 표시를 붙인 사람 가운데 도운 것으로 치는 사람.
        let counts = |helper: u16, at: Pos| {
            let slot = self.slot(helper);
            slot.is_some_and(|slot| !outer || self.stands_by(slot, at))
        };
        let on = |marks: &HelpMarks, at: Pos| -> Vec<u16> {
            let left = marks.left(now);
            left.filter(|&helper| counts(helper, at)).collect()
        };
        let mut helpers = on(&monster.helped_by, monster.pos);
        let hurt = damage.iter().filter(|&&(_, dealt)| dealt > 0);
        for &fighter in hurt.map(|(player, _)| player).chain(&monster.struck) {
            if let Some(slot) = self.slot(fighter) {
                let friend = self.player(slot);
                helpers.extend(on(&friend.helped_by, friend.pos));
            }
        }
        helpers.sort_unstable();
        helpers.dedup();
        helpers
    }

    /// 바깥 땅에서 도운 것으로 치는 자리에 `slot`이 있는지. 안전지대 밖에서, 도운 상대가 있는 `at`
    /// 가까이 있어야 한다. 표시는 10초 넘게 남으므로, 자리를 보지 않으면 안전지대에 서서 드나드는
    /// 친구에게 버프만 걸어도 한 번도 위험하지 않고 다 큰다.
    fn stands_by(&self, slot: u16, at: Pos) -> bool {
        let pos = self.player(slot).pos;
        !zone_at(pos).is_safe() && pos.distance(at) <= self.data.share.help_reach
    }
}

#[cfg(test)]
mod tests;
