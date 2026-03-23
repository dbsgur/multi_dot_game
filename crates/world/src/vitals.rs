use protocol::{ServerMsg, hit_kind};

use crate::TICKS_PER_SEC;
use crate::data::skill::EffectKind::{Rain, Shield};
use crate::data::{ceil, floor};
use crate::events::{Audience, Who};
use crate::player::Player;
use crate::status::ended;
use crate::world::World;
use crate::zone::{home_of, zone_at};

const REVIVE_TICKS: u32 = 3 * TICKS_PER_SEC;
/// 맞은 뒤 이만큼 지나야 체력이 회복되기 시작한다. 싸운 뒤 이만큼은 장비도 바꾸지 못한다.
pub(crate) const CALM_TICKS: u32 = 5 * TICKS_PER_SEC;
/// 1초에 회복하는 비율(%).
const REGEN: u32 = 2;
const REGEN_IN_TOWN: u32 = 10;

/// 저절로 회복하는 상태. 1초에 한 번 채운다.
pub(crate) struct Regen {
    /// 체력은 이 틱부터 회복된다.
    pub hp_from: u32,
    next_at: u32,
    /// 아직 1이 되지 못한 회복량(1/100 단위). 최대치가 작아도 비율이 맞게 한다.
    hp_rest: u32,
    mp_rest: u32,
}

impl Regen {
    pub fn new(now: u32, hp_from: u32) -> Self {
        Self {
            hp_from,
            next_at: now + TICKS_PER_SEC,
            hp_rest: 0,
            mp_rest: 0,
        }
    }
}

impl Player {
    fn regenerate(&mut self, now: u32) {
        if now < self.regen.next_at {
            return;
        }
        self.regen.next_at = now + TICKS_PER_SEC;
        let rate = match zone_at(self.pos).is_safe() {
            true => REGEN_IN_TOWN,
            false => REGEN,
        };
        let portion = |rest: &mut u32, max: u32| {
            *rest += max * rate;
            let whole = *rest / 100;
            *rest %= 100;
            whole
        };
        let mp = portion(&mut self.regen.mp_rest, self.stats.max_mp.into());
        self.mp += mp.min((self.stats.max_mp - self.mp).into()) as u16;
        if now >= self.regen.hp_from {
            self.hp += portion(&mut self.regen.hp_rest, self.stats.max_hp)
                .min(self.stats.max_hp - self.hp);
        }
    }
}

impl World {
    /// 회복과 부활, 그리고 부른 사람을 따라다니는 비.
    pub(crate) fn update_vitals(&mut self) {
        let now = self.tick;
        for slot in 0..self.players.len() as u16 {
            let Some(player) = &mut self.players[usize::from(slot)] else {
                continue;
            };
            if let Some(at) = player.revive_at {
                if at <= now {
                    self.revive(slot);
                }
                continue;
            }
            let before = (player.hp, player.hp_pct());
            player.regenerate(now);
            // 마을에서는 싸울 수 없으므로 들어서자마자 비가 그친다.
            let dried = zone_at(player.pos).is_safe() && player.statuses.remove(Rain);
            let dried = dried.then(|| ended(player.id, Rain));
            let mut rain = None;
            for effect in player.statuses.advance(now) {
                if effect.kind == Rain {
                    rain = Some(effect);
                    continue;
                }
                let gained = floor(f64::from(player.stats.max_hp) * effect.value);
                let room = player.stats.max_hp - player.hp;
                player.hp += gained.min(room);
            }
            self.show_recovery(slot, slot, before);
            self.tell_status(Who::Player(slot), dried);
            if let Some(rain) = rain {
                self.pour(slot, rain);
            }
        }
    }

