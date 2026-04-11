//! 환생과, 환생하며 고르는 은혜.

use protocol::{ItemStack, ServerMsg, boon, reject, slot};
use serde::Deserialize;

use super::{MAX_LEVEL, Rules, Skill, WEAPON_KINDS};

const KINDS: usize = WEAPON_KINDS as usize;
/// 새로 받은 무기의 번호는 목록이 와야 안다. 그때까지 쓰는 번호이고, 장비의 번호는 1부터다.
pub const NOT_YET: u32 = 0;
/// 환생하면서 새로 받는 무기의 단계와 등급.
const FIRST: (u8, u8) = (1, 0);

#[derive(Deserialize)]
pub struct Rebirth {
    /// 무기 칸 은혜의 최대 횟수.
    max_slots: u8,
    cooldown_step_ms: u32,
    /// 공격력 은혜 하나에 더하는 비율(%).
    pub atk_percent: u32,
    /// 환생 한 번에 최대 체력과 방어력에 더하는 비율(%).
    pub body_percent: u32,
    /// 환생 한 번에 최대 마력에 더하는 비율(%)과 그 끝.
    pub mp_percent: u32,
    pub mp_max_percent: u32,
    /// 이동 은혜를 0번부터 차례로 골랐을 때 한 칸 가는 시간.
    step_ms: Vec<u16>,
}

/// 고른 은혜의 횟수. 무기마다의 것은 무기 번호 순서다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Boons {
    pub slots: u8,
    pub speed: u8,
    cooldowns: [u8; KINDS],
    powers: [u16; KINDS],
}

/// 환생하며 바라는 은혜 하나. `weapon`은 무기마다의 것이 아니면 0이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wish {
    pub boon: u8,
    pub weapon: u8,
}

/// 환생을 청하는 사람의 지금.
#[derive(Debug, Clone, Copy)]
pub struct Life<'a> {
    pub level: u8,
    pub in_town: bool,
    pub boons: &'a Boons,
    pub items: &'a [ItemStack],
}

impl Boons {
    /// `Boons`가 아니거나 무기 종류만큼 오지 않았으면 `None`.
    pub fn heard(msg: &ServerMsg) -> Option<Self> {
        let ServerMsg::Boons {
            slots,
            speed,
            cooldowns,
            powers,
        } = msg
        else {
            return None;
        };
        Some(Self {
            slots: *slots,
            speed: *speed,
            cooldowns: cooldowns.as_slice().try_into().ok()?,
            powers: powers.as_slice().try_into().ok()?,
        })
    }

    #[cfg(test)]
    pub fn msg(&self) -> ServerMsg {
        ServerMsg::Boons {
            slots: self.slots,
            speed: self.speed,
            cooldowns: self.cooldowns.to_vec(),
            powers: self.powers.to_vec(),
        }
    }

    /// 환생한 횟수.
    pub fn total(&self) -> u16 {
        let cooldowns = self.cooldowns.iter().map(|&times| u16::from(times));
        let few = [self.slots.into(), self.speed.into()];
        let all = few.into_iter().chain(cooldowns).chain(self.powers);
        all.fold(0, u16::saturating_add)
    }

    pub fn cooldown(&self, weapon: u8) -> u8 {
        self.cooldowns[usize::from(weapon) - 1]
    }

    pub fn power(&self, weapon: u8) -> u16 {
        self.powers[usize::from(weapon) - 1]
    }

    /// 함께 전념할 수 있는 무기 종류의 수.
    pub fn kinds_at_once(&self) -> u32 {
        1 + u32::from(self.slots)
    }

    /// 손 말고 무기를 넣을 수 있는 칸들. 번호 순서다.
    pub fn sheaths(&self) -> impl Iterator<Item = u8> + use<> {
        [slot::SPARE]
            .into_iter()
            .chain(slot::EXTRA..slot::EXTRA.saturating_add(self.slots))
    }

    /// 하나 더 골랐을 때.
    pub fn with(mut self, wish: Wish) -> Self {
        let kind = usize::from(wish.weapon).saturating_sub(1);
        match wish.boon {
            boon::SLOT => self.slots = self.slots.saturating_add(1),
            boon::SPEED => self.speed = self.speed.saturating_add(1),
            boon::COOLDOWN => self.cooldowns[kind] = self.cooldowns[kind].saturating_add(1),
            _ => self.powers[kind] = self.powers[kind].saturating_add(1),
        }
        self
    }
}

