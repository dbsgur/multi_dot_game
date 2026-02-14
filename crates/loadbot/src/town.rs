//! 마을에서 하는 일. 사냥하는 봇의 볼일과, 하루 종일 마을에서 거래만 하는 봇.

use std::time::Duration;

use protocol::{ClientMsg, ItemStack, slot};
use rand::RngExt;
use rand::rngs::SmallRng;
use rand::seq::IteratorRandom;
use tokio::time::Instant;

use crate::arms::Arms;
use crate::behavior::Scene;
use crate::rules::{Goods, Item, Part, Rules, in_town};
use crate::walker::Walker;

/// 사냥하러 나갈 때 갖추는 체력 물약과 마력 물약.
const WANTED_POTIONS: [u8; 2] = [10, 5];
/// 볼일을 볼 때는 여기까지만 강화한다.
const WANTED_PLUS: u8 = 6;
/// 이만큼까지만 차단해 두고, 차면 하나를 푼다.
const MAX_BLOCKED: usize = 3;

/// 사냥하는 봇의 볼일: 좋은 것을 끼고, 나머지를 팔고, 모자란 것을 산다.
pub struct Errands {
    done: bool,
    /// 예비 무기도 갖추는지.
    wants_spare: bool,
}

impl Errands {
    pub fn new(wants_spare: bool) -> Self {
        Self {
            done: false,
            wants_spare,
        }
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    pub fn restart(&mut self) {
        self.done = false;
    }

    /// 다음 거래. 할 일이 없으면 끝낸 것으로 적고, 기다려야 하면 그냥 `None`이다.
    pub fn next(&mut self, scene: Scene<'_>, rng: &mut SmallRng) -> Option<ClientMsg> {
        if self.done {
            return None;
        }
        let gear = scene.own.gear();
        let better = gear.loose().find_map(|stack| {
            let to = self.improves(scene, stack)?;
            Some((stack.uid, to))
        });
        if let Some((uid, slot)) = better {
            // 싸운 지 얼마 안 됐으면 갈아입을 수 없다.
            let fighting = scene.own.is_fighting(scene.view.tick());
            return (!fighting).then_some(ClientMsg::Equip { uid, slot });
        }
        let next = gear
            .loose()
            .next()
            .map(|stack| ClientMsg::Sell { uid: stack.uid })
            .or_else(|| refill(scene))
            .or_else(|| self.shop(scene, rng))
            .or_else(|| strengthen(scene));
        self.done = next.is_none();
        next
    }

    /// 지금 낀 것보다 나은 장비면 낄 칸.
    fn improves(&self, scene: Scene<'_>, stack: &ItemStack) -> Option<u8> {
        let rules = scene.rules;
        let item = rules.item(stack.item)?;
        if item.level > scene.own.stats()?.level {
            return None;
        }
        let to = match item.part {
            Part::Armor => slot::ARMOR,
            Part::Accessory => slot::ACCESSORY,
            Part::Weapon if item.weapon == Some(scene.own.weapon()?.id) => slot::MAIN,
            Part::Weapon if self.wants_spare => slot::SPARE,
            Part::Weapon => return None,
        };
        let better = |worn: &ItemStack| match to {
            // 종류가 다른 무기끼리는 능력치로 견줄 수 없다.
            slot::SPARE => rules
                .item(worn.item)
                .is_some_and(|worn| item.tier > worn.tier),
            _ => worth(rules, stack) > worth(rules, worn),
        };
        let worn = scene.own.gear().in_slot(to);
        worn.is_none_or(better).then_some(to)
    }

    /// 살 수 있는 것 가운데 지금보다 나은 장비 하나.
    fn shop(&self, scene: Scene<'_>, rng: &mut SmallRng) -> Option<ClientMsg> {
        let gold = scene.own.stats()?.gold;
        let better = |item: u8| {
            let stack = ItemStack {
                uid: 0,
                item,
                plus: 0,
                slot: slot::BAG,
            };
            self.improves(scene, &stack).is_some()
        };
        let wanted = scene.rules.shop.entries().iter().filter(|entry| {
            matches!(entry.goods, Goods::Item { item } if entry.price <= gold && better(item))
        });
        let entry = wanted.choose(rng)?.id;
        Some(ClientMsg::Buy { entry, count: 1 })
    }
}

/// 모자란 물약을 돈이 되는 만큼 산다.
fn refill(scene: Scene<'_>) -> Option<ClientMsg> {
    let me = scene.own.stats()?;
    scene.rules.shop.entries().iter().find_map(|entry| {
        let short = match entry.goods {
            Goods::HpPotion => WANTED_POTIONS[0].saturating_sub(me.hp_potion),
            Goods::MpPotion => WANTED_POTIONS[1].saturating_sub(me.mp_potion),
            Goods::Item { .. } => 0,
        };
        let count = u32::from(short).min(me.gold / entry.price) as u8;
        (count > 0).then_some(ClientMsg::Buy {
            entry: entry.id,
            count,
        })
    })
}

/// 남는 돈으로 낀 무기와 갑옷을 강화한다.
fn strengthen(scene: Scene<'_>) -> Option<ClientMsg> {
    let gold = scene.own.stats()?.gold;
    let worn = [slot::MAIN, slot::ARMOR].into_iter();
    worn.filter_map(|slot| scene.own.gear().in_slot(slot))
        .filter(|stack| stack.plus < WANTED_PLUS)
        .find(|stack| {
            let cost = scene.rules.enhance_cost(stack.item, stack.plus);
            // 물약을 살 돈은 남긴다.
            cost.is_some_and(|cost| cost * 2 <= gold)
        })
        .map(|stack| ClientMsg::Enhance { uid: stack.uid })
}

/// 같은 칸의 장비끼리 견주는 값. 공격력과 방어력을 체력과 마력보다 무겁게 친다.
fn worth(rules: &Rules, stack: &ItemStack) -> u32 {
    rules.gear(stack.item, stack.plus).map_or(0, |more| {
        u32::from(more.atk + more.def) * 5 + u32::from(more.max_hp + more.max_mp)
    })
}

/// 마을을 돌아다니며 규칙에 맞는 거래를 닥치는 대로 한다.
pub struct Townie {
    pub walker: Walker,
    pub arms: Arms,
    act_at: Instant,
}

#[derive(Clone, Copy)]
enum Chore {
    Buy,
    Sell,
    Enhance,
    Equip,
    Unequip,
    Swap,
    Drink,
    Block,
}

const CHORES: [Chore; 8] = [
    Chore::Buy,
    Chore::Sell,
    Chore::Enhance,
    Chore::Equip,
    Chore::Unequip,
    Chore::Swap,
    Chore::Drink,
    Chore::Block,
];

impl Townie {
    pub fn new(mut rng: SmallRng) -> Self {
        Self {
            arms: Arms::new(&mut rng),
            walker: Walker::new(rng),
            act_at: Instant::now(),
        }
    }