    /// `slot`의 체력이 `before`에서 달라진 것을 회복으로 알린다. 남들에게는 `Hit`이 체력을 아는
    /// 유일한 길이라 저절로 회복하거나 최대치가 바뀐 것도 보내지만, 보이는 비율이 그대로면 보내지 않는다.
    pub(crate) fn show_recovery(&mut self, by: u16, slot: u16, before: (u32, u8)) {
        let (src, player) = (self.player(by).id, self.player(slot));
        let (hp, hp_pct) = before;
        if player.hp_pct() == hp_pct {
            return;
        }
        let msg = ServerMsg::Hit {
            src,
            dst: player.id,
            amount: player.hp.saturating_sub(hp),
            kind: hit_kind::HEAL,
            hp_pct: player.hp_pct(),
        };
        self.events
            .push(Audience::Seeing(Who::Player(by), Who::Player(slot)), msg);
    }

    /// 몬스터에게 맞는다. `atk`은 방어력을 빼기 전의 공격력.
    /// 피해를 줄인 다음 보호막이 막고, 남은 만큼 체력이 깎인다.
    pub(crate) fn hurt_player(&mut self, monster: u16, slot: u16, atk: u16) {
        let by_boss = monster == self.boss.slot;
        if by_boss && self.in_arena(slot) {
            let weapon = self.player(slot).bag.weapon().id;
            self.fight_boss(slot, weapon);
        }
        let now = self.tick;
        let id = self.player(slot).id;
        let attacker = &mut self.monsters.all[usize::from(monster)];
        let (src, atk) = (attacker.id, attacker.statuses.atk(atk));
        if !attacker.struck.contains(&id) {
            attacker.struck.push(id);
        }

        let ratio = self.data.boss.min_damage_ratio;
        let player = self.player_mut(slot);
        let (atk, least) = match by_boss {
            // 보스는 맞는 사람의 몸이 단단한 만큼 세게 때려, 환생을 거듭해도 싱거워지지 않는다.
            true => {
                let grown = u64::from(atk) * u64::from(player.boons.body_percent()) / 100;
                (grown as u32, ceil(grown as f64 * ratio))
            }
            false => (atk.into(), 0),
        };
        let damage = atk.saturating_sub(player.def().into()).max(least).max(1);
        let damage = player.statuses.soften(damage);
        let returned = player.statuses.returned(damage);
        let (blocked, shield_broke) = player.statuses.absorb(damage);
        let taken = damage - blocked;
        player.hp = player.hp.saturating_sub(taken);
        player.regen.hp_from = now + CALM_TICKS;
        let (amount, kind) = match taken {
            0 => (blocked, hit_kind::BLOCKED),
            _ => (taken, hit_kind::NORMAL),
        };
        let msg = ServerMsg::Hit {
            src,
            dst: id,
            amount,
            kind,
            hp_pct: player.hp_pct(),
        };
        let died = player.hp == 0;
        self.events.push(
            Audience::Seeing(Who::Monster(monster), Who::Player(slot)),
            msg,
        );
        if shield_broke {
            let msg = ended(id, Shield);
            self.tell_status(Who::Player(slot), Some(msg));
        }
        if died {
            self.die(slot);
        }
        if returned > 0 {
            self.wound(slot, monster, returned, hit_kind::SKILL);
        }
    }

    fn die(&mut self, slot: u16) {
        let now = self.tick;
        let player = self.player_mut(slot);
        player.revive_at = Some(now + REVIVE_TICKS);
        player.lose_exp();
        player.cooldowns.cancel();
        player.refuse_steps();
        // `Death`를 받은 화면은 걸려 있던 효과를 스스로 지운다.
        player.statuses.clear();
        let id = player.id;
        self.events
            .push(Audience::seeing(Who::Player(slot)), ServerMsg::Death { id });
    }

    fn revive(&mut self, slot: u16) {
        let to = self.spawn_in(home_of(self.player(slot).pos));
        let player = self.player_mut(slot);
        let from = std::mem::replace(&mut player.pos, to);
        player.revive_at = None;
        player.settle_at = None;
        player.fill();
        let msg = ServerMsg::Teleport {
            id: player.id,
            x: to.x,
            y: to.y,
        };
        self.grid.relocate(slot, from, to);
        self.refresh_now.push(slot);
        self.events.push(Audience::seeing(Who::Player(slot)), msg);
    }
}

#[cfg(test)]
mod tests;
