//! 내 장비, 골드, 물약의 장부. 얻고 쓴 것이 메시지로 모두 설명되어야 한다.

use protocol::{ClientMsg, ItemStack, ServerMsg, reject, slot};
use tokio::time::Instant;

use super::vitals::OwnStats;
use super::{Findings, Violation};
use crate::rules::{Boons, Goods, Grown, NOT_YET, Rules};

/// 답을 기다리는 거래 하나. 한 번에 하나만 하므로 무엇이 바뀌었는지 정확히 셀 수 있다.
#[derive(Debug, Clone)]
pub struct Deal {
    pub msg: ClientMsg,
    pub sent: Instant,
}

/// 프레임 하나에서 장비와 골드가 바뀐 이유들.
#[derive(Debug, Default)]
pub struct Trade {
    /// 새 목록.
    pub inventory: Option<Vec<ItemStack>>,
    /// 온 순서대로 `Loot`와 `AutoSold`.
    pub finds: Vec<ServerMsg>,
    /// (번호, 성공, 강화 수치)
    pub enhanced: Option<(u32, bool, u8)>,
    /// 몬스터에게서 받은 골드.
    pub gold: u32,
    pub drank: [bool; 2],
    /// 무기를 바꿔 들었다.
    pub swapped: bool,
}

/// 어떤 거래까지 끝났다고 볼 때의 결과.
#[derive(Clone)]
struct Outcome {
    items: Vec<ItemStack>,
    gold: u32,
    potions: [u8; 2],
    /// 청한 대로 무기를 바꿔 들었는지.
    turned: bool,
    /// 여기에 오기까지 규칙에 어긋난 것.
    wrong: Vec<String>,
}

#[derive(Default)]
pub struct Gear {
    /// 번호 순서.
    items: Vec<ItemStack>,
    /// 지금까지 본 가장 큰 번호. 새 장비는 언제나 이보다 크다.
    newest: u32,
    /// 고른 은혜. 추가 무기 칸이 몇 개 열렸는지를 정한다.
    boons: Boons,
    deal: Option<Deal>,
}

impl Gear {
    pub fn items(&self) -> &[ItemStack] {
        &self.items
    }

    pub fn in_slot(&self, slot: u8) -> Option<&ItemStack> {
        self.items.iter().find(|stack| stack.slot == slot)
    }

    pub fn boons(&self) -> &Boons {
        &self.boons
    }

    /// 가방 칸을 차지하는 것들.
    pub fn loose(&self) -> impl Iterator<Item = &ItemStack> {
        self.items.iter().filter(|stack| stack.slot == slot::BAG)
    }

    /// 답을 기다리는 거래를 보낸 때.
    pub fn deal(&self) -> Option<&Deal> {
        self.deal.as_ref()
    }

    pub fn asked(&mut self, msg: &ClientMsg) {
        self.deal = Some(Deal {
            msg: msg.clone(),
            sent: Instant::now(),
        });
    }

    /// 답을 기다리지 않는다. 죽으면 서버가 답 없이 버린다.
    pub fn forget_deal(&mut self) -> Option<Deal> {
        self.deal.take()
    }

    /// 접속하자마자 받은 목록과 은혜.
    pub fn start(
        &mut self,
        items: &[ItemStack],
        boons: Boons,
        level: u8,
        rules: &Rules,
        out: &mut Findings,
    ) {
        self.items = sorted(items.to_vec());
        self.newest = self.items.last().map_or(0, |stack| stack.uid);
        self.boons = boons;
        self.check_slots(level, rules, out);
    }

    /// 서버가 알려 준 은혜를 그대로 믿는다. 틀렸으면 이미 알렸으니 한 번만 센다.
    pub fn believe(&mut self, boons: Boons) {
        self.boons = boons;
    }

    /// 환생해서 `items`가 남아야 한다. 새로 받은 무기의 번호는 온 목록에서 찾는다.
    pub fn reborn(&mut self, boons: Boons, items: Vec<ItemStack>, listed: &[ItemStack]) {
        self.items = items;
        self.boons = boons;
        let new = self.items.iter_mut().find(|stack| stack.uid == NOT_YET);
        if let Some(new) = new
            && let Some(given) = listed
                .iter()
                .find(|stack| (stack.item, stack.slot) == (new.item, new.slot))
                .filter(|given| given.uid > self.newest)
        {
            new.uid = given.uid;
            self.newest = given.uid;
        }
        self.items.sort_by_key(|stack| stack.uid);
    }

