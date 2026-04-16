use protocol::ServerMsg;

use crate::bag::Bag;
use crate::data::item::{Item, ItemKind};
use crate::data::{GameData, floor};
use crate::events::{Audience, Who};
use crate::player::Player;
use crate::rebirth::Boons;
use crate::world::World;

/// 레벨, 손에 든 무기, 낀 장비로 정해지는 능력치.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stats {
    pub max_hp: u32,
    pub max_mp: u16,
    pub atk: u32,
    pub def: u16,
}

impl Stats {
    /// `내림((기본 + 레벨당 × 레벨) × 무기 배율) + 장비`. 손에 들지 않은 무기는 더하지 않는다.
    /// 마지막에 최대 체력과 방어력, 최대 마력에는 환생한 횟수만큼을, 공격력에는 손에 든 무기의 은혜를
    /// 곱한다(내림).
    pub fn of(level: u8, bag: &Bag, boons: &Boons) -> Self {
        let data = GameData::load();
        let (base, weapon) = (&data.weapons.base, bag.weapon());
        let at = |[start, per_level]: [f64; 2], scale: f64| {
            floor((start + per_level * f64::from(level)) * scale)
        };
        let bare = Self {
            max_hp: at(base.hp, weapon.hp),
            max_mp: at(base.mp, weapon.mp) as u16,
            atk: at(base.atk, weapon.atk),
            def: at(base.def, weapon.def) as u16,
        };
        let sum = bag.worn().fold(bare, |sum, stack| {
            let gear = data.item(stack.item).expect("the bag holds known items");
            let gear = gear.stats(stack.plus);
            Self {
                max_hp: sum.max_hp + gear.max_hp,
                max_mp: sum.max_mp.saturating_add(gear.max_mp),
                atk: sum.atk + gear.atk,
                def: sum.def.saturating_add(gear.def),
            }
        });
        let grown = |sum: u32, percent: u32| u64::from(sum) * u64::from(percent) / 100;
        let (body, power) = (boons.body_percent(), boons.power_percent(weapon.id));
        let mp = grown(sum.max_mp.into(), boons.mp_percent());
        // 끝까지 강화한 것을 모두 더해도 수만이라, 65,535번 환생해도 체력과 공격력은 4바이트에 들어간다.
        Self {
            max_hp: grown(sum.max_hp, body) as u32,
            max_mp: mp.min(u16::MAX.into()) as u16,
            atk: grown(sum.atk, power) as u32,
            def: grown(sum.def.into(), body).min(u16::MAX.into()) as u16,
        }
    }
}

impl Item {
    /// 강화를 더한 능력치. 무기의 공격력과 갑옷의 방어력은 강화할 때마다 적어도 1 오른다.
    pub fn stats(&self, plus: u16) -> Stats {
        let rules = &GameData::load().shop.enhance;
        let raise = |base: u16, least: u32| rules.raise(base, least, plus);
        let least = |main: bool| if main { rules.main_min } else { 0 };
        // 끝까지 강화해도 2바이트에 드는 것은 표를 읽을 때 확인했다.
        let small = |stat: u32| stat.min(u16::MAX.into()) as u16;
        Stats {
            max_hp: raise(self.hp, 0),
            max_mp: small(raise(self.mp, 0)),
            atk: raise(self.atk, least(matches!(self.kind, ItemKind::Weapon(_)))),
            def: small(raise(self.def, least(self.kind == ItemKind::Armor))),
        }
    }
}

/// 최대치가 바뀌어도 비율을 지킨다(내림).
fn keep_ratio(now: u32, old_max: u32, new_max: u32) -> u32 {
    (u64::from(now) * u64::from(new_max) / u64::from(old_max).max(1)) as u32
}

impl Player {
    /// 능력치를 다시 계산하고 체력과 마력의 비율을 지킨다.
    fn refresh_stats(&mut self) {
        let new = Stats::of(self.level, &self.bag, &self.boons);
        let old = std::mem::replace(&mut self.stats, new);
        self.mp = keep_ratio(self.mp.into(), old.max_mp.into(), self.stats.max_mp.into()) as u16;
        if !self.is_dead() {
            self.hp = keep_ratio(self.hp, old.max_hp, self.stats.max_hp).max(1);
        }
    }
}

impl World {
    /// 낀 장비나 그 강화 수치를 바꾼 뒤에 부른다. 능력치를 맞추고, 손에 든 무기나 낀 갑옷, 장신구가
    /// 달라졌으면 알린다.
    pub(crate) fn gear_changed(&mut self, slot: u16) {
        let player = self.player_mut(slot);
        let before = (player.hp, player.hp_pct());
        player.refresh_stats();
        let id = player.id;
        let hand = player.bag.hand();
        let (item, plus) = (hand.item, hand.plus);
        let shown = std::mem::replace(&mut player.shown_weapon, (item, plus));
        if shown != (item, plus) {
            self.events.push(
                Audience::seeing(Who::Player(slot)),
                ServerMsg::Weapon { id, item, plus },
            );
        }
        let player = self.player_mut(slot);
        let (armor, accessory) = player.bag.dress();
        let shown = std::mem::replace(&mut player.shown_gear, (armor, accessory));
        if shown != (armor, accessory) {
            let gear = ServerMsg::Gear {
                id,
                armor,
                accessory,
            };
            self.events.push(Audience::seeing(Who::Player(slot)), gear);
        }
        self.show_recovery(slot, slot, before);
    }
}