    pub fn next_dir(&mut self, scene: Scene<'_>) -> Option<u8> {
        self.walker.roam(scene, in_town)
    }

    pub fn next_act(&mut self, scene: Scene<'_>) -> Option<ClientMsg> {
        let now = Instant::now();
        let home = in_town(scene.at) && in_town(scene.confirmed);
        if !home || now < self.act_at || !self.arms.can_deal(scene) {
            return None;
        }
        self.act_at = now + Duration::from_millis(self.walker.rng.random_range(100..500));
        let chore = CHORES[self.walker.rng.random_range(0..CHORES.len())];
        self.start(chore, scene)
    }

    /// 지금 할 수 없는 일이면 `None`.
    fn start(&mut self, chore: Chore, scene: Scene<'_>) -> Option<ClientMsg> {
        let (rules, gear, me) = (scene.rules, scene.own.gear(), scene.own.stats()?);
        let rng = &mut self.walker.rng;
        let has_room = gear.loose().count() < rules.bag_size;
        let is_calm = !scene.own.is_fighting(scene.view.tick());
        match chore {
            Chore::Buy => {
                let entry = rules.shop.entries().iter().choose(rng)?;
                let count = match entry.goods {
                    Goods::Item { .. } => u8::from(has_room),
                    Goods::HpPotion => rng
                        .random_range(1..=3)
                        .min(rules.shop.potion.max - me.hp_potion),
                    Goods::MpPotion => rng
                        .random_range(1..=3)
                        .min(rules.shop.potion.max - me.mp_potion),
                };
                let affordable = entry.price * u32::from(count) <= me.gold;
                (count > 0 && affordable).then_some(ClientMsg::Buy {
                    entry: entry.id,
                    count,
                })
            }
            Chore::Sell => {
                let uid = gear.loose().choose(rng)?.uid;
                Some(ClientMsg::Sell { uid })
            }
            Chore::Enhance => {
                let payable = |stack: &&ItemStack| {
                    stack.plus < rules.shop.enhance.max
                        && rules
                            .enhance_cost(stack.item, stack.plus)
                            .is_some_and(|cost| cost <= me.gold)
                };
                let uid = gear.items().iter().filter(payable).choose(rng)?.uid;
                Some(ClientMsg::Enhance { uid })
            }
            Chore::Equip => {
                let wearable = |stack: &&ItemStack| {
                    rules
                        .item(stack.item)
                        .is_some_and(|item| item.level <= me.level)
                };
                let stack = gear.loose().filter(wearable).choose(rng)?;
                let slot = slot_for(rules.item(stack.item)?, rng)?;
                is_calm.then_some(ClientMsg::Equip {
                    uid: stack.uid,
                    slot,
                })
            }
            Chore::Unequip => {
                let worn = gear
                    .items()
                    .iter()
                    .filter(|stack| !matches!(stack.slot, slot::BAG | slot::MAIN));
                let uid = worn.choose(rng)?.uid;
                (is_calm && has_room).then_some(ClientMsg::Unequip { uid })
            }
            Chore::Swap => self.arms.swap(scene),
            Chore::Drink => self.arms.drink(scene, [100, 100]),
            Chore::Block => {
                let blocks = scene.own.blocks();
                if blocks.names().len() >= MAX_BLOCKED {
                    let name = blocks.names().iter().choose(rng)?.clone();
                    return Some(ClientMsg::Block { name, on: false });
                }
                let strangers = scene.view.neighbors().filter(|n| !blocks.has(n.name));
                let name = strangers.choose(rng)?.name.to_owned();
                Some(ClientMsg::Block { name, on: true })
            }
        }
    }
}

/// 이 장비를 낄 수 있는 칸 하나.
fn slot_for(item: &Item, rng: &mut SmallRng) -> Option<u8> {
    (slot::MAIN..=slot::ACCESSORY)
        .filter(|&slot| item.fits(slot))
        .choose(rng)
}

#[cfg(test)]
mod tests;