    /// 프레임 하나를 장부에 적는다. 능력치에 들어가는 장비가 바뀌었으면 `true`.
    pub fn settle(
        &mut self,
        tick: u32,
        before: &OwnStats,
        now: &OwnStats,
        trade: &Trade,
        rules: &Rules,
        out: &mut Findings,
    ) -> bool {
        let listed = match &trade.inventory {
            Some(items) => sorted(items.clone()),
            None => self.items.clone(),
        };
        let mut start = Outcome {
            items: self.items.clone(),
            gold: before.gold,
            potions: [before.hp_potion, before.mp_potion],
            turned: false,
            wrong: Vec::new(),
        };
        if trade.enhanced.is_some()
            && !matches!(
                self.deal,
                Some(Deal {
                    msg: ClientMsg::Enhance { .. },
                    ..
                })
            )
        {
            start.wrong.push("요청하지 않은 강화".into());
        }
        let done = self.deal.as_ref().and_then(|deal| {
            let mut outcome = start.clone();
            outcome.deal(&deal.msg, trade, &listed, self.newest, rules)?;
            Some(outcome)
        });
        let me = Grown {
            level: now.level.max(before.level),
            rebirths: self.boons.total(),
        };
        let finish = |mut outcome: Outcome| {
            outcome.finish(trade, &listed, me, rules);
            outcome
        };
        let purse = (now.gold, [now.hp_potion, now.mp_potion]);
        let fits =
            |outcome: &Outcome| outcome.items == listed && (outcome.gold, outcome.potions) == purse;
        let without = finish(start);
        let with = done.map(finish);
        let chosen = match with {
            Some(with) if trade.enhanced.is_some() || fits(&with) || !fits(&without) => {
                self.deal = None;
                with
            }
            _ => without,
        };

        for wrong in &chosen.wrong {
            out.add(Violation::WrongGear, format!("tick {tick}, {wrong}"));
        }
        out.check(chosen.items == listed, Violation::WrongGear, || {
            let differs = |a: &[ItemStack], b: &[ItemStack]| -> Vec<ItemStack> {
                a.iter().filter(|s| !b.contains(s)).cloned().collect()
            };
            format!(
                "tick {tick}, 없어진 것 {:?}, 새로운 것 {:?}, {trade:?}",
                differs(&chosen.items, &listed),
                differs(&listed, &chosen.items),
            )
        });
        out.check(
            (chosen.gold, chosen.potions) == purse,
            Violation::WrongPurse,
            || {
                format!(
                    "tick {tick}, 골드와 물약 {:?} 다음에 {purse:?}, 있어야 할 것 {:?}, {trade:?}",
                    (before.gold, before.hp_potion, before.mp_potion),
                    (chosen.gold, chosen.potions)
                )
            },
        );

        let changed = worn(&self.items).ne(worn(&listed));
        if trade.inventory.is_some() {
            self.take_list(tick, listed, trade, now.level, rules, out);
        }
        changed
    }

    /// 새 목록을 받아 적고 번호와 칸이 맞는지 본다.
    fn take_list(
        &mut self,
        tick: u32,
        listed: Vec<ItemStack>,
        trade: &Trade,
        level: u8,
        rules: &Rules,
        out: &mut Findings,
    ) {
        let old = std::mem::replace(&mut self.items, listed);
        let is_new = |uid: u32| !old.iter().any(|stack| stack.uid == uid);
        let looted = trade.finds.iter().filter_map(|find| match find {
            ServerMsg::Loot { uid, .. } => Some(*uid),
            _ => None,
        });
        let listed = self.items.iter().map(|stack| stack.uid);
        let new: Vec<u32> = listed.chain(looted).filter(|&uid| is_new(uid)).collect();
        out.check(
            new.iter().all(|&uid| uid > self.newest),
            Violation::BadGear,
            || {
                format!(
                    "tick {tick}, 새 번호 {new:?}, 지금까지 가장 큰 번호 {}",
                    self.newest
                )
            },
        );
        self.newest = new.into_iter().fold(self.newest, u32::max);
        self.check_slots(level, rules, out);
    }

    /// 번호가 겹치지 않고, 칸마다 맞는 장비 하나씩만 있어야 한다.
    fn check_slots(&self, level: u8, rules: &Rules, out: &mut Findings) {
        let unique = self.items.windows(2).all(|pair| pair[0].uid < pair[1].uid);
        let fits = self.items.iter().all(|stack| {
            let gear = rules.item(stack.item);
            gear.is_some_and(|gear| {
                stack.plus <= rules.shop.enhance.max
                    && (stack.slot == slot::BAG
                        || gear.fits(stack.slot, &self.boons) && gear.level <= level)
            })
        });
        let held = |slot| self.items.iter().filter(|stack| stack.slot == slot).count();
        let alone = |stack: &ItemStack| stack.slot == slot::BAG || held(stack.slot) == 1;
        let ok = unique
            && fits
            && held(slot::BAG) <= rules.bag_size
            && held(slot::MAIN) == 1
            && self.items.iter().all(alone);
        out.check(ok, Violation::BadGear, || {
            let slots = self.boons.slots;
            format!("레벨 {level}, 무기 칸 은혜 {slots}번, {:?}", self.items)
        });
    }

