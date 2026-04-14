use protocol::{ServerMsg, hit_kind, reject};

use crate::data::floor;
use crate::events::{Audience, Who};
use crate::map::Pos;
use crate::movement::SETTLE_TICKS;
use crate::output::Trace;
use crate::world::World;
use crate::zone::zone_at;

/// 아직 때릴 수 없을 때 온 요청을 기다려 주는 틱 수.
const WAIT_TICKS: u32 = 2;
/// 대상이 최근 이만큼 안에 움직였으면 사거리를 1칸 더 봐준다.
const LAG_TICKS: u32 = 3;

/// `Cooldown.skill`에서 무기 교체를 뜻하는 번호. 스킬은 1부터다.
pub(crate) const SWAP: u8 = 0;

/// 다시 할 수 있는 때와, 그때를 기다리는 요청.
#[derive(Default)]
pub(crate) struct Cooldowns {
    /// 다음 기본 공격.
    attack_at: u32,
    /// 스킬을 쓴 뒤 다른 스킬과 기본 공격이 모두 쉬는 때.
    rest_until: u32,
    /// 이 틱부터는 싸우는 중이 아니다.
    pub calm_at: u32,
    /// `Cooldown.skill`의 번호마다 다시 쓸 수 있는 때. 지난 것은 남아 있을 수 있다.
    ready_at: Vec<(u8, u32)>,
    /// 기본 공격의 대상.
    attack: Option<u16>,
    /// 스킬 번호와 대상. 어떤 스킬이든 하나만 기다린다.
    skill: Option<(u8, u16)>,
}

impl Cooldowns {
    /// 기다리던 요청은 버리고 시각만 이어받는다.
    pub fn carried_over(self) -> Self {
        Self {
            attack: None,
            skill: None,
            ..self
        }
    }

    /// 스킬, 무기 교체, 물약의 재사용 대기가 끝났는지.
    pub fn is_ready(&self, id: u8, now: u32) -> bool {
        self.ready_at(id) <= now
    }

    fn ready_at(&self, id: u8) -> u32 {
        let found = self.ready_at.iter().find(|(own, _)| *own == id);
        found.map_or(0, |&(_, at)| at)
    }

    /// `until`까지 다시 쓰지 못하게 한다.
    pub fn start(&mut self, id: u8, now: u32, until: u32) {
        self.ready_at.retain(|&(own, at)| own != id && at > now);
        self.ready_at.push((id, until));
    }

    /// 다른 스킬과 기본 공격을 `until`까지 모두 쉬게 한다.
    pub fn rest(&mut self, until: u32) {
        self.rest_until = self.rest_until.max(until);
    }

    fn attack_ready(&self) -> u32 {
        self.attack_at.max(self.rest_until)
    }

    fn skill_ready(&self, id: u8) -> u32 {
        self.ready_at(id).max(self.rest_until)
    }

    /// `now`에 처리할 요청을 받는다. 너무 이르거나 이미 기다리는 요청이 있으면 `false`.
    fn ask_attack(&mut self, target: u16, now: u32) -> bool {
        let accepted = self.attack.is_none() && self.attack_ready() <= now + WAIT_TICKS;
        if accepted {
            self.attack = Some(target);
        }
        accepted
    }

    fn ask_skill(&mut self, id: u8, target: u16, now: u32) -> bool {
        let accepted = self.skill.is_none() && self.skill_ready(id) <= now + WAIT_TICKS;
        if accepted {
            self.skill = Some((id, target));
        }
        accepted
    }

    fn take_attack(&mut self, now: u32) -> Option<u16> {
        self.attack
            .take_if(|_| self.attack_at.max(self.rest_until) <= now)
    }

    fn take_skill(&mut self, now: u32) -> Option<(u8, u16)> {
        let (id, _) = self.skill?;
        if self.skill_ready(id) > now {
            return None;
        }
        self.skill.take()
    }

    /// 기다리던 요청을 버린다.
    pub fn cancel(&mut self) {
        self.attack = None;
        self.skill = None;
    }

    /// `now`에 아직 남은 재사용 대기들.
    pub fn left(&self, now: u32) -> Vec<ServerMsg> {
        let running = self.ready_at.iter().filter(|(_, at)| *at > now);
        running
            .map(|&(skill, at)| ServerMsg::Cooldown {
                skill,
                ms: (at - now) * crate::TICK_MS as u32,
            })
            .collect()
    }
}

