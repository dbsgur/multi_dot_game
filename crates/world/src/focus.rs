use protocol::ServerMsg;
use protocol::focus_band::{BROKEN, NONE};

use crate::data::skill::{Skill, Unlock};
use crate::data::weapon::FocusRules;
use crate::data::{GameData, ticks};
use crate::growth::MAX_LEVEL;
use crate::player::WEAPON_KINDS;
use crate::rebirth::Boons;
use crate::vitals::CALM_TICKS;
use crate::world::World;

/// 저장되는 전념 상태.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Focus {
    /// 무기 번호 순서로 쌓인 전념.
    pub counts: [u8; WEAPON_KINDS as usize],
    /// 이번 구간에 싸운 무기들. `protocol::focus_band`에 있는 값이다.
    pub band: u16,
}

/// 접속해 있는 사람의 전념.
pub(crate) struct FocusTrack {
    saved: Focus,
    /// 이 틱부터 싸운 것을 센다. 구간이 시작되기 전에 보낸 공격이 무기를 정하지 않게 한다.
    counted_from: u32,
    /// 마지막으로 `Focus`를 보낸 뒤에 바뀌었는지.
    changed: bool,
}

/// `level`이 전념을 세는 구간 안에 있는지. 구간은 붙어 있어 처음과 끝만 보면 된다.
fn in_band(rules: &FocusRules, level: u8) -> bool {
    (rules.first_level..MAX_LEVEL).contains(&level)
}

/// 구간이 끝나고 시작되는 레벨인지.
fn is_border(rules: &FocusRules, level: u8) -> bool {
    level == rules.first_level || level.is_multiple_of(rules.levels_per_band)
}

/// `Focus::band`에서 `weapon`의 자리.
fn bit(weapon: u8) -> u16 {
    1 << (weapon - 1)
}

fn rules() -> &'static FocusRules {
    &GameData::load().weapons.focus
}

impl FocusTrack {
    /// 저장된 상태. 다시 접속하면 구간의 첫 1초는 이미 지난 것으로 본다.
    pub fn restore(saved: Focus, level: u8, boons: &Boons) -> Self {
        let rules = rules();
        Self {
            saved: Focus {
                counts: saved.counts.map(|count| count.min(rules.max)),
                band: match saved.band {
                    band if band > BROKEN || !in_band(rules, level) => NONE,
                    band if band.count_ones() > boons.most_focused() => BROKEN,
                    band => band,
                },
            },
            counted_from: 0,
            changed: false,
        }
    }

    pub fn saved(&self) -> Focus {
        self.saved
    }

    /// `weapon`으로 싸웠다. `most`는 함께 전념할 수 있는 무기의 수.
    pub fn fought(&mut self, weapon: u8, level: u8, now: u32, most: u32) {
        if !in_band(rules(), level) || now < self.counted_from {
            return;
        }
        let band = self.saved.band;
        // 깨졌으면 모든 무기의 자리가 켜져 있다.
        if band & bit(weapon) != 0 {
            return;
        }
        self.saved.band = match band.count_ones() < most {
            true => band | bit(weapon),
            false => BROKEN,
        };
        self.changed = true;
    }

    /// 레벨이 하나 올라 `level`이 되었다. 구간의 끝이면 전념을 쌓고 새 구간을 시작한다.
    pub fn level_up(&mut self, level: u8, now: u32) {
        let rules = rules();
        if !is_border(rules, level) {
            return;
        }
        let band = std::mem::take(&mut self.saved.band);
        if band != BROKEN {
            for (weapon, count) in (1..).zip(&mut self.saved.counts) {
                let earned = band & bit(weapon) != 0 && *count < rules.max;
                *count += u8::from(earned);
            }
        }
        self.changed |= band != NONE;
        self.counted_from = now + ticks(rules.grace_ms);
    }

    /// 환생했다. 쌓인 전념은 남고 이번 구간만 비운다. 달라진 것이 없어도 다시 알린다.
    pub fn start_over(&mut self) {
        self.saved.band = NONE;
        self.changed = true;
    }

    /// `weapon`에 쌓인 전념.
    fn count(&self, weapon: u8) -> u8 {
        self.saved.counts[usize::from(weapon) - 1]
    }

    /// `level`인 사람에게 이 스킬이 열려 있는지.
    pub fn unlocks(&self, skill: &Skill, level: u8) -> bool {
        match skill.unlock {
            Unlock::Base => true,
            Unlock::Level(needed) => level >= needed,
            Unlock::Focus(needed) => self.count(skill.weapon) >= needed,
        }
    }