impl Wish {
    /// 있는 은혜이고, 무기를 골라야 하는 것에만 골랐는지.
    fn makes_sense(self) -> bool {
        match self.boon {
            boon::SLOT | boon::SPEED => self.weapon == 0,
            boon::COOLDOWN | boon::POWER => (1..=WEAPON_KINDS).contains(&self.weapon),
            _ => false,
        }
    }
}

impl Rules {
    /// `skill`의 재사용(ms). `times`는 그 무기의 재사용 은혜.
    pub fn cooldown_ms(&self, skill: &Skill, times: u16) -> u32 {
        let rebirth = &self.rebirth;
        let less = rebirth.cooldown_step_ms * u32::from(times);
        skill.cooldown_ms.saturating_sub(less)
    }

    /// 한 칸 가는 시간. 없는 횟수면 `None`.
    pub fn step_ms(&self, speed: u8) -> Option<u16> {
        self.rebirth.step_ms.get(usize::from(speed)).copied()
    }

    /// 한 칸을 이 시간에 가려면 이동 은혜를 몇 번 골라야 하는지. 그런 빠르기가 없으면 `None`.
    pub fn speed_of(&self, step_ms: u16) -> Option<u16> {
        let at = self.rebirth.step_ms.iter().position(|&ms| ms == step_ms)?;
        Some(at as u16)
    }

    /// 은혜의 횟수가 끝을 넘지 않았는지.
    pub fn boons_fit(&self, boons: &Boons) -> bool {
        let skills_fit = (1..=WEAPON_KINDS).all(|weapon| {
            let times = boons.cooldown(weapon);
            times == 0 || self.still_shortens(weapon, times - 1)
        });
        boons.slots <= self.rebirth.max_slots && self.step_ms(boons.speed).is_some() && skills_fit
    }

    /// 더 고를 수 있는 은혜인지. 공격력에는 끝이 없다.
    pub fn is_left(&self, wish: Wish, boons: &Boons) -> bool {
        match wish.boon {
            boon::SLOT => boons.slots < self.rebirth.max_slots,
            boon::SPEED => self.step_ms(boons.speed.saturating_add(1)).is_some(),
            boon::COOLDOWN => self.still_shortens(wish.weapon, boons.cooldown(wish.weapon)),
            _ => true,
        }
    }

    /// 재사용 은혜가 `times`번인 무기에 하나 더 고르면 줄어드는 스킬이 있는지.
    fn still_shortens(&self, weapon: u8, times: u8) -> bool {
        let times = u16::from(times);
        let mut mine = self.skills.iter().filter(|skill| skill.weapon == weapon);
        mine.any(|skill| self.cooldown_ms(skill, times + 1) < self.cooldown_ms(skill, times))
    }

    /// 환생한 뒤의 은혜와 장비. 할 수 없으면 처음 걸리는 까닭 하나를 거절 번호로 돌려준다.
    pub fn reborn(&self, wish: Wish, life: &Life<'_>) -> Result<(Boons, Vec<ItemStack>), u8> {
        if !life.in_town {
            return Err(reject::OUT_OF_RANGE);
        }
        if life.level < MAX_LEVEL {
            return Err(reject::LEVEL_TOO_LOW);
        }
        if !wish.makes_sense() {
            return Err(reject::NOT_FOUND);
        }
        if !self.is_left(wish, life.boons) {
            return Err(reject::MAX_BOON);
        }
        let items = self.first_gear(life.items);
        let loose = items.iter().filter(|stack| stack.slot == slot::BAG);
        if loose.count() > self.bag_size {
            return Err(reject::INVENTORY_FULL);
        }
        Ok((life.boons.with(wish), items))
    }