#[cfg(test)]
mod tests {
    use protocol::{ItemStack, slot};

    use super::*;

    fn wearing(items: &[(u8, u8, u8)]) -> Bag {
        let items = items
            .iter()
            .zip(1..)
            .map(|(&(item, plus, slot), uid)| ItemStack {
                uid,
                item,
                plus: plus.into(),
                slot,
            });
        Bag::restore(items.collect(), 100, 30, &Boons::default())
    }

    /// 은혜가 없는 사람의 능력치.
    fn plain(level: u8, bag: &Bag) -> Stats {
        Stats::of(level, bag, &Boons::default())
    }

    fn numbers(stats: Stats) -> [u32; 4] {
        let Stats {
            max_hp,
            max_mp,
            atk,
            def,
        } = stats;
        [max_hp, max_mp.into(), atk, def.into()]
    }

    #[test]
    fn stats_are_level_times_weapon_plus_gear() {
        // 1레벨 언월도: (59, 34, 10.1, 1.7) × (1.05, 1, 1, 1) + 나무 언월도 4.
        let bag = wearing(&[(1, 0, slot::MAIN)]);
        assert_eq!(numbers(plain(1, &bag)), [61, 34, 14, 1]);
        // 30레벨 큰 방패: (320, 150, 71, 22) × (1.5, 1, 0.85, 1.8) + 서리 대방패, 솜털, 비늘.
        let bag = wearing(&[
            (23, 0, slot::MAIN),
            (59, 0, slot::ARMOR),
            (65, 0, slot::ACCESSORY),
        ]);
        assert_eq!(
            numbers(plain(30, &bag)),
            [480 + 90 + 100, 150, 60 + 18 + 15, 39 + 14 + 18]
        );
    }

    #[test]
    fn every_weapon_grows_as_it_always_has() {
        let data = GameData::load();
        // 처음 무기만 든 1, 15, 30레벨의 (체력, 마력, 공격력, 방어력).
        let table: [[[u32; 4]; 3]; 9] = [
            [[61, 34, 14, 1], [194, 90, 43, 11], [336, 150, 75, 22]],
            [[59, 34, 15, 1], [185, 90, 47, 10], [320, 150, 82, 19]],
            [[59, 34, 13, 1], [185, 90, 39, 10], [320, 150, 67, 19]],
            [[88, 34, 11, 5], [277, 90, 36, 22], [480, 150, 63, 41]],
            [[73, 34, 12, 3], [231, 90, 38, 17], [400, 150, 66, 31]],
            [[47, 40, 12, 1], [148, 108, 37, 6], [256, 180, 65, 13]],
            [[50, 34, 11, 1], [157, 90, 34, 8], [272, 150, 57, 15]],
            [[53, 57, 14, 1], [166, 136, 43, 10], [288, 220, 75, 19]],
            [[79, 44, 12, 1], [218, 117, 38, 12], [367, 195, 66, 24]],
        ];
        for (weapon, rows) in (1..).zip(table) {
            let bag = wearing(&[(data.starter(weapon).id, 0, slot::MAIN)]);
            let real = [1, 15, 30].map(|level| numbers(plain(level, &bag)));
            assert_eq!(real, rows, "{weapon}");
        }
    }

    #[test]
    fn the_spare_weapon_and_the_bag_add_nothing() {
        let alone = wearing(&[(1, 0, slot::MAIN)]);
        let loaded = wearing(&[
            (1, 0, slot::MAIN),
            (12, 10, slot::SPARE),
            (65, 0, slot::BAG),
        ]);
        assert_eq!(plain(30, &alone), plain(30, &loaded));
    }

    #[test]
    fn enhancing_raises_the_main_stat_by_at_least_one() {
        let data = GameData::load();
        for item in data.items() {
            let mut last = numbers(item.stats(0));
            assert_eq!(last, [item.hp, item.mp, item.atk, item.def].map(u32::from));
            for plus in 1..=data.shop.enhance.max {
                let next = numbers(item.stats(plus));
                assert!(next.iter().zip(last).all(|(now, before)| *now >= before));
                match item.kind {
                    ItemKind::Weapon(_) => assert!(next[2] > last[2], "{}", item.id),
                    ItemKind::Armor => assert!(next[3] > last[3], "{}", item.id),
                    ItemKind::Accessory => {}
                }
                last = next;
            }
        }
        let stats = |id: u8, plus| numbers(data.item(id).unwrap().stats(plus));
        // 나무 대방패(공격력 3, 방어력 2): 공격력은 1씩, 방어력은 올림(16% × 강화).
        assert_eq!(stats(19, 3), [0, 0, 6, 3]);
        assert_eq!(stats(19, 7), [0, 0, 10, 4]);
        // 서리 오브(공격력 23, 마력 50).
        assert_eq!(stats(47, 10), [0, 90, 42, 0]);
        // 도토리 목걸이는 주된 능력치가 없어 모두 비율로만 오른다.
        assert_eq!(stats(61, 1), [22, 0, 4, 0]);
    }

    #[test]
    fn ratio_is_kept_rounding_down() {
        assert_eq!(keep_ratio(50, 100, 67), 33);
        assert_eq!(keep_ratio(100, 100, 67), 67);
        assert_eq!(keep_ratio(0, 100, 67), 0);
        assert_eq!(keep_ratio(65_000, 65_000, 65_535), 65_535);
    }
}
