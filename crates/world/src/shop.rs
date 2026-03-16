use protocol::{ServerMsg, reject, slot};

use crate::combat::Refusal;
use crate::data::shop::Goods;
use crate::events::Audience;
use crate::player::Player;
use crate::world::World;
use crate::zone::zone_at;

impl Player {
    pub fn earn(&mut self, gold: u32) {
        self.gold = self.gold.saturating_add(gold);
    }

    fn pay(&mut self, gold: u32) -> Result<(), Refusal> {
        let left = self.gold.checked_sub(gold);
        self.gold = left.ok_or(reject::NOT_ENOUGH_GOLD)?;
        Ok(())
    }
}

impl World {
    /// 상점과 대장간은 마을 안에만 있다.
    pub(crate) fn check_in_town(&self, slot: u16) -> Result<(), Refusal> {
        match zone_at(self.player(slot).pos).is_safe() {
            true => Ok(()),
            false => Err(reject::OUT_OF_RANGE),
        }
    }

    /// 물약은 여러 개, 장비는 한 번에 하나만 산다. 달라는 만큼 다 살 수 없으면 하나도 사지 않는다.
    pub(crate) fn buy(&mut self, slot: u16, entry: u8, count: u8) -> Result<(), Refusal> {
        self.check_in_town(slot)?;
        let shop = &self.data.shop;
        let entry = shop.entry(entry).ok_or(reject::NOT_FOUND)?;
        let cost = entry.price * u32::from(count);
        let room_for = |potions: u8| match potions.saturating_add(count) <= shop.potion.max {
            true => Ok(()),
            false => Err(reject::POTION_FULL),
        };
        let player = self.player_mut(slot);
        match entry.goods {
            Goods::HpPotion => {
                room_for(player.hp_potion)?;
                player.pay(cost)?;
                player.hp_potion += count;
            }
            Goods::MpPotion => {
                room_for(player.mp_potion)?;
                player.pay(cost)?;
                player.mp_potion += count;
            }
            Goods::Item(_) if count != 1 => return Err(reject::NOT_FOUND),
            Goods::Item(_) if player.bag.is_full() => return Err(reject::INVENTORY_FULL),
            Goods::Item(item) => {
                player.pay(cost)?;
                player.bag.add(item);
            }
        }
        Ok(())
    }

    /// 가방에 든 장비를 판다. 낀 것은 벗어야 팔 수 있다.
    pub(crate) fn sell(&mut self, slot: u16, uid: u32) -> Result<(), Refusal> {
        self.check_in_town(slot)?;
        let data = self.data;
        let player = self.player_mut(slot);
        let stack = player.bag.get(uid).filter(|stack| stack.slot == slot::BAG);
        let gear = stack.and_then(|stack| data.item(stack.item));
        let price = gear.ok_or(reject::NOT_FOUND)?.sell_price;
        player.bag.remove(uid);
        player.earn(price);
        Ok(())
    }

    /// 낀 장비든 가방에 든 장비든 강화한다. 실패하면 골드만 잃는다.
    pub(crate) fn enhance(&mut self, slot: u16, uid: u32) -> Result<(), Refusal> {
        self.check_in_town(slot)?;
        let (data, rules) = (self.data, &self.data.shop.enhance);
        let player = self.player_mut(slot);
        let stack = player.bag.get(uid).ok_or(reject::NOT_FOUND)?;
        let from = stack.plus;
        let gear = data.item(stack.item).ok_or(reject::NOT_FOUND)?;
        let chance = rules.chance.get(usize::from(from));
        let chance = *chance.ok_or(reject::MAX_ENHANCE)?;
        let base = rules.cost_base[usize::from(gear.tier) - 1];
        player.pay(base * (u32::from(from) + 1))?;

        let ok = self.rng.hits(chance);
        if ok {
            self.player_mut(slot).bag.enhance(uid);
            self.gear_changed(slot);
        }
        let plus = from + u8::from(ok);
        self.events
            .push(Audience::Only(slot), ServerMsg::Enhanced { uid, ok, plus });
        Ok(())
    }
}

#[cfg(test)]
mod tests;
