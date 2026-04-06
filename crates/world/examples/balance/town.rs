//! 장비를 갈아 끼우고, 마을에서 팔고 사고 강화한다.

use protocol::{ClientMsg, ItemStack, slot};
use world::TICKS_PER_SEC;

use crate::bot::Bot;
use crate::common::rules::Item;

/// 마을에 온 김에 채워 두는 물약.
const STOCK: u32 = 15;
/// 단계마다 무기와 갑옷을 이만큼까지 강화한다.
pub const WEAPON_PLUS: [u16; 3] = [3, 4, 6];
pub const ARMOR_PLUS: [u16; 3] = [1, 3, 5];
/// 싸우지 않은 지 이만큼 지나야 갈아 끼울 수 있다.
const CALM: u32 = 5 * TICKS_PER_SEC;

impl Bot<'_> {
    fn worn(&self, slot: u8) -> Option<ItemStack> {
        self.me.items.iter().find(|own| own.slot == slot).cloned()
    }

    /// 이 봇에게 얼마나 좋은 장비인지. 쓸 일이 없으면 0.
    fn value(&self, stack: &ItemStack) -> u32 {
        let item = self.rules.item(stack.item);
        if item.weapon.is_some_and(|kind| kind != self.weapon.id) {
            return 0;
        }
        let base = u32::from(item.atk + item.def);
        let grade = u32::from(item.tier) * 10 + u32::from(item.grade);
        base * 100 + base * 8 * u32::from(stack.plus) + grade
    }

    fn better(&self, stack: &ItemStack) -> bool {
        let slot = place(self.rules.item(stack.item));
        let worn = self.worn(slot).map_or(0, |own| self.value(&own));
        self.value(stack) > worn
    }

    /// 가방에 더 좋은 것이 있으면 낀다.
    pub fn dress(&mut self) {
        if self.now < self.fought_at + CALM {
            return;
        }
        let level = self.me.stats.level;
        let found = self.me.items.iter().find(|own| {
            let item = self.rules.item(own.item);
            own.slot == slot::BAG && item.level <= level && self.better(own)
        });
        if let Some(own) = found {
            let slot = place(self.rules.item(own.item));
            self.out.push(ClientMsg::Equip { uid: own.uid, slot });
        }
    }

    /// 마을에 갈 일이 있는지.
    pub fn has_errand(&self) -> bool {
        let stats = self.me.stats;
        let bag = self.me.items.iter().filter(|own| own.slot == slot::BAG);
        let broke = stats.potions[0] == 0 && stats.gold >= 100;
        broke
            || bag.count() >= 27
            || self.wanted_weapon().is_some()
            || self
                .next_enhance()
                .is_some_and(|(_, cost)| stats.gold >= 4 * cost + 200)
    }

    /// 할 일을 하나 한다. 더 할 일이 없으면 `false`.
    pub fn shop(&mut self) -> bool {
        self.dress();
        if !self.out.is_empty() {
            return true;
        }
        // 끼울 것이 남았으면 싸움이 가실 때까지 기다린다.
        let level = self.me.stats.level;
        let bag = || self.me.items.iter().filter(|own| own.slot == slot::BAG);
        if bag().any(|own| self.rules.item(own.item).level <= level && self.better(own)) {
            return true;
        }
        let junk = bag().find(|own| !self.better(own)).map(|own| own.uid);
        let msg = junk
            .map(|uid| ClientMsg::Sell { uid })
            .or_else(|| self.potions())
            .or_else(|| {
                let entry = self.wanted_weapon()?;
                Some(ClientMsg::Buy { entry, count: 1 })
            })
            .or_else(|| {
                let (uid, cost) = self.next_enhance()?;
                (self.me.stats.gold >= cost + 60).then_some(ClientMsg::Enhance { uid })
            });
        let busy = msg.is_some();
        self.out.extend(msg);
        busy
    }

    fn potions(&self) -> Option<ClientMsg> {
        let stats = self.me.stats;
        ["hp_potion", "mp_potion"]
            .iter()
            .zip(stats.potions)
            .find_map(|(kind, have)| {
                let entry = self.rules.shop.iter().find(|entry| entry.kind == *kind)?;
                let count = STOCK
                    .saturating_sub(have.into())
                    .min(stats.gold / entry.price);
                (count > 0).then_some(ClientMsg::Buy {
                    entry: entry.id,
                    count: count as u8,
                })
            })
    }

    /// 지금 손에 든 것보다 좋고 살 수 있는 무기.
    fn wanted_weapon(&self) -> Option<u8> {
        let stats = self.me.stats;
        let mine = self.worn(slot::MAIN).map_or(0, |own| self.value(&own));
        let offers = self.rules.shop.iter().filter_map(|entry| {
            let item = self.rules.item(entry.item?);
            let value = 100 * u32::from(item.atk);
            let fits = item.weapon == Some(self.weapon.id) && item.level <= stats.level;
            // 물약값은 남긴다.
            (fits && value > mine && stats.gold >= entry.price + 100).then_some((value, entry.id))
        });
        offers.max().map(|(_, entry)| entry)
    }

    /// 다음에 강화할 장비와 비용. 곧 갈아 끼울 단계에는 돈을 쓰지 않는다.
    fn next_enhance(&self) -> Option<(u32, u32)> {
        let level = self.me.stats.level;
        let goals = [(slot::MAIN, WEAPON_PLUS), (slot::ARMOR, ARMOR_PLUS)];
        goals.iter().find_map(|&(slot, goal)| {
            let own = self.worn(slot)?;
            let tier = usize::from(self.rules.item(own.item).tier);
            let current = tier * 10 >= usize::from(level) + 2;
            let cost = self.rules.enhance.cost_base[tier - 1] * (u32::from(own.plus) + 1);
            (own.plus < goal[tier - 1] && current).then_some((own.uid, cost))
        })
    }
}

fn place(item: &Item) -> u8 {
    match item.slot.as_str() {
        "weapon" => slot::MAIN,
        "armor" => slot::ARMOR,
        _ => slot::ACCESSORY,
    }
}
