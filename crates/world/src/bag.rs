use std::cmp::Reverse;

use protocol::{ItemStack, ServerMsg, slot};

use crate::data::GameData;
use crate::data::item::{ItemKind, holds_weapon};
use crate::data::weapon::Weapon;
use crate::rebirth::Boons;

/// `Inventory`에 담을 수 있는 수.
const MOST_ITEMS: usize = u8::MAX as usize;

/// 가진 장비 전부. 무기 하나는 언제나 손에 들고 있고, 모르는 장비는 들어 있지 않다.
#[derive(Debug, Clone)]
pub(crate) struct Bag {
    items: Vec<ItemStack>,
    /// 다음에 얻을 장비의 번호. 팔아도 다시 쓰지 않는다.
    next_uid: u32,
    /// 마지막으로 `Inventory`를 보낸 뒤에 바뀌었는지.
    changed: bool,
}

impl Bag {
    /// 저장된 장비. 있을 수 없는 것은 버리지 않고 고칠 수 있는 만큼 고친다.
    pub fn restore(items: Vec<ItemStack>, next_uid: u32, level: u8, boons: &Boons) -> Self {
        let data = GameData::load();
        let mut bag = Self {
            items,
            next_uid,
            changed: false,
        };
        bag.items.retain(|stack| data.item(stack.item).is_some());
        for stack in &mut bag.items {
            stack.plus = stack.plus.min(data.shop.enhance.max);
        }
        bag.fix_uids();
        bag.fix_slots(level, boons);
        bag.fill_hand(level);
        while bag.items.len() > MOST_ITEMS {
            let spare = bag.items.iter().rposition(|s| s.slot == slot::BAG);
            bag.items.remove(spare.expect("only a few are worn"));
        }
        bag
    }

    /// 번호는 겹치지 않고 `next_uid`보다 작다.
    fn fix_uids(&mut self) {
        let highest = self.items.iter().map(|stack| stack.uid).max().unwrap_or(0);
        if highest > u32::MAX / 2 || self.next_uid > u32::MAX / 2 {
            // 한 사람이 닿을 수 없는 수다. 넘치기 전에 처음부터 다시 매긴다.
            self.items.iter_mut().for_each(|stack| stack.uid = 0);
            self.next_uid = 1;
        } else {
            self.next_uid = self.next_uid.max(highest + 1);
        }
        for i in 0..self.items.len() {
            let uid = self.items[i].uid;
            if uid == 0 || self.items[..i].iter().any(|stack| stack.uid == uid) {
                self.items[i].uid = self.new_uid();
            }
        }
    }

    /// 맞지 않거나 열리지 않은 칸, 이미 찬 칸, 아직 낄 수 없는 레벨이면 가방으로 옮긴다.
    fn fix_slots(&mut self, level: u8, boons: &Boons) {
        let data = GameData::load();
        for i in 0..self.items.len() {
            let ItemStack { item, slot, .. } = self.items[i];
            let gear = data.item(item).expect("unknown items were dropped");
            let taken = self.items[..i].iter().any(|stack| stack.slot == slot);
            if !gear.fits(slot) || !boons.opens(slot) || taken || level < gear.level {
                self.items[i].slot = slot::BAG;
            }
        }
    }

    /// 손이 비었으면 칸 번호가 가장 작은 낀 무기, 그다음 가방의 가장 센 무기를 들고,
    /// 하나도 없으면 새로 얻는다.
    fn fill_hand(&mut self, level: u8) {
        if self.in_slot(slot::MAIN).is_some() {
            return;
        }
        let data = GameData::load();
        let strength = |stack: &ItemStack| {
            let gear = data.item(stack.item).filter(|gear| gear.fits(slot::MAIN))?;
            let worn = (stack.slot != slot::BAG).then_some(Reverse(stack.slot));
            (gear.level <= level).then(|| (worn, gear.stats(stack.plus).atk))
        };
        let usable = self.items.iter_mut().filter(|s| strength(s).is_some());
        match usable.max_by_key(|stack| strength(stack)) {
            Some(stack) => stack.slot = slot::MAIN,
            None => {
                let uid = self.new_uid();
                self.items.push(starting_weapon(uid, 1));
            }
        }
    }

    fn new_uid(&mut self) -> u32 {
        self.next_uid += 1;
        self.next_uid - 1
    }

    pub fn items(&self) -> &[ItemStack] {
        &self.items
    }