    /// 거절이 지금 거래의 답이면 거래를 끝내고, 그럴 만한 이유가 있었는지 돌려준다.
    /// 거래의 답이 아니면 `None`.
    pub fn refused(
        &mut self,
        code: u8,
        fighting: bool,
        in_town: bool,
        rules: &Rules,
    ) -> Option<bool> {
        let deal = self.deal.as_ref()?;
        // 싸우면서도 바꿔 들 수 있어, 다른 거절은 때리거나 쏜 것의 답이다.
        if matches!(deal.msg, ClientMsg::Swap { .. }) && code != reject::NO_SPARE {
            return None;
        }
        let gone = |uid: &u32| !self.items.iter().any(|stack| stack.uid == *uid);
        let nearly_full = self.loose().count() + 1 >= rules.bag_size;
        let fair = match (&deal.msg, code) {
            (_, reject::OUT_OF_RANGE) => !in_town,
            (ClientMsg::Buy { .. } | ClientMsg::Unequip { .. }, reject::INVENTORY_FULL) => {
                nearly_full
            }
            (ClientMsg::Equip { .. } | ClientMsg::Unequip { .. }, reject::IN_COMBAT) => fighting,
            // 가방이 가득 차 저절로 팔린 뒤일 수 있다.
            (
                ClientMsg::Sell { uid } | ClientMsg::Enhance { uid } | ClientMsg::Equip { uid, .. },
                reject::NOT_FOUND,
            ) => gone(uid),
            (
                _,
                reject::NOT_FOUND
                | reject::NOT_ENOUGH_GOLD
                | reject::INVENTORY_FULL
                | reject::IN_COMBAT
                | reject::LEVEL_TOO_LOW
                | reject::MAX_ENHANCE
                | reject::POTION_FULL
                | reject::NO_SPARE,
            ) => false,
            _ => return None,
        };
        self.deal = None;
        Some(fair)
    }
}

impl Outcome {
    /// `to` 칸의 무기를 손에 들었다면. 바꿔 든 적이 없거나 빈 칸이면 `None`.
    fn swap(&mut self, to: u8, trade: &Trade, rules: &Rules) -> Option<()> {
        self.turned = trade.swapped && rules.turn(&mut self.items, to);
        self.turned.then_some(())
    }

    /// 거래가 이뤄졌다면. 이 프레임에 이뤄졌을 수 없으면 `None`.
    fn deal(
        &mut self,
        deal: &ClientMsg,
        trade: &Trade,
        listed: &[ItemStack],
        newest: u32,
        rules: &Rules,
    ) -> Option<()> {
        match *deal {
            ClientMsg::Buy { entry, count } => {
                let entry = rules.shop.entry(entry)?;
                self.gold = self.gold.checked_sub(entry.price * u32::from(count))?;
                match entry.goods {
                    Goods::HpPotion => self.potions[0] += count,
                    Goods::MpPotion => self.potions[1] += count,
                    Goods::Item { item } => {
                        let looted = |uid: u32| {
                            let same = |find: &ServerMsg| matches!(find, ServerMsg::Loot { uid: own, .. } if *own == uid);
                            trade.finds.iter().any(same)
                        };
                        // 산 것의 번호는 따로 알려 주지 않는다.
                        let bought = listed
                            .iter()
                            .find(|s| s.item == item && s.uid > newest && !looted(s.uid))?;
                        self.items.push(ItemStack {
                            uid: bought.uid,
                            item,
                            plus: 0,
                            slot: slot::BAG,
                        });
                    }
                }
            }
            ClientMsg::Sell { uid } => {
                let at = self.items.iter().position(|stack| stack.uid == uid)?;
                let sold = self.items.remove(at);
                self.gold += rules.item(sold.item)?.sell_price;
            }
            ClientMsg::Enhance { uid } => {
                let (told, ok, plus) = trade.enhanced?;
                let stack = self.items.iter_mut().find(|stack| stack.uid == uid)?;
                let cost = rules.enhance_cost(stack.item, stack.plus)?;
                self.gold = self.gold.checked_sub(cost)?;
                let chance = rules.shop.enhance.chance.get(usize::from(stack.plus));
                let certain = chance.is_some_and(|&chance| chance >= 1.0);
                stack.plus += u8::from(ok);
                if told != uid || plus != stack.plus || (certain && !ok) {
                    let wrong = format!("{stack:?}의 강화 결과가 번호 {told}, 성공 {ok}, +{plus}");
                    self.wrong.push(wrong);
                }
            }
            ClientMsg::Swap { slot } => self.swap(slot, trade, rules)?,
            ClientMsg::Equip { uid, slot: to } => {
                let from = self.items.iter().find(|stack| stack.uid == uid)?.slot;
                // 낀 무기를 옮기는 것은 손이 아닌 쪽을 고른 무기 바꾸기와 같다.
                match (from, to) {
                    (slot::BAG, _) => {}
                    (slot::MAIN, other) | (other, slot::MAIN) => {
                        return self.swap(other, trade, rules);
                    }
                    _ => return None,
                }
                for stack in &mut self.items {
                    if stack.uid == uid {
                        stack.slot = to;
                    } else if stack.slot == to {
                        stack.slot = slot::BAG;
                    }
                }
            }
            ClientMsg::Unequip { uid } => {
                let stack = self.items.iter_mut().find(|stack| stack.uid == uid)?;
                stack.slot = slot::BAG;
            }
            _ => return None,
        }
        Some(())
    }