    /// `weapon`의 스킬 배율. `power`와 효과의 `value`에 곱한다.
    pub fn scale(&self, weapon: u8) -> f64 {
        1.0 + rules().power_per_band * f64::from(self.count(weapon))
    }

    pub fn msg(&self) -> ServerMsg {
        ServerMsg::Focus {
            counts: self.saved.counts.to_vec(),
            band: self.saved.band,
        }
    }

    /// 지난번에 물은 뒤로 바뀌었으면 보낼 `Focus`.
    pub fn take_news(&mut self) -> Option<ServerMsg> {
        std::mem::take(&mut self.changed).then(|| self.msg())
    }
}

impl World {
    /// 손에 든 무기로 싸웠다. 기본 공격이 나갔거나 스킬이 받아들여졌을 때 부른다.
    pub(crate) fn fought(&mut self, slot: u16) {
        let now = self.tick;
        let player = self.player_mut(slot);
        player.cooldowns.calm_at = now + CALM_TICKS;
        let weapon = player.bag.weapon().id;
        let most = player.boons.most_focused();
        player.focus.fought(weapon, player.level, now, most);
    }
}

#[cfg(test)]
mod tests {
    use protocol::reject;

    use super::*;
    use crate::growth::exp_need;
    use crate::world::testing::{Sim, refusals};

    const GLAIVE: u8 = 1;
    const KATANA: u8 = 2;
    const ORB: u8 = 8;
    const RABBIT: u8 = 1;

    /// 레벨마다 `weapons`로 차례로 싸우고 다음 레벨로 올린다. 레벨 하나에 100틱이 걸린다.
    fn band(track: &mut FocusTrack, levels: std::ops::Range<u8>, weapons: &[u8]) {
        for level in levels {
            let start = u32::from(level) * 100;
            for &weapon in weapons {
                track.fought(weapon, level, start + 50, 1);
            }
            track.level_up(level + 1, start + 99);
        }
    }

    fn fresh() -> FocusTrack {
        FocusTrack::restore(Focus::default(), 1, &Boons::default())
    }

    #[test]
    fn one_weapon_for_a_whole_band_earns_one_focus() {
        let mut track = fresh();
        band(&mut track, 1..5, &[KATANA, GLAIVE]);
        assert_eq!(track.saved(), Focus::default(), "5레벨 전에는 세지 않는다");
        band(&mut track, 5..10, &[GLAIVE]);
        assert_eq!((track.count(GLAIVE), track.saved().band), (1, NONE));
        band(&mut track, 10..19, &[ORB]);
        assert_eq!(track.saved().band, 128, "여덟째 무기의 비트");
        band(&mut track, 19..20, &[ORB]);
        assert_eq!((track.count(GLAIVE), track.count(ORB)), (1, 1));
        band(&mut track, 20..29, &[GLAIVE]);
        assert_eq!(track.count(GLAIVE), 1, "구간이 끝나야 쌓인다");
        band(&mut track, 29..30, &[GLAIVE]);
        assert_eq!(track.count(GLAIVE), 2);

        track.fought(KATANA, 30, 100_000, 1);
        assert_eq!(track.saved().band, NONE, "30레벨에는 구간이 없다");
    }

    #[test]
    fn a_second_weapon_breaks_only_that_band() {
        let mut track = fresh();
        band(&mut track, 5..9, &[GLAIVE]);
        track.fought(KATANA, 9, 1000, 1);
        assert_eq!(track.saved().band, BROKEN);
        track.fought(GLAIVE, 9, 1001, 1);
        assert_eq!(track.saved().band, BROKEN, "되돌릴 수 없다");
        track.level_up(10, 1002);
        assert_eq!(track.saved(), Focus::default());
        band(&mut track, 10..20, &[GLAIVE]);
        assert_eq!(track.count(GLAIVE), 1);
    }

    #[test]
    fn the_first_second_of_a_band_is_not_counted() {
        for level in [5, 10, 20] {
            let mut track = fresh();
            track.level_up(level, 100);
            track.fought(KATANA, level, 109, 1);
            assert_eq!(track.saved().band, NONE);
            track.fought(GLAIVE, level, 110, 1);
            assert_eq!(track.saved().band, bit(GLAIVE));
        }
        // 구간 중간의 레벨업은 세는 것을 멈추지 않는다.
        let mut track = fresh();
        track.level_up(7, 100);
        track.fought(GLAIVE, 7, 100, 1);
        assert_eq!(track.saved().band, bit(GLAIVE));
    }

