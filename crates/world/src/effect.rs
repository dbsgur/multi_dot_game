use protocol::{ServerMsg, hit_kind};

use crate::data::floor;
use crate::data::skill::EffectKind::{self, *};
use crate::data::ticks;
use crate::events::{Audience, Who};
use crate::status::{Lasting, ended};
use crate::world::World;

/// 스킬에 딸린 효과 하나를 누군가에게 일으키는 일.
#[derive(Clone, Copy)]
pub(crate) struct Casting {
    /// 쓴 사람의 자리 번호.
    pub by: u16,
    pub kind: EffectKind,
    /// 전념과 무기까지 곱한 세기.
    pub value: f64,
    pub ms: u32,
    /// 도움 표시를 붙이는 스킬인지. 공격 스킬에 딸린 효과는 세지 않는다.
    pub helps: bool,
}

impl World {
    /// 효과의 `value`에 곱할 배율. 오브와 염주는 손에 든 무기가 좋을수록 버프와 치유가 세진다.
    pub(crate) fn effect_scale(&self, slot: u16) -> f64 {
        let player = self.player(slot);
        let (weapon, hand) = (player.bag.weapon(), player.bag.hand());
        let focus = player.focus.scale(weapon.id);
        if !weapon.supports {
            return focus;
        }
        let item = self
            .data
            .item(hand.item)
            .expect("the bag holds known items");
        focus + self.data.weapons.support_per_atk * f64::from(item.stats(hand.plus).atk)
    }

    /// 사람에게 이로운 효과를 일으킨다.
    pub(crate) fn bless(&mut self, slot: u16, cast: Casting) {
        let now = self.tick;
        let by = self.player(cast.by).id;
        let player = self.player_mut(slot);
        let share_of = |max: u16| floor(f64::from(max) * cast.value);
        let worked = match cast.kind {
            Heal => {
                let amount = share_of(player.stats.max_hp);
                self.heal(cast.by, slot, amount) > 0
            }
            Mana => {
                let room = player.stats.max_mp - player.mp;
                let gained = share_of(player.stats.max_mp).min(room.into()) as u16;
                player.mp += gained;
                gained > 0
            }
            kind => {
                let amount = match kind {
                    Shield => share_of(player.stats.max_hp),
                    _ => 0,
                };
                let new = Lasting::new(kind, cast.value, amount, by, now, ticks(cast.ms));
                let news = player.statuses.put(new, player.id, now);
                self.tell_status(Who::Player(slot), news);
                true
            }
        };
        if cast.helps && worked {
            self.mark_help(cast.by, Who::Player(slot), cast.ms);
        }
    }

    /// `by`가 `slot`의 체력을 채우고 알린다. 실제로 채운 양을 돌려준다.
    pub(crate) fn heal(&mut self, by: u16, slot: u16, amount: u32) -> u16 {
        let src = self.player(by).id;
        let player = self.player_mut(slot);
        let gained = amount.min((player.stats.max_hp - player.hp).into()) as u16;
        if gained == 0 {
            return 0;
        }
        player.hp += gained;
        let msg = ServerMsg::Hit {
            src,
            dst: player.id,
            amount: gained,
            kind: hit_kind::HEAL,
            hp_pct: player.hp_pct(),
        };
        self.events
            .push(Audience::Seeing(Who::Player(by), Who::Player(slot)), msg);
        gained
    }

    /// 몬스터에게 해로운 효과를 건다. 걸린 몬스터는 맞은 것과 똑같이 덤벼든다.
    pub(crate) fn afflict(&mut self, target: u16, cast: Casting) {
        let now = self.tick;
        let caster = self.player(cast.by);
        let (by, atk) = (caster.id, caster.atk());
        let monster = &self.monsters.all[usize::from(target)];
        // 이 스킬에 맞고 이미 쓰러졌을 수 있다.
        if !monster.can_be_hurt() {
            return;
        }
        let mut value = cast.value;
        if self.data.monsters[monster.kind].is_boss() {
            let boss = &self.data.boss;
            match cast.kind {
                Stun | Freeze | Root => return,
                Slow => value /= 2.0,
                // 보스가 노릴 수 없는 곳에서 한 도발은 걸리지 않는다.
                Taunt if caster.pos.distance(boss.altar()) > boss.aim_radius => return,
                _ => {}
            }
        }
        let amount = match cast.kind.is_over_time() {
            true => floor(f64::from(atk) * value).max(1),
            false => 0,
        };
        let new = Lasting::new(cast.kind, value, amount, by, now, ticks(cast.ms));
        let monster = &mut self.monsters.all[usize::from(target)];
        let news = monster.statuses.put(new, monster.id, now);
        self.tell_status(Who::Monster(target), news);
        self.provoke(target, by);
        if cast.helps && matches!(cast.kind, Taunt | AtkDown | DefDown | Slow) {
            self.mark_help(cast.by, Who::Monster(target), cast.ms);
        }
    }

    pub(crate) fn tell_status(&mut self, on: Who, news: Option<ServerMsg>) {
        if let Some(msg) = news {
            self.events.push(Audience::seeing(on), msg);
        }
    }

    /// 몬스터에게 걸린 효과를 한 틱 진행한다. 지속 피해로 쓰러질 수도 있다.
    pub(crate) fn update_ailments(&mut self) {
        let now = self.tick;
        for target in 0..self.monsters.all.len() as u16 {
            let monster = &mut self.monsters.all[usize::from(target)];
            if !monster.can_be_hurt() {
                continue;
            }
            for hurt in monster.statuses.advance(now) {
                if let Some(slot) = self.slot(hurt.by) {
                    self.wound(slot, target, hurt.amount, hit_kind::OVER_TIME);
                }
            }
        }
    }

    /// 돌아가는 몬스터는 걸려 있던 효과와 싸운 사람을 모두 잊는다.
    pub(crate) fn cleanse(&mut self, target: u16) {
        let monster = &mut self.monsters.all[usize::from(target)];
        monster.damage.clear();
        monster.struck.clear();
        monster.helped_by.clear();
        let id = monster.id;
        for kind in monster.statuses.clear() {
            self.tell_status(Who::Monster(target), Some(ended(id, kind)));
        }
    }

    /// 갈 수 없는 상대를 쫓던 몬스터를 돌려세운다. 도발에 끌려온 것이면 도발만 풀고,
    /// 다음 틱에 대상을 다시 고르게 한다.
    pub(crate) fn turn_back(&mut self, target: u16) {
        if !self.end_taunt(target) {
            self.give_up(target);
        }
    }

    /// 도발을 풀고, 걸려 있었으면 `true`.
    pub(crate) fn end_taunt(&mut self, target: u16) -> bool {
        let monster = &mut self.monsters.all[usize::from(target)];
        let was_on = monster.statuses.remove(Taunt);
        if was_on {
            let msg = ended(monster.id, Taunt);
            self.tell_status(Who::Monster(target), Some(msg));
        }
        was_on
    }

    /// 나간 사람이 붙인 도움 표시와, 그 사람이 있어야 하는 효과를 없앤다.
    pub(crate) fn forget_caster(&mut self, id: u16) {
        for player in self.players.iter_mut().flatten() {
            player.helped_by.forget(id);
        }
        for target in 0..self.monsters.all.len() as u16 {
            let monster = &mut self.monsters.all[usize::from(target)];
            monster.helped_by.forget(id);
            let dst = monster.id;
            for kind in monster.statuses.forget(id) {
                self.tell_status(Who::Monster(target), Some(ended(dst, kind)));
            }
        }
    }
}

#[cfg(test)]
mod tests;