    /// 거래 뒤에 일어난 일: 몬스터에게서 얻은 것, 저절로 팔린 것, 마신 물약.
    fn finish(&mut self, trade: &Trade, listed: &[ItemStack], me: Grown, rules: &Rules) {
        if trade.swapped && !self.turned {
            self.wrong.push("요청하지 않은 무기 바꾸기".into());
        }
        self.gold = self.gold.saturating_add(trade.gold);
        for (left, drank) in self.potions.iter_mut().zip(trade.drank) {
            match left.checked_sub(u8::from(drank)) {
                Some(rest) => *left = rest,
                None => self.wrong.push("없는 물약을 마심".into()),
            }
        }
        let mut finds = trade.finds.iter().peekable();
        while let Some(find) = finds.next() {
            match *find {
                ServerMsg::Loot { uid, item } => {
                    if self.is_full(rules) {
                        self.wrong.push(format!("가방이 가득 찼는데 {find:?}"));
                    }
                    let tier = rules.item(item).map(|gear| gear.tier);
                    if tier.is_none_or(|tier| !rules.drops(me, tier)) {
                        self.wrong.push(format!("{me:?}에게 {find:?}"));
                    }
                    self.items.push(ItemStack {
                        uid,
                        item,
                        plus: 0,
                        slot: slot::BAG,
                    });
                }
                ServerMsg::AutoSold { item, plus, gold } => {
                    let new = match finds.peek() {
                        Some(ServerMsg::Loot { item, .. }) => Some(*item),
                        _ => None,
                    };
                    self.auto_sell((item, plus, gold), new, listed, rules);
                }
                _ => {}
            }
        }
        self.items = sorted(std::mem::take(&mut self.items));
    }

    /// 가방이 가득 차 가장 싼 것이 팔렸다. `new`는 바로 뒤에 들어온 장비이고, 없으면 새것이 팔린 것이다.
    fn auto_sell(
        &mut self,
        (item, plus, gold): (u8, u8, u32),
        new: Option<u8>,
        listed: &[ItemStack],
        rules: &Rules,
    ) {
        let price = |item: u8| rules.item(item).map_or(0, |gear| gear.sell_price);
        let plain = |s: &ItemStack| s.slot == slot::BAG && s.plus == 0;
        let cheapest = |items: &[ItemStack]| {
            let prices = items.iter().filter(|s| plain(s)).map(|s| price(s.item));
            prices.min().is_none_or(|least| price(item) <= least)
        };
        let fair_price = rules.item(item).map(|gear| rules.auto_price(gear));
        let mut ok =
            plus == 0 && fair_price == Some(gold) && self.is_full(rules) && cheapest(&self.items);
        if let Some(new) = new {
            ok &= price(item) < price(new);
            let mut same = (0..self.items.len())
                .filter(|&at| plain(&self.items[at]) && self.items[at].item == item);
            let left = |at: &usize| !listed.iter().any(|s| s.uid == self.items[*at].uid);
            match same.clone().find(left).or_else(|| same.next()) {
                Some(at) => _ = self.items.remove(at),
                None => ok = false,
            }
        }
        self.gold = self.gold.saturating_add(gold);
        if !ok {
            let wrong = format!("장비 {item} +{plus}이 {gold}골드에 저절로 팔림, 새것 {new:?}");
            self.wrong.push(wrong);
        }
    }

    fn is_full(&self, rules: &Rules) -> bool {
        let loose = self.items.iter().filter(|stack| stack.slot == slot::BAG);
        loose.count() >= rules.bag_size
    }
}

fn sorted(mut items: Vec<ItemStack>) -> Vec<ItemStack> {
    items.sort_by_key(|stack| stack.uid);
    items
}

/// 능력치에 들어가는 장비.
fn worn(items: &[ItemStack]) -> impl Iterator<Item = &ItemStack> {
    let counts = |s: &&ItemStack| matches!(s.slot, slot::MAIN | slot::ARMOR | slot::ACCESSORY);
    items.iter().filter(counts)
}

#[cfg(test)]
mod tests;