    #[test]
    fn doing_nothing_or_jumping_over_a_band_earns_nothing() {
        let mut track = fresh();
        for level in 2..=30 {
            track.level_up(level, 0);
        }
        assert_eq!(track.saved(), Focus::default());
        assert!(track.take_news().is_none(), "바뀐 것이 없으면 조용하다");
    }

    #[test]
    fn impossible_saves_are_brought_into_range() {
        let odd = |band, level, slots| {
            let counts = [9; 9];
            let boons = Boons {
                slots,
                ..Boons::default()
            };
            FocusTrack::restore(Focus { counts, band }, level, &boons).saved()
        };
        assert_eq!(
            odd(BROKEN, 15, 0),
            Focus {
                counts: [6; 9],
                band: BROKEN
            }
        );
        let last = bit(WEAPON_KINDS);
        assert_eq!(odd(last, 5, 0).band, last);
        assert_eq!(odd(BROKEN + 1, 15, 7).band, NONE);
        assert_eq!(odd(last, 4, 0).band, NONE);
        assert_eq!(odd(last, 30, 0).band, NONE);

        // 함께 전념할 수 있는 것보다 많으면 깨진 것이다.
        let two = bit(KATANA) | last;
        assert_eq!([0, 1].map(|slots| odd(two, 15, slots).band), [BROKEN, two]);
    }

    #[test]
    fn skills_open_by_level_for_all_and_by_focus_for_one_weapon() {
        let data = GameData::load();
        let mut track = fresh();
        track.saved.counts[usize::from(KATANA) - 1] = 2;
        let open = |weapon: u8, level: u8| -> Vec<u8> {
            let ids = (weapon - 1) * 8 + 1..=weapon * 8;
            let skills = ids.map(|id| data.skill(id).unwrap());
            let open = skills.map(|skill| track.unlocks(skill, level));
            (0..).zip(open).filter(|x| x.1).map(|x| x.0).collect()
        };
        assert_eq!(open(GLAIVE, 1), [0, 1]);
        assert_eq!(open(GLAIVE, 9), [0, 1]);
        assert_eq!(open(GLAIVE, 10), [0, 1, 2]);
        assert_eq!(open(GLAIVE, 30), [0, 1, 2, 3, 4]);
        assert_eq!(open(KATANA, 20), [0, 1, 2, 3, 5, 6]);
        assert_eq!(track.scale(GLAIVE), 1.0);
        assert!((track.scale(KATANA) - 1.3).abs() < 1e-9);
    }

    #[test]
    fn fighting_and_levelling_up_are_told_and_saved() {
        let mut sim = Sim::with_monsters(&[(RABBIT, 91, 90)]);
        sim.hold_monsters();
        let id = sim.join_as("가", GLAIVE, 9, 90, 90);
        sim.advance();
        let target = sim.monster(0).id;
        let focus = |msgs: &[ServerMsg]| {
            let mut all = msgs.iter().filter_map(|msg| match msg {
                ServerMsg::Focus { counts, band } => Some((counts[0], *band)),
                _ => None,
            });
            let first = all.next();
            assert!(all.next().is_none(), "한 틱에 한 번만");
            first
        };

        sim.attack(id, 9999);
        let msgs = sim.tick(id);
        assert_eq!(refusals(&msgs), [reject::NOT_FOUND]);
        assert_eq!(focus(&msgs), None, "거절된 요청은 싸운 것이 아니다");
        sim.attack(id, target);
        assert_eq!(focus(&sim.tick(id)), Some((0, bit(GLAIVE))));
        sim.advance_by(20);
        sim.attack(id, target);
        assert_eq!(focus(&sim.tick(id)), None, "바뀔 때만 알린다");

        let slot = sim.world.slot(id).unwrap();
        sim.world.reward(slot, exp_need(9), 0, false);
        assert_eq!(focus(&sim.tick(id)), Some((1, NONE)));
        let save = sim.leave(id);
        assert_eq!(save.focus.counts[0], 1);
        let id = sim.join(save.clone());
        assert_eq!(focus(&sim.tick(id)), Some((1, NONE)), "접속하면 알려 준다");
        assert_eq!(sim.world.save(id).unwrap().focus, save.focus);
    }
}