/// `reject`의 이유.
pub(crate) type Refusal = u8;

/// 몬스터를 때리는 한 대.
#[derive(Clone, Copy)]
pub(crate) struct Blow {
    /// 때린 무기의 종류. 비는 부른 무기의 것이라 손에 든 것과 다를 수 있다.
    pub weapon: u8,
    /// 방어력을 빼기 전의 공격력.
    pub power: u32,
    /// `hit_kind`.
    pub kind: u8,
}

impl World {
    /// 기본 공격 요청. 다음 틱에 걸음을 처리한 뒤 판정한다.
    pub(crate) fn ask_attack(&mut self, slot: u16, target: u16) {
        let now = self.tick + 1;
        let player = self.player_mut(slot);
        if !player.is_dead() && !player.cooldowns.ask_attack(target, now) {
            self.refuse(slot, reject::COOLDOWN);
        }
    }

    /// 스킬 요청. 다음 틱에 걸음을 처리한 뒤 판정한다.
    pub(crate) fn ask_skill(&mut self, slot: u16, skill: u8, target: u16) {
        let now = self.tick + 1;
        let known = self.data.skill(skill).is_some();
        let player = self.player_mut(slot);
        if player.is_dead() {
            return;
        }
        if !known {
            self.refuse(slot, reject::SKILL_LOCKED);
        } else if !player.cooldowns.ask_skill(skill, target, now) {
            self.refuse(slot, reject::COOLDOWN);
        }
    }

    pub(crate) fn refuse(&mut self, slot: u16, code: Refusal) {
        self.player_mut(slot).send(&ServerMsg::Reject { code });
    }

    pub(crate) fn run_actions(&mut self) {
        let now = self.tick;
        for slot in 0..self.players.len() as u16 {
            let Some(player) = &mut self.players[usize::from(slot)] else {
                continue;
            };
            if player.steps.is_held(now) {
                continue;
            }
            if let Some(target) = player.cooldowns.take_attack(now)
                && let Err(code) = self.strike(slot, target)
            {
                self.refuse(slot, code);
            }
            let cooldowns = &mut self.player_mut(slot).cooldowns;
            if let Some((skill, target)) = cooldowns.take_skill(now)
                && let Err(code) = self.cast(slot, skill, target)
            {
                self.refuse(slot, code);
            }
        }
    }

    /// 기본 공격.
    fn strike(&mut self, slot: u16, target: u16) -> Result<(), Refusal> {
        let now = self.tick;
        self.check_outside_town(slot)?;
        let player = self.player(slot);
        let weapon = player.bag.weapon();
        let blow = Blow {
            weapon: weapon.id,
            power: player.atk(),
            kind: hit_kind::NORMAL,
        };
        let interval = player.statuses.attack_ticks(weapon.attack_ticks);
        let monster = self.aim(slot, target, weapon.range)?;

        self.player_mut(slot).cooldowns.attack_at = now + interval;
        self.face(slot, self.monsters.all[usize::from(monster)].pos);
        self.fought(slot);
        self.hurt_monster(slot, monster, blow);
        Ok(())
    }

    pub(crate) fn check_outside_town(&self, slot: u16) -> Result<(), Refusal> {
        match zone_at(self.player(slot).pos).is_safe() {
            true => Err(reject::NOT_IN_TOWN),
            false => Ok(()),
        }
    }

    /// `target`이 `range` 안에서 때릴 수 있는 몬스터면 그 자리 번호.
    pub(crate) fn aim(&self, slot: u16, target: u16, range: u8) -> Result<u16, Refusal> {
        let found = self.monsters.find(target).ok_or(reject::NOT_FOUND)?;
        let monster = &self.monsters.all[usize::from(found)];
        if !monster.can_be_hurt() {
            return Err(reject::NOT_FOUND);
        }
        self.check_reach(slot, monster.pos, monster.moved_at, range)?;
        Ok(found)
    }

    /// `at`에 있는 대상이 사거리 안인지. 화면에는 조금 늦게 보이므로 방금 움직인 대상은 봐준다.
    pub(crate) fn check_reach(
        &self,
        slot: u16,
        at: Pos,
        moved_at: Option<u32>,
        range: u8,
    ) -> Result<(), Refusal> {
        let lag = moved_at.is_some_and(|moved| self.tick - moved <= LAG_TICKS);
        match self.player(slot).pos.distance(at) <= range + u8::from(lag) {
            true => Ok(()),
            false => Err(reject::OUT_OF_RANGE),
        }
    }

