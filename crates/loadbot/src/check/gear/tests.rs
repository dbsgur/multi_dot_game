use super::*;
use crate::rules::tests::RULES;

/// 나무 언월도(판매 20), 무쇠 언월도(60), 나무 카타나(20), 무명옷(20).
const GLAIVE: u8 = 1;
const IRON_GLAIVE: u8 = 2;
const KATANA: u8 = 7;
const ROBE: u8 = 55;

fn stack(uid: u32, item: u8, slot: u8) -> ItemStack {
    ItemStack {
        uid,
        item,
        plus: 0,
        slot,
    }
}

struct Ledger {
    gear: Gear,
    stats: OwnStats,
    items: Vec<ItemStack>,
}

impl Ledger {
    /// 언월도를 들고 `loose`를 가방에 넣은, 1,000골드와 물약 다섯 개씩 가진 5레벨.
    fn new(loose: &[(u32, u8)]) -> Self {
        let mut items = vec![stack(1, GLAIVE, slot::MAIN)];
        items.extend(loose.iter().map(|&(uid, item)| stack(uid, item, slot::BAG)));
        let mut gear = Gear::default();
        let mut out = Findings::default();
        gear.start(&items, 5, &RULES, &mut out);
        assert_eq!(out.kinds(), []);
        let stats = OwnStats {
            level: 5,
            exp: 0,
            hp: 1,
            max_hp: 1,
            mp: 1,
            max_mp: 1,
            atk: 1,
            def: 1,
            gold: 1_000,
            hp_potion: 5,
            mp_potion: 5,
        };
        Self { gear, stats, items }
    }

    /// 가방이 가득 찼다. 2번부터 31번까지 무쇠 언월도이고 마지막 하나만 나무 카타나다.
    fn full() -> Self {
        let mut loose: Vec<_> = (2..32).map(|uid| (uid, IRON_GLAIVE)).collect();
        loose[29].1 = KATANA;
        Self::new(&loose)
    }

    /// `trade`가 일어난 뒤의 장비와 골드, 체력 물약이 `self`에 적힌 대로일 때 찾아낸 위반.
    fn settle(&mut self, trade: Trade, gold: u32) -> Vec<Violation> {
        let now = OwnStats { gold, ..self.stats };
        self.settle_as(trade, now)
    }

    fn settle_as(&mut self, mut trade: Trade, now: OwnStats) -> Vec<Violation> {
        if self.items != self.gear.items() {
            trade.inventory = Some(self.items.clone());
        }
        let mut out = Findings::default();
        self.gear
            .settle(9, &self.stats, &now, &trade, &RULES, &mut out);
        self.stats = now;
        out.kinds()
    }

    fn slot(&mut self, uid: u32, slot: u8) {
        let found = self.items.iter_mut().find(|stack| stack.uid == uid);
        found.unwrap().slot = slot;
    }
}

fn nothing() -> Trade {
    Trade::default()
}

fn finds(finds: &[ServerMsg]) -> Trade {
    Trade {
        finds: finds.to_vec(),
        ..nothing()
    }
}

#[test]
fn buying_costs_the_price_and_adds_one_new_thing() {
    let buy = |entry, count| ClientMsg::Buy { entry, count };
    let mut me = Ledger::new(&[]);
    me.gear.asked(&buy(1, 3));
    let now = OwnStats {
        gold: 976,
        hp_potion: 8,
        ..me.stats
    };
    assert_eq!(me.settle_as(nothing(), now), []);
    assert!(me.gear.deal().is_none(), "끝난 거래");

    me.gear.asked(&buy(3, 1));
    assert_eq!(me.settle(nothing(), 976), [], "아직 답이 오지 않았다");
    assert!(me.gear.deal().is_some());
    me.items.push(stack(2, GLAIVE, slot::BAG));
    assert_eq!(me.settle(nothing(), 946), []);

    me.items.push(stack(3, GLAIVE, slot::BAG));
    assert_eq!(
        me.settle(nothing(), 946),
        [Violation::WrongGear],
        "산 적 없다"
    );
    me.gear.asked(&buy(3, 1));
    me.items.push(stack(4, GLAIVE, slot::BAG));
    let wrong = [Violation::WrongPurse];
    assert_eq!(me.settle(nothing(), 946), wrong, "값을 내지 않았다");
}

#[test]
fn selling_pays_the_full_price_once() {
    let mut me = Ledger::new(&[(2, ROBE), (3, ROBE)]);
    me.gear.asked(&ClientMsg::Sell { uid: 2 });
    me.items.remove(1);
    assert_eq!(me.settle(nothing(), 1_020), []);
    assert_eq!(me.settle(nothing(), 1_040), [Violation::WrongPurse]);
    me.items.remove(1);
    assert_eq!(me.settle(nothing(), 1_040), [Violation::WrongGear]);
}

#[test]
fn enhancing_takes_gold_even_when_it_fails_but_never_fails_early() {
    let enhance = |plus: u8, ok: bool, gold: u32| {
        let mut me = Ledger::new(&[(2, ROBE)]);
        me.items[1].plus = plus;
        me.gear = Gear::default();
        me.gear
            .start(&me.items, 5, &RULES, &mut Findings::default());
        me.gear.asked(&ClientMsg::Enhance { uid: 2 });
        me.items[1].plus += u8::from(ok);
        let trade = Trade {
            enhanced: Some((2, ok, plus + u8::from(ok))),
            ..nothing()
        };
        me.settle(trade, gold)
    };
    assert_eq!(enhance(0, true, 970), []);
    assert_eq!(enhance(3, false, 880), []);
    assert_eq!(enhance(3, false, 1_000), [Violation::WrongPurse]);
    assert_eq!(
        enhance(0, false, 970),
        [Violation::WrongGear],
        "+3까지는 100%"
    );
    let unasked = Trade {
        enhanced: Some((1, false, 0)),
        ..nothing()
    };
    let mut me = Ledger::new(&[]);
    assert_eq!(me.settle(unasked, 1_000), [Violation::WrongGear]);
}