    /// 1레벨이 되었을 때의 장비. 못 끼는 것은 가방으로 가고, 손에는 하던 종류의 1레벨 무기 가운데
    /// 가장 센 것을 든다. 하나도 없으면 새로 받는다([`NOT_YET`]).
    fn first_gear(&self, items: &[ItemStack]) -> Vec<ItemStack> {
        let mut items = items.to_vec();
        let for_all = |stack: &ItemStack| self.item(stack.item).is_some_and(|gear| gear.level <= 1);
        let kind = |stack: &ItemStack| self.item(stack.item)?.weapon;
        let Some(mine) = items
            .iter()
            .find(|stack| stack.slot == slot::MAIN)
            .and_then(kind)
        else {
            return items;
        };
        for stack in &mut items {
            if stack.slot == slot::MAIN || !for_all(stack) {
                stack.slot = slot::BAG;
            }
        }
        let atk = |stack: &ItemStack| self.gear(stack.item, stack.plus).map(|gear| gear.atk);
        let same = items
            .iter_mut()
            .filter(|stack| for_all(stack) && kind(stack) == Some(mine));
        let best = same.max_by_key(|stack| (atk(stack), std::cmp::Reverse(stack.uid)));
        if let Some(best) = best {
            best.slot = slot::MAIN;
        } else {
            let first =
                |item: &&super::Item| item.weapon == Some(mine) && (item.tier, item.grade) == FIRST;
            items.extend(self.items.iter().find(first).map(|item| ItemStack {
                uid: NOT_YET,
                item: item.id,
                plus: 0,
                slot: slot::MAIN,
            }));
        }
        items
    }

