use std::collections::HashMap;

use protocol::{PROTOCOL_VERSION, ServerMsg};

use crate::TICKS_PER_SEC;
use crate::bag::Bag;
use crate::chat::{Blocklist, ChatLimiter};
use crate::combat::Cooldowns;
use crate::focus::FocusTrack;
use crate::growth::{MAX_LEVEL, exp_need};
use crate::help::HelpMarks;
use crate::movement::StepQueue;
use crate::output::new_frame;
use crate::player::{CharacterSave, Player};
use crate::rebirth::Boons;
use crate::stats::Stats;
use crate::status::Statuses;
use crate::travel::Visited;
use crate::vitals::Regen;
use crate::world::{NO_SLOT, World};
use crate::zone::{Zone, home_of, zone_at};

/// 나간 사람의 [`Limits`]를 기억하는 시간. 가장 긴 제한인 필살기의 재사용보다 짧으면 안 된다.
pub(crate) const REMEMBER_TICKS: u32 = 180 * TICKS_PER_SEC;

/// 너무 자주 하지 못하게 막는 상태. 나갔다 바로 들어와도 이어진다.
#[derive(Default)]
struct Limits {
    chat: ChatLimiter,
    /// [`StepQueue::ready_at`]
    step_ready_at: u64,
    cooldowns: Cooldowns,
    /// [`Regen::hp_from`]
    regen_hp_from: u32,
    travelled_at: Option<u32>,
}

/// 이름으로 찾는 표. 이름은 대소문자를 가리지 않는다.
#[derive(Default)]
pub(crate) struct Names {
    /// 접속해 있는 사람의 번호.
    online: HashMap<String, u16>,
    /// 방금 나간 사람마다, 나간 틱과 제한 상태.
    departed: HashMap<String, (u32, Limits)>,
}

impl Names {
    /// 오래전에 나간 사람을 잊는다.
    pub fn forget_old(&mut self, now: u32) {
        self.departed
            .retain(|_, (at, _)| now - *at < REMEMBER_TICKS);
    }

    #[cfg(test)]
    pub fn remembers_nobody(&self) -> bool {
        self.departed.is_empty()
    }
}

/// 이름을 비교할 때 쓰는 모양.
pub(crate) fn name_key(name: &str) -> String {
    name.to_lowercase()
}

impl World {
    /// 캐릭터를 맵에 넣고 번호를 돌려준다. 자리가 없으면 `None`.
    pub fn join(&mut self, save: CharacterSave) -> Option<u16> {
        let slot = self.free_slots.pop()?;
        let id = self.ids.take().expect("more ids than slots");
        let level = save.level.clamp(1, MAX_LEVEL);
        let boons = Boons::restore(save.boons);
        let bag = Bag::restore(save.items, save.next_uid, level, &boons);
        let stats = Stats::of(level, &bag, &boons);
        let died = save.hp == 0;
        let pos = match save.pos {
            // 쓰러진 채 나갔다 와도 깨어나는 곳은 같다.
            Some(pos) if died && pos.is_on_map() => self.spawn_in(home_of(pos)),
            Some(pos) if self.map.is_walkable(pos) => pos,
            _ => self.spawn_in(Zone::HOME),
        };

        let key = name_key(&save.name);
        let limits = self.names.departed.remove(&key);
        let limits = limits.map_or_else(Limits::default, |(_, limits)| limits);
        self.names.online.insert(key, id);
        self.talk_resumes(&save.name);

        let potion_max = self.data.shop.potion.max;
        let mut player = Player {
            id,
            name: save.name,
            level,
            exp: match level {
                MAX_LEVEL => 0,
                _ => save.exp.min(exp_need(level) - 1),
            },
            stats,
            hp: save.hp.min(stats.max_hp),
            mp: save.mp.min(stats.max_mp),
            guest: save.guest,
            admin: save.admin,
            pos,
            dir: save.dir,
            gold: save.gold,
            hp_potion: save.hp_potion.min(potion_max),
            mp_potion: save.mp_potion.min(potion_max),
            shown_weapon: (bag.hand().item, bag.hand().plus),
            shown_gear: bag.dress(),
            look: save.look,
            looked_at: None,
            bag,
            focus: FocusTrack::restore(save.focus, level, &boons),
            boons,
            steps: StepQueue::new(limits.step_ready_at),
            moved_at: None,
            settle_at: None,
            visited: Visited::restore(save.visited, zone_at(pos)),
            travelled_at: limits.travelled_at,
            chat: limits.chat,
            muted_until: 0,
            blocked: Blocklist::restore(save.blocked),
            cooldowns: limits.cooldowns,
            regen: Regen::new(self.tick, limits.regen_hp_from),
            statuses: Statuses::default(),
            helped_by: HelpMarks::default(),
            revive_at: None,
            sent_stats: None,
            out: new_frame(),
        };
        if died {
            player.fill();
        }
        self.players[usize::from(slot)] = Some(player);
        self.slot_of[usize::from(id)] = slot;
        self.grid.insert(slot, pos);
        self.refresh_now.push(slot);
        self.greet(slot);
        Some(id)
    }