    pub fn next_uid(&self) -> u32 {
        self.next_uid
    }

    /// 낀 장비. `slot`은 `slot::BAG`이 아닌 칸이다.
    pub fn in_slot(&self, slot: u8) -> Option<&ItemStack> {
        self.items.iter().find(|stack| stack.slot == slot)
    }

    /// 손에 든 무기.
    pub fn hand(&self) -> &ItemStack {
        self.in_slot(slot::MAIN).expect("a weapon is always held")
    }

    /// 손에 든 무기의 종류.
    pub fn weapon(&self) -> &'static Weapon {
        let weapon = GameData::load().weapon_of(self.hand().item);
        weapon.expect("only weapons fit the hand")
    }

    /// 능력치에 들어가는 장비. 손에 들지 않은 무기는 뺀다.
    pub fn worn(&self) -> impl Iterator<Item = &ItemStack> {
        let counts = |s: u8| matches!(s, slot::MAIN | slot::ARMOR | slot::ACCESSORY);
        self.items.iter().filter(move |stack| counts(stack.slot))
    }

    pub fn get(&self, uid: u32) -> Option<&ItemStack> {
        self.items.iter().find(|stack| stack.uid == uid)
    }

    /// 가방 칸을 차지하는 것들. 낀 장비는 뺀다.
    pub fn loose(&self) -> impl Iterator<Item = &ItemStack> {
        self.items.iter().filter(|stack| stack.slot == slot::BAG)
    }

    pub fn is_full(&self) -> bool {
        self.loose().count() >= GameData::load().bag_size
    }

    /// 새 장비를 가방에 넣고 그 번호를 돌려준다. 자리가 있는지는 부르는 쪽이 먼저 본다.
    pub fn add(&mut self, item: u8) -> u32 {
        let uid = self.new_uid();
        self.items.push(ItemStack {
            uid,
            item,
            plus: 0,
            slot: slot::BAG,
        });
        self.changed = true;
        uid
    }

    pub fn remove(&mut self, uid: u32) {
        self.items.retain(|stack| stack.uid != uid);
        self.changed = true;
    }

    /// `uid`를 `to` 칸으로 옮긴다. 그 칸에 낀 것이 있었으면 가방으로 간다.
    pub fn put(&mut self, uid: u32, to: u8) {
        for stack in &mut self.items {
            if stack.uid == uid {
                stack.slot = to;
            } else if stack.slot == to {
                stack.slot = slot::BAG;
            }
        }
        self.changed = true;
    }

    /// 강화가 하나 올랐다.
    pub fn enhance(&mut self, uid: u32) {
        if let Some(stack) = self.items.iter_mut().find(|stack| stack.uid == uid) {
            stack.plus += 1;
            self.changed = true;
        }
    }

    /// 손이 아닌 `from` 칸에 바꿔 들 무기가 있는지.
    pub fn has_spare(&self, from: u8) -> bool {
        from != slot::MAIN && holds_weapon(from) && self.in_slot(from).is_some()
    }

    /// 무기 칸 `from`의 무기가 손에 오도록 찬 무기 칸들을 차례를 지켜 돌린다.
    /// 둘뿐이면 서로 바꾸는 것이다.
    pub fn turn_to(&mut self, from: u8) {
        let slots = self.items.iter().map(|stack| stack.slot);
        let mut full: Vec<u8> = slots.filter(|&slot| holds_weapon(slot)).collect();
        full.sort_unstable();
        let place = |slot: u8| full.iter().position(|&own| own == slot);
        let by = place(from).expect("only a filled weapon slot can come to the hand");
        for stack in &mut self.items {
            if let Some(at) = place(stack.slot) {
                stack.slot = full[(at + full.len() - by) % full.len()];
            }
        }
        self.changed = true;
    }

    /// 환생해서 1레벨이 된 뒤의 장비. 낄 수 없게 된 것은 가방으로 가고, 손에는 들고 있던 종류의
    /// 1레벨 무기 가운데 가장 센 것을 든다. 하나도 없으면 새로 얻는다.
    pub fn reborn(&self) -> Self {
        let data = GameData::load();
        let kind = self.weapon().id;
        let mut bag = self.clone();
        for stack in &mut bag.items {
            if data.item(stack.item).is_none_or(|gear| gear.level > 1) {
                stack.slot = slot::BAG;
            }
        }
        let usable = bag.items.iter().filter_map(|stack| {
            let gear = data.item(stack.item)?;
            let fits = gear.kind == ItemKind::Weapon(kind) && gear.level == 1;
            fits.then(|| (gear.stats(stack.plus).atk, Reverse(stack.uid)))
        });
        match usable.max() {
            Some((_, Reverse(uid))) => bag.put(uid, slot::MAIN),
            None => {
                let uid = bag.new_uid();
                bag.items.push(starting_weapon(uid, kind));
            }
        }
        // 달라진 것이 없어도 환생하면 가방을 다시 알린다.
        bag.changed = true;
        bag
    }

    pub fn msg(&self) -> ServerMsg {
        ServerMsg::Inventory {
            items: self.items.clone(),
        }
    }

    /// 지난번에 물은 뒤로 바뀌었으면 보낼 `Inventory`.
    pub fn take_news(&mut self) -> Option<ServerMsg> {
        std::mem::take(&mut self.changed).then(|| self.msg())
    }
}

