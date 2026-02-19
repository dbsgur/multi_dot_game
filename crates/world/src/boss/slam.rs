use std::cmp::Reverse;

use protocol::ServerMsg;

use crate::TICK_MS;
use crate::events::{Audience, Who};
use crate::map::Pos;
use crate::world::World;

/// 바닥에 표시해 둔 내려치기. 표시한 뒤에는 자리가 바뀌지 않는다.
pub(super) struct Slam {
    at: Pos,
    radius: u8,
    lands_at: u32,
}

impl World {
    /// 나타난 지 `elapsed`틱. 정해진 간격마다 내려치고, 그보다 조금 먼저 바닥에 표시한다.
    pub(super) fn run_slam(&mut self, elapsed: u32) {
        let (now, slot, rules) = (self.tick, self.boss.slot, &self.data.boss);
        if let Some(slam) = self.boss.slam.take_if(|slam| slam.lands_at <= now) {
            for victim in self.people_within(slam.at, slam.radius) {
                self.hurt_player(slot, victim, rules.slam_atk);
            }
        }

        let lands_after = elapsed + rules.slam_warning_ticks;
        if !lands_after.is_multiple_of(rules.slam_every_ticks) {
            return;
        }
        let around_boss = !(lands_after / rules.slam_every_ticks).is_multiple_of(2);
        let Some((at, radius)) = self.aim_slam(around_boss) else {
            return;
        };
        self.boss.slam = Some(Slam {
            at,
            radius,
            lands_at: now + rules.slam_warning_ticks,
        });
        let msg = ServerMsg::Slam {
            x: at.x,
            y: at.y,
            radius,
            ms: (rules.slam_warning_ticks * TICK_MS as u32) as u16,
        };
        // 보스가 보이지 않는 자리에서도 싸우고 맞을 수 있다.
        let around = self.anyone_within(rules.altar(), rules.arena_radius);
        let blind = |near: &u16| !self.monsters.views.visible(*near).contains(&slot);
        let unwarned: Vec<u16> = around.filter(blind).collect();
        for near in unwarned {
            self.events.push(Audience::Only(near), msg.clone());
        }
        self.events.push(Audience::seeing(Who::Monster(slot)), msg);
    }

    /// 내려칠 자리와 넓이. 번갈아 한 번은 보스 둘레, 한 번은 가장 멀리 물러난 사람의 자리다.
    /// 보스 둘레에 아무도 없으면 그때도 먼 사람을 노린다.
    pub(super) fn aim_slam(&self, around_boss: bool) -> Option<(Pos, u8)> {
        let rules = &self.data.boss;
        let here = self.monsters.all[usize::from(self.boss.slot)].pos;
        if around_boss && !self.people_within(here, rules.slam_radius).is_empty() {
            return Some((here, rules.slam_radius));
        }
        let online = self.boss.fighters.active().filter_map(|name| {
            let slot = self.slot(self.find(name)?)?;
            let player = self.player(slot);
            (!player.is_dead() && self.in_arena(slot)).then_some((player.pos, player.id))
        });
        let farthest = online.max_by_key(|&(pos, id)| (pos.distance(here), Reverse(id)));
        farthest.map(|(pos, _)| (pos, rules.far_slam_radius))
    }
}
