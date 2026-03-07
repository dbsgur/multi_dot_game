use crate::data::GameData;
use crate::player::WEAPON_KINDS;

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
}