    /// 무기 바꾸기. `to` 칸의 무기가 손에 오도록 찬 무기 칸들을 차례를 지켜 돌린다.
    /// `to`가 찬 예비 칸이나 추가 칸이 아니면 아무것도 바꾸지 않고 `false`.
    pub fn turn(&self, items: &mut [ItemStack], to: u8) -> bool {
        let all = [slot::MAIN, slot::SPARE]
            .into_iter()
            .chain(slot::EXTRA..slot::EXTRA + self.rebirth.max_slots);
        let full: Vec<u8> = all
            .filter(|&slot| items.iter().any(|stack| stack.slot == slot))
            .collect();
        let place = |slot: u8| full.iter().position(|&own| own == slot);
        let Some(turns) = place(to).filter(|&at| at > 0) else {
            return false;
        };
        for stack in items {
            if let Some(at) = place(stack.slot) {
                stack.slot = full[(at + full.len() - turns) % full.len()];
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::RULES;
    use super::*;

    const KATANA: u8 = 2;
    const ORB: u8 = 8;

    fn wish(boon: u8, weapon: u8) -> Wish {
        Wish { boon, weapon }
    }

    fn many(boon: u8, weapon: u8, times: usize) -> Boons {
        (0..times).fold(Boons::default(), |boons, _| boons.with(wish(boon, weapon)))
    }

    /// `(item, plus, slot)`마다 1번부터 번호를 붙인다.
    fn bag(items: &[(u8, u8, u8)]) -> Vec<ItemStack> {
        let stack = |(&(item, plus, slot), uid): (&(u8, u8, u8), u32)| ItemStack {
            uid,
            item,
            plus: plus.into(),
            slot,
        };
        items.iter().zip(1..).map(stack).collect()
    }

    fn try_with(items: &[ItemStack]) -> Result<Vec<ItemStack>, u8> {
        let life = Life {
            level: MAX_LEVEL,
            in_town: true,
            boons: &Boons::default(),
            items,
        };
        let (boons, items) = RULES.reborn(wish(boon::SLOT, 0), &life)?;
        assert_eq!((boons.slots, boons.total()), (1, 1));
        Ok(items)
    }

    fn in_slot(items: &[ItemStack], slot: u8) -> Option<(u32, u8, u16)> {
        let found = items.iter().find(|stack| stack.slot == slot)?;
        Some((found.uid, found.item, found.plus))
    }

    fn loose(items: &[ItemStack]) -> usize {
        items.iter().filter(|stack| stack.slot == slot::BAG).count()
    }

    #[test]
    fn cooldowns_shrink_a_second_at_a_time_down_to_nothing() {
        let katana = RULES.skills.iter().filter(|skill| skill.weapon == KATANA);
        let mut by_key: Vec<_> = katana.collect();
        by_key.sort_by_key(|skill| skill.id);
        let seconds = |times| -> Vec<f64> {
            let ms = by_key.iter().map(|skill| RULES.cooldown_ms(skill, times));
            ms.map(|ms| f64::from(ms) / 1000.0).collect()
        };
        assert_eq!(
            seconds(0),
            [4.0, 6.0, 8.0, 11.0, 22.0, 16.0, 11.0, 28.0, 180.0, 7.0]
        );
        assert_eq!(
            seconds(1),
            [3.0, 5.0, 7.0, 10.0, 21.0, 15.0, 10.0, 27.0, 179.0, 6.0]
        );
        assert_eq!(
            seconds(2),
            [2.0, 4.0, 6.0, 9.0, 20.0, 14.0, 9.0, 26.0, 178.0, 5.0]
        );
        assert_eq!(
            seconds(14),
            [0.0, 0.0, 0.0, 0.0, 8.0, 2.0, 0.0, 14.0, 166.0, 0.0]
        );
        assert_eq!(
            seconds(28),
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 152.0, 0.0]
        );
        assert_eq!(seconds(180), [0.0; 10]);
        assert_eq!(seconds(u16::MAX), seconds(180));
    }

    #[test]
    fn a_boon_can_be_chosen_until_it_changes_nothing() {
        let most = |boon, weapon| {
            let mut boons = Boons::default();
            let wish = wish(boon, weapon);
            while RULES.is_left(wish, &boons) && boons.total() < 1000 {
                boons = boons.with(wish);
            }
            assert!(RULES.boons_fit(&boons));
            boons.total()
        };
        // 필살기가 0초가 될 때까지라 근접과 오브는 180번, 나머지는 120번이다.
        let cooldowns: Vec<u16> = (1..=WEAPON_KINDS)
            .map(|kind| most(boon::COOLDOWN, kind))
            .collect();
        assert_eq!(cooldowns, [180, 180, 180, 180, 180, 120, 120, 180, 120]);
        assert_eq!((most(boon::SLOT, 0), most(boon::SPEED, 0)), (7, 4));
        assert_eq!(most(boon::POWER, ORB), 1000, "끝이 없다");
        assert!(!RULES.boons_fit(&many(boon::SLOT, 0, 8)));
        assert!(!RULES.boons_fit(&many(boon::SPEED, 0, 5)));
        assert!(!RULES.boons_fit(&many(boon::COOLDOWN, KATANA, 181)));
    }

    #[test]
    fn steps_get_quicker_four_times() {
        assert_eq!(
            [0, 1, 2, 3, 4, 5].map(|speed| RULES.step_ms(speed)),
            [Some(300), Some(200), Some(150), Some(100), Some(75), None]
        );
        assert_eq!((RULES.speed_of(150), RULES.speed_of(250)), (Some(2), None));
    }

    #[test]
    fn the_first_reason_against_a_rebirth_wins() {
        let katana = bag(&[(7, 0, slot::MAIN)]);
        let fast = many(boon::SPEED, 0, 4);
        let answer = |level, in_town, wish| {
            let life = Life {
                level,
                in_town,
                boons: &fast,
                items: &katana,
            };
            RULES.reborn(wish, &life).map(|(boons, _)| boons.total())
        };
        let nothing = wish(9, 0);
        assert_eq!(answer(29, false, nothing), Err(reject::OUT_OF_RANGE));
        assert_eq!(answer(29, true, nothing), Err(reject::LEVEL_TOO_LOW));
        for bad in [(0, 0), (5, 0), (2, 0), (2, 10), (3, 0), (1, 1), (4, 2)] {
            let bad = answer(30, true, wish(bad.0, bad.1));
            assert_eq!(bad, Err(reject::NOT_FOUND));
        }
        assert_eq!(answer(30, true, wish(4, 0)), Err(reject::MAX_BOON));
        assert_eq!(answer(30, true, wish(3, 9)), Ok(5));
    }

    /// 손 먹구름 카타나+6, 예비 서리 오브, 추가 5번 나무 쌍칼, 3단계 갑옷과 장신구, 가방 12개.
    fn rich(loose: [(u8, u8); 2]) -> Vec<ItemStack> {
        let mut items = vec![
            (12, 6, slot::MAIN),
            (47, 0, slot::SPARE),
            (13, 0, slot::EXTRA),
            (60, 0, slot::ARMOR),
            (65, 0, slot::ACCESSORY),
        ];
        items.extend(loose.map(|(item, plus)| (item, plus, slot::BAG)));
        items.extend([(57, 0, slot::BAG); 10]);
        bag(&items)
    }

    #[test]
    fn a_newborn_holds_the_best_first_weapon_of_the_same_kind() {
        // 무쇠 카타나+3(공격력 10)보다 나무 카타나+10(14)이 세다.
        let items = try_with(&rich([(8, 3), (7, 10)])).unwrap();
        assert_eq!(in_slot(&items, slot::MAIN), Some((7, 7, 10)));
        assert_eq!(in_slot(&items, slot::EXTRA), Some((3, 13, 0)));
        for slot in [slot::SPARE, slot::ARMOR, slot::ACCESSORY] {
            assert_eq!(in_slot(&items, slot), None);
        }
        assert_eq!(loose(&items), 15);
        // 가방에 1레벨 카타나가 없으면 나무 카타나를 새로 받는다.
        let items = try_with(&rich([(9, 0), (55, 0)])).unwrap();
        assert_eq!(in_slot(&items, slot::MAIN), Some((NOT_YET, 7, 0)));
        assert_eq!(loose(&items), 16);
    }

    #[test]
    fn a_weaker_first_weapon_is_pushed_out_into_the_bag() {
        let with_loose = |loose| {
            let mut items = vec![(7, 2, slot::MAIN), (7, 10, slot::SPARE)];
            items.extend(vec![(57, 0, slot::BAG); loose]);
            try_with(&bag(&items))
        };
        assert_eq!(with_loose(30), Err(reject::INVENTORY_FULL));
        let items = with_loose(29).unwrap();
        assert_eq!(in_slot(&items, slot::MAIN), Some((2, 7, 10)));
        assert_eq!(in_slot(&items, slot::SPARE), None);
        assert_eq!(loose(&items), 30);
        // 공격력이 같으면 번호가 작은 것.
        let same = [
            (12, 0, slot::MAIN),
            (7, 0, slot::EXTRA),
            (7, 0, slot::SPARE),
        ];
        let items = try_with(&bag(&same)).unwrap();
        assert_eq!(in_slot(&items, slot::MAIN), Some((2, 7, 0)));
        assert_eq!(in_slot(&items, slot::SPARE), Some((3, 7, 0)));
    }

    #[test]
    fn swapping_turns_every_full_weapon_slot_in_order() {
        const TWIN: u8 = 3;
        const BOW: u8 = 7;
        // 무기 종류를 그 종류의 첫 장비로 적는다.
        let turned = |held: &[(u8, u8)], to| {
            let kinds: Vec<_> = held
                .iter()
                .map(|&(slot, kind)| (kind * 6 - 5, 0, slot))
                .collect();
            let mut items = bag(&kinds);
            assert!(RULES.turn(&mut items, to));
            items.sort_by_key(|stack| stack.slot);
            let kind = |stack: &ItemStack| RULES.weapon_of(stack.item).unwrap().id;
            let after = items.iter().map(|stack| (stack.slot, kind(stack)));
            after.collect::<Vec<_>>()
        };
        assert_eq!(turned(&[(1, KATANA), (2, ORB)], 2), [(1, ORB), (2, KATANA)]);
        let four = [(1, KATANA), (2, ORB), (5, TWIN), (6, BOW)];
        assert_eq!(
            turned(&four, 2),
            [(1, ORB), (2, TWIN), (5, BOW), (6, KATANA)]
        );
        assert_eq!(
            turned(&four, 5),
            [(1, TWIN), (2, BOW), (5, KATANA), (6, ORB)]
        );
        assert_eq!(
            turned(&[(1, KATANA), (5, TWIN), (7, BOW)], 5),
            [(1, TWIN), (5, BOW), (7, KATANA)]
        );
        let mut items = bag(&[(7, 0, slot::MAIN), (55, 0, slot::ARMOR)]);
        let before = items.clone();
        for empty in [0, 1, 2, 3, 4, 5, 12] {
            assert!(!RULES.turn(&mut items, empty));
        }
        assert_eq!(items, before);
    }
}