#[test]
fn gear_moves_only_between_the_slots_asked_for() {
    let mut me = Ledger::new(&[(2, IRON_GLAIVE), (3, ROBE)]);
    let equip = |uid, slot| ClientMsg::Equip { uid, slot };
    me.gear.asked(&equip(2, slot::MAIN));
    me.slot(1, slot::BAG);
    me.slot(2, slot::MAIN);
    assert_eq!(me.settle(nothing(), 1_000), []);
    me.gear.asked(&equip(1, slot::SPARE));
    me.slot(1, slot::SPARE);
    assert_eq!(me.settle(nothing(), 1_000), []);
    let swapped = Trade {
        swapped: true,
        ..nothing()
    };
    me.slot(1, slot::MAIN);
    me.slot(2, slot::SPARE);
    assert_eq!(me.settle(swapped, 1_000), []);
    me.gear.asked(&ClientMsg::Unequip { uid: 2 });
    me.slot(2, slot::BAG);
    assert_eq!(me.settle(nothing(), 1_000), []);
    me.slot(3, slot::ARMOR);
    assert_eq!(me.settle(nothing(), 1_000), [Violation::WrongGear]);
}

#[test]
fn a_full_bag_sells_its_cheapest_plain_thing_for_half() {
    let loot = |uid, item| ServerMsg::Loot { uid, item };
    let sold = |item, gold| ServerMsg::AutoSold {
        item,
        plus: 0,
        gold,
    };
    // 나무 카타나(판매 20)를 팔고 새 무쇠 언월도를 넣는다.
    let mut me = Ledger::full();
    me.items.pop();
    me.items.push(stack(32, IRON_GLAIVE, slot::BAG));
    let trade = finds(&[sold(KATANA, 10), loot(32, IRON_GLAIVE)]);
    assert_eq!(me.settle(trade, 1_010), []);
    // 새것이 가장 싸면 새것이 팔린다.
    assert_eq!(me.settle(finds(&[sold(ROBE, 10)]), 1_020), []);

    let wrong = [Violation::WrongGear];
    let mut me = Ledger::full();
    assert_eq!(
        me.settle(finds(&[sold(IRON_GLAIVE, 30)]), 1_030),
        wrong,
        "더 싼 것이 있다"
    );
    let mut me = Ledger::full();
    assert_eq!(
        me.settle(finds(&[sold(ROBE, 20)]), 1_020),
        wrong,
        "제값에 팔림"
    );
    let mut me = Ledger::new(&[]);
    assert_eq!(me.settle(finds(&[sold(ROBE, 10)]), 1_010), wrong, "빈 가방");
}

#[test]
fn loot_is_new_and_within_my_reach() {
    let mut me = Ledger::new(&[]);
    let loot = |me: &mut Ledger, uid, item| {
        me.items.push(stack(uid, item, slot::BAG));
        me.settle(finds(&[ServerMsg::Loot { uid, item }]), 1_000)
    };
    assert_eq!(loot(&mut me, 5, ROBE), []);
    assert_eq!(
        loot(&mut me, 6, 3),
        [Violation::WrongGear],
        "2단계는 6레벨부터"
    );
    me.items.remove(1);
    let sell = ClientMsg::Sell { uid: 5 };
    me.gear.asked(&sell);
    assert_eq!(me.settle(nothing(), 1_020), []);
    // 판 것의 번호를 다시 쓴다.
    me.items.push(stack(5, ROBE, slot::BAG));
    me.items.sort_by_key(|stack| stack.uid);
    let again = finds(&[ServerMsg::Loot { uid: 5, item: ROBE }]);
    assert_eq!(me.settle(again, 1_020), [Violation::BadGear]);
}

#[test]
fn every_slot_holds_at_most_one_fitting_thing() {
    let listed = |change: fn(&mut Vec<ItemStack>)| {
        let mut items = vec![stack(1, GLAIVE, slot::MAIN), stack(2, ROBE, slot::ARMOR)];
        change(&mut items);
        let mut out = Findings::default();
        Gear::default().start(&items, 5, &RULES, &mut out);
        out.kinds()
    };
    assert_eq!(listed(|_| {}), []);
    let wrong = [Violation::BadGear];
    assert_eq!(listed(|items| items[1].uid = 1), wrong, "겹친 번호");
    assert_eq!(listed(|items| items[1].slot = slot::ACCESSORY), wrong);
    assert_eq!(listed(|items| items[0].slot = slot::BAG), wrong, "빈손");
    assert_eq!(listed(|items| items[0].item = 3), wrong, "11레벨부터");
    assert_eq!(listed(|items| items[0].plus = 11), wrong);
    assert_eq!(listed(|items| items[0].item = 0), wrong, "없는 장비");
    let full = |items: &mut Vec<ItemStack>| {
        items.extend((3..34).map(|uid| stack(uid, ROBE, slot::BAG)));
    };
    assert_eq!(listed(full), wrong, "31개");
}
