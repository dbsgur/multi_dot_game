use protocol::{ServerMsg, boon, reject, slot};

use crate::combat::Refusal;
use crate::data::GameData;
use crate::data::skill::Skill;
use crate::events::{Audience, Who};
use crate::growth::MAX_LEVEL;
use crate::player::WEAPON_KINDS;
use crate::world::World;
use crate::zone::{Zone, zone_at};

/// 환생하며 고른 은혜의 횟수. 무기마다의 것은 무기 번호 순서다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Boons {
    /// 무기 칸과 함께 전념할 수 있는 무기.
    pub slots: u8,
    /// 이동 속도.
    pub speed: u8,
    /// 스킬 재사용 시간.
    pub cooldowns: [u8; WEAPON_KINDS as usize],
    /// 공격력.
    pub powers: [u16; WEAPON_KINDS as usize],
}

fn index_of(weapon: u8) -> usize {
    usize::from(weapon) - 1
}

impl Boons {
    /// 저장된 상태. 끝이 있는 것은 고를 수 있는 데까지만 남긴다.
    pub(crate) fn restore(saved: Self) -> Self {
        let rules = &GameData::load().rebirth;
        Self {
            slots: saved.slots.min(rules.max_slots),
            speed: saved.speed.min(rules.max_speed()),
            ..saved
        }
    }

    /// 환생한 횟수. 따로 세면 은혜와 어긋날 수 있어 언제나 은혜를 더해 구한다.
    pub(crate) fn rebirths(&self) -> u16 {
        let cooldowns = self.cooldowns.map(u32::from).iter().sum::<u32>();
        let powers = self.powers.map(u32::from).iter().sum::<u32>();
        let all = u32::from(self.slots) + u32::from(self.speed) + cooldowns + powers;
        all.min(u16::MAX.into()) as u16
    }

    /// 레벨 제한이 `gear_level`인 장비를 `level`인 사람이 낄 수 있는지.
    /// 환생한 적이 있으면 제한을 받지 않아, 1레벨로 돌아가도 끼던 것을 그대로 낀다.
    pub(crate) fn lets_wear(&self, level: u8, gear_level: u8) -> bool {
        gear_level <= level || self.rebirths() > 0
    }

    /// `boon`을 하나 더 골랐을 때. `weapon`은 무기마다 고르는 은혜가 아니면 0이어야 한다.
    fn with_one_more(self, boon: u8, weapon: u8) -> Result<Self, Refusal> {
        let data = GameData::load();
        let mut next = self;
        match (boon, weapon) {
            (boon::SLOT, 0) => next.slots = (next.slots + 1).min(data.rebirth.max_slots),
            (boon::SPEED, 0) => next.speed = (next.speed + 1).min(data.rebirth.max_speed()),
            (boon::COOLDOWN, 1..=WEAPON_KINDS) => {
                let times = &mut next.cooldowns[index_of(weapon)];
                *times = times.saturating_add(1);
                let mut skills = data.skills_of(weapon);
                if !skills.any(|skill| next.cooldown_ms(skill) < self.cooldown_ms(skill)) {
                    return Err(reject::MAX_BOON);
                }
            }
            (boon::POWER, 1..=WEAPON_KINDS) => {
                let times = &mut next.powers[index_of(weapon)];
                *times = times.saturating_add(1);
                // 공격력은 끝이 없다. 더 셀 수 없게 되어도 막지는 않는다.
                return Ok(next);
            }
            _ => return Err(reject::NOT_FOUND),
        }
        match next == self {
            true => Err(reject::MAX_BOON),
            false => Ok(next),
        }
    }

    /// 무기를 끼울 수 있게 열려 있는 칸인지. 추가 칸이 아니면 언제나 열려 있다.
    pub(crate) fn opens(&self, slot: u8) -> bool {
        slot < slot::EXTRA + self.slots
    }

    /// 한 구간에 함께 전념할 수 있는 무기의 수.
    pub(crate) fn most_focused(&self) -> u32 {
        1 + u32::from(self.slots)
    }

    /// 한 칸 걷는 데 걸리는 시간.
    pub(crate) fn step_ms(&self) -> u16 {
        GameData::load().rebirth.step_ms[usize::from(self.speed)]
    }

    /// `weapon`을 손에 들었을 때 공격력에 곱하는 비율(%).
    pub(crate) fn power_percent(&self, weapon: u8) -> u32 {
        100 + GameData::load().rebirth.atk_percent * u32::from(self.powers[index_of(weapon)])
    }

    /// 환생한 횟수만큼 최대 체력과 방어력에 곱하는 비율(%).
    pub(crate) fn body_percent(&self) -> u32 {
        100 + GameData::load().rebirth.body_percent * u32::from(self.rebirths())
    }

    /// 환생한 횟수만큼 최대 마력에 곱하는 비율(%). 끝이 있다.
    pub(crate) fn mp_percent(&self) -> u32 {
        let rules = &GameData::load().rebirth;
        let more = rules.mp_percent * u32::from(self.rebirths());
        100 + more.min(rules.mp_max_percent)
    }

    /// `skill`을 다시 쓸 수 있을 때까지의 시간.
    pub(crate) fn cooldown_ms(&self, skill: &Skill) -> u32 {
        let rules = &GameData::load().rebirth;
        let times = u32::from(self.cooldowns[index_of(skill.weapon)]);
        let saved = rules.cooldown_step_ms.saturating_mul(times);
        skill.cooldown_ms.saturating_sub(saved)
    }

    pub(crate) fn msg(&self) -> ServerMsg {
        ServerMsg::Boons {
            slots: self.slots,
            speed: self.speed,
            cooldowns: self.cooldowns.to_vec(),
            powers: self.powers.to_vec(),
        }
    }
}

impl World {
    /// 1레벨로 돌아가고 은혜를 하나 얻는다. 어디에 서 있든 된다. 거절할 때는 아무것도 바꾸지 않는다.
    pub(crate) fn rebirth(&mut self, slot: u16, boon: u8, weapon: u8) -> Result<(), Refusal> {
        let player = self.player(slot);
        if player.level != MAX_LEVEL {
            return Err(reject::LEVEL_TOO_LOW);
        }
        let boons = player.boons.with_one_more(boon, weapon)?;

        let player = self.player_mut(slot);
        let before = (player.hp, player.hp_pct());
        // 가득 채워 두면 능력치가 바뀌어도 비율을 지키느라 새 최대치로 가득하다.
        player.fill();
        (player.level, player.exp) = (1, 0);
        // 장비는 끼고 있던 그대로다. 가방은 달라진 것이 없어도 다시 알린다.
        player.boons = boons;
        player.bag.tell_again();
        player.focus.start_over();
        player.cooldowns.cancel();
        let msg = ServerMsg::Reborn {
            id: player.id,
            rebirths: boons.rebirths(),
            step_ms: boons.step_ms(),
        };
        self.events.push(Audience::seeing(Who::Player(slot)), msg);
        self.events.push(Audience::Only(slot), boons.msg());
        self.gear_changed(slot);
        self.show_recovery(slot, slot, before);
        self.boss_forgets_weight(slot);
        // 새 삶은 처음 마을에서 시작한다. 사냥터나 다른 땅에서 환생했으면 그리로 옮긴다.
        if zone_at(self.player(slot).pos) != Zone::HOME {
            self.send_to(slot, Zone::HOME, self.tick + 1);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