    /// `to` 쪽을 본다.
    pub(crate) fn face(&mut self, slot: u16, to: Pos) {
        let now = self.tick;
        let player = self.player_mut(slot);
        if let Some(dir) = player.pos.toward(to).filter(|&dir| dir != player.dir) {
            player.dir = dir;
            player.settle_at = Some(now + SETTLE_TICKS);
            self.traces[usize::from(slot)] = Trace::moved(player.id, player.pos, dir);
        }
    }

    /// 몬스터를 때린다. 실제로 깎은 체력을 돌려준다.
    pub(crate) fn hurt_monster(&mut self, slot: u16, target: u16, blow: Blow) -> u32 {
        if target == self.boss.slot {
            self.fight_boss(slot, blow.weapon);
        }
        let amount = self.wound_of(target, blow);
        self.wound(slot, target, amount, blow.kind)
    }

    /// `blow`가 `target`의 방어력을 넘어 깎는 체력.
    pub(crate) fn wound_of(&self, target: u16, blow: Blow) -> u32 {
        let monster = &self.monsters.all[usize::from(target)];
        let def = monster.statuses.def(self.data.monsters[monster.kind].def);
        blow.power.saturating_sub(def.into()).max(1)
    }

    /// 여러 번 때리는 스킬이 이미 쓰러뜨린 몬스터를 마저 때린 것을 알린다. 숫자로만 보이고
    /// 아무것도 달라지지 않으므로 깎은 체력은 0이다.
    pub(crate) fn strike_fallen(&mut self, slot: u16, target: u16, amount: u32, kind: u8) -> u32 {
        let msg = ServerMsg::Hit {
            src: self.player(slot).id,
            dst: self.monsters.all[usize::from(target)].id,
            amount,
            kind,
            hp_pct: 0,
        };
        let audience = Audience::Seeing(Who::Player(slot), Who::Monster(target));
        self.events.push(audience, msg);
        0
    }

    /// 방어력과 상관없이 `amount`만큼 다치게 한다. 실제로 깎은 체력을 돌려준다.
    pub(crate) fn wound(&mut self, slot: u16, target: u16, amount: u32, kind: u8) -> u32 {
        let src = self.player(slot).id;
        let monster = &mut self.monsters.all[usize::from(target)];
        // 이어 때리는 사이에 이미 쓰러졌을 수 있다.
        if !monster.can_be_hurt() {
            return 0;
        }
        let before = monster.hp_pct();
        // 보상은 실제로 깎은 체력으로 나눈다.
        let dealt = amount.min(monster.hp);
        monster.hp -= dealt;
        monster.blame(src, dealt);
        let (alive, hp_pct) = (monster.hp > 0, monster.hp_pct());
        let msg = ServerMsg::Hit {
            src,
            dst: monster.id,
            amount,
            kind,
            hp_pct,
        };
        let audience = if alive && target == self.boss.slot {
            // 나머지 사람에게는 `run_boss`가 달라진 체력만 알린다.
            self.boss.hp_moved |= hp_pct != before;
            Audience::seeing(Who::Player(slot))
        } else {
            Audience::Seeing(Who::Player(slot), Who::Monster(target))
        };
        self.events.push(audience, msg);
        if alive {
            self.provoke(target, src);
        } else {
            self.kill(target);
        }
        dealt
    }

    /// 몬스터가 죽었다.
    fn kill(&mut self, slot: u16) {
        let monster = &mut self.monsters.all[usize::from(slot)];
        let id = monster.id;
        let kind = &self.data.monsters[monster.kind];
        let damage = std::mem::take(&mut monster.damage);

        self.events.push(
            Audience::seeing(Who::Monster(slot)),
            ServerMsg::Death { id },
        );
        let wait = self.monsters.wait(slot, kind);
        self.monsters.remove(slot, self.tick + wait);
        self.ids.give_back(id);
        if kind.is_boss() {
            return self.boss_falls();
        }
        let helpers = self.helpers_of(slot, &damage);
        self.pay_out(kind, damage, &helpers);
    }
}

/// 스킬 위력을 곱한 공격력(내림).
pub(crate) fn boosted(atk: u32, power: f64) -> u32 {
    floor(f64::from(atk) * power)
}

#[cfg(test)]
mod tests;