    /// 접속한 사람에게 가장 먼저 보내는 것들. 순서는 약속되어 있다.
    fn greet(&mut self, slot: u16) {
        // 다음 틱의 프레임에 실려 간다.
        let sent_at = self.tick + 1;
        let map_hash = self.map.hash();
        let boss_news = self.boss_news(slot);
        let player = self.player_mut(slot);
        player.send(&ServerMsg::Welcome {
            version: PROTOCOL_VERSION,
            self_id: player.id,
            map_hash,
            x: player.pos.x,
            y: player.pos.y,
            dir: player.dir,
            guest: player.guest,
            admin: player.admin,
            look: player.look.bits(),
            name: player.name.clone(),
        });
        player.send_stats_if_changed();
        player.send(&player.bag.msg());
        player.send(&player.focus.msg());
        player.send(&player.boons.msg());
        player.send(&player.blocked.msg());
        player.send(&player.visited.msg());
        for msg in player.cooldowns.left(sent_at) {
            player.send(&msg);
        }
        for msg in &boss_news {
            player.send(msg);
        }
    }

    /// 캐릭터를 맵에서 빼고 저장할 상태를 돌려준다.
    pub fn leave(&mut self, id: u16) -> Option<CharacterSave> {
        let slot = self.slot(id)?;
        let player = self.players[usize::from(slot)].take()?;
        self.grid.remove(slot, player.pos);
        self.views.remove_viewer(slot);
        self.monsters.views.remove_viewer(slot);
        self.monsters.forget_player(id);
        self.forget_caster(id);
        self.events.forget_player(slot);
        self.views.remove_target(slot, |viewer| {
            if let Some(viewer) = &mut self.players[usize::from(viewer)] {
                viewer.send(&ServerMsg::Leave { ids: vec![id] });
            }
        });
        self.slot_of[usize::from(id)] = NO_SLOT;
        self.free_slots.push(slot);
        self.ids.give_back(id);
        let save = player.save();
        let limits = Limits {
            step_ready_at: player.steps.ready_at(),
            chat: player.chat,
            cooldowns: player.cooldowns.carried_over(),
            regen_hp_from: player.regen.hp_from,
            travelled_at: player.travelled_at,
        };
        let key = name_key(&player.name);
        if self.names.online.get(&key) == Some(&id) {
            self.names.online.remove(&key);
        }
        self.talk_pauses(&player.name);
        self.names.departed.insert(key, (self.tick, limits));
        Some(save)
    }

    /// 탈퇴해서 나간 사람의 말, 대기 시간, 보스 점수를 잊는다. 같은 닉네임을 새로 쓰는 사람이
    /// 물려받지 않게 한다.
    pub fn forget_withdrawn(&mut self, name: &str) {
        let key = name_key(name);
        self.talks.forget(&key);
        self.names.departed.remove(&key);
        self.boss.forget_points(&key);
    }

    /// 지금 저장할 상태.
    pub fn save(&self, id: u16) -> Option<CharacterSave> {
        Some(self.player(self.slot(id)?).save())
    }

    /// 접속해 있는 사람을 이름으로 찾는다. 대소문자를 가리지 않는다.
    pub fn find(&self, name: &str) -> Option<u16> {
        self.names.online.get(&name_key(name)).copied()
    }

    pub fn name(&self, id: u16) -> Option<&str> {
        Some(self.player(self.slot(id)?).name.as_str())
    }

    /// 게스트가 가입했다.
    pub fn set_guest(&mut self, id: u16, guest: bool) {
        if let Some(slot) = self.slot(id) {
            self.player_mut(slot).guest = guest;
        }
    }

    /// 운영자 권한을 주거나 거둔다. 이미 보고 있던 사람에게는 다시 볼 때부터 표시된다.
    pub fn set_admin(&mut self, id: u16, admin: bool) {
        if let Some(slot) = self.slot(id) {
            self.player_mut(slot).admin = admin;
        }
    }
}

#[cfg(test)]
mod tests;