/// 새 캐릭터가 손에 드는 무기.
pub(crate) fn starting_weapon(uid: u32, weapon: u8) -> ItemStack {
    ItemStack {
        uid,
        item: GameData::load().starter(weapon).id,
        plus: 0,
        slot: slot::MAIN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(uid: u32, item: u8, plus: u16, slot: u8) -> ItemStack {
        ItemStack {
            uid,
            item,
            plus,
            slot,
        }
    }

    /// (uid, item, plus, slot)
    fn restored(items: &[(u32, u8, u16, u8)], next_uid: u32, level: u8) -> Vec<(u32, u8, u16, u8)> {
        let items = items.iter().map(|&(u, i, p, s)| stack(u, i, p, s));
        let bag = Bag::restore(items.collect(), next_uid, level, &Boons::default());
        let all = bag.items().iter();
        let mut uids: Vec<u32> = all.clone().map(|s| s.uid).collect();
        uids.sort_unstable();
        assert!(uids.windows(2).all(|w| w[0] != w[1]), "번호가 겹침");
        assert!(uids.iter().all(|&uid| uid > 0 && uid < bag.next_uid()));
        all.map(|s| (s.uid, s.item, s.plus, s.slot)).collect()
    }

    #[test]
    fn a_good_bag_is_left_alone() {
        let items = [
            (1, 1, 0, slot::MAIN),
            (2, 37, 3, slot::SPARE),
            (5, 55, 10, slot::ARMOR),
            (6, 61, 0, slot::ACCESSORY),
            (9, 1, 0, slot::BAG),
            (7, 60, 0, slot::BAG),
        ];
        assert_eq!(restored(&items, 12, 1), items);
        let one = vec![stack(1, 1, 0, slot::MAIN)];
        let bag = Bag::restore(one, 12, 1, &Boons::default());
        assert_eq!(bag.next_uid(), 12, "판 장비의 번호는 다시 쓰지 않는다");
    }

    #[test]
    fn impossible_gear_is_repaired_without_losing_any() {
        // 없는 장비는 버리고, 겹친 칸과 안 맞는 칸의 것은 가방으로 간다.
        assert_eq!(
            restored(
                &[
                    (1, 1, 9999, slot::MAIN),
                    (2, 0, 0, slot::BAG),
                    (3, 200, 0, slot::ARMOR),
                    (4, 7, 0, slot::MAIN),
                    (5, 55, 0, slot::ACCESSORY),
                    (6, 55, 0, 9),
                    (7, 6, 0, slot::SPARE),
                ],
                0,
                20
            ),
            [
                (1, 1, 999, slot::MAIN),
                (4, 7, 0, slot::BAG),
                (5, 55, 0, slot::BAG),
                (6, 55, 0, slot::BAG),
                (7, 6, 0, slot::BAG),
            ],
            "21레벨 무기는 20레벨이 낄 수 없다"
        );
        // 번호가 겹치거나 없거나 넘칠 만큼 크면 새로 매긴다.
        let twins = [(3, 1, 0, slot::MAIN), (3, 1, 0, slot::BAG), (0, 1, 0, 0)];
        assert_eq!(
            restored(&twins, 2, 1),
            [(3, 1, 0, slot::MAIN), (4, 1, 0, 0), (5, 1, 0, 0)]
        );
        assert_eq!(
            restored(&[(u32::MAX, 1, 0, slot::MAIN)], 5, 1),
            [(1, 1, 0, slot::MAIN)]
        );
    }

    #[test]
    fn someone_with_empty_hands_gets_a_weapon() {
        let hand = |items: &[(u32, u8, u16, u8)], level| {
            let all = restored(items, 0, level);
            let held: Vec<_> = all.into_iter().filter(|i| i.3 == slot::MAIN).collect();
            assert_eq!(held.len(), 1);
            held[0].1
        };
        assert_eq!(hand(&[], 30), 1);
        assert_eq!(hand(&[(1, 55, 0, slot::ARMOR)], 30), 1);
        let (weak, strong, spare) = ((1, 7, 0, 0), (2, 11, 0, 0), (3, 13, 0, slot::SPARE));
        assert_eq!(hand(&[weak, strong], 30), 11);
        assert_eq!(hand(&[weak, strong], 20), 7, "낄 수 있는 것만 든다");
        assert_eq!(hand(&[weak, strong, spare], 30), 13, "예비 무기가 먼저다");
    }

    #[test]
    fn filled_weapon_slots_turn_together_in_order() {
        // 카타나, 오브, 쌍칼, 활. 숫자는 (칸, uid)다.
        let turned = |before: &[(u8, u32)], from: u8| {
            let mut items = vec![stack(90, 55, 0, slot::ARMOR), stack(91, 1, 0, slot::BAG)];
            let weapon = |uid: u32| [7, 43, 13, 37][uid as usize - 1];
            items.extend(before.iter().map(|&(s, uid)| stack(uid, weapon(uid), 0, s)));
            let boons = Boons {
                slots: 7,
                ..Boons::default()
            };
            let mut bag = Bag::restore(items, 100, 30, &boons);
            assert!(bag.has_spare(from));
            bag.turn_to(from);
            assert_eq!((bag.items[0].slot, bag.items[1].slot), (slot::ARMOR, 0));
            let mut after: Vec<_> = bag.items[2..].iter().map(|s| (s.slot, s.uid)).collect();
            after.sort_unstable();
            after
        };
        assert_eq!(turned(&[(1, 1), (2, 2)], 2), [(1, 2), (2, 1)]);
        let four = [(1, 1), (2, 2), (5, 3), (6, 4)];
        assert_eq!(turned(&four, 2), [(1, 2), (2, 3), (5, 4), (6, 1)]);
        assert_eq!(turned(&four, 5), [(1, 3), (2, 4), (5, 1), (6, 2)]);
        assert_eq!(turned(&four, 6), [(1, 4), (2, 1), (5, 2), (6, 3)]);
        let gaps = [(1, 1), (5, 3), (7, 4)];
        assert_eq!(turned(&gaps, 5), [(1, 3), (5, 4), (7, 1)]);
    }

    #[test]
    fn weapons_in_closed_slots_go_to_the_bag() {
        let items = |hand: u8| {
            let worn = [(1, 7, hand), (2, 9, 5), (3, 11, 6), (4, 13, 7), (5, 55, 5)];
            worn.map(|(uid, item, slot)| stack(uid, item, 0, slot))
        };
        let slots = |hand: u8, level: u8, slots: u8| {
            let boons = Boons {
                slots,
                ..Boons::default()
            };
            let bag = Bag::restore(items(hand).to_vec(), 9, level, &boons);
            bag.items.iter().map(|s| s.slot).collect::<Vec<u8>>()
        };
        assert_eq!(slots(1, 30, 3), [1, 5, 6, 7, 0]);
        assert_eq!(slots(1, 30, 1), [1, 5, 0, 0, 0]);
        assert_eq!(slots(1, 30, 0), [1, 0, 0, 0, 0]);
        assert_eq!(slots(1, 11, 3), [1, 5, 0, 7, 0], "레벨도 맞아야 한다");
        // 손이 비었으면 더 센 것이 있어도 칸 번호가 작은 낀 무기를 든다.
        assert_eq!(slots(0, 30, 3), [0, 1, 6, 7, 0]);
        assert_eq!(slots(0, 1, 3), [0, 0, 0, 1, 0]);
    }

    #[test]
    fn a_flood_of_items_still_fits_the_message() {
        let mut items = vec![(1, 55, 0, slot::BAG); 400];
        items.push((2, 9, 0, slot::MAIN));
        let kept = restored(&items, 0, 30);
        assert_eq!(kept.len(), MOST_ITEMS);
        assert_eq!(kept.last().unwrap().3, slot::MAIN);
    }
}
