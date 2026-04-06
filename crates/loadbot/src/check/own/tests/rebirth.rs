//! 내가 청한 환생과 그 답.

use protocol::boon;

use super::*;
use crate::rules::Wish;

const WRONG: [Violation; 1] = [Violation::BadRebirth];
/// 21레벨부터 드는 언월도.
const HEAVY_GLAIVE: u8 = 5;
const POWER: Wish = Wish {
    boon: boon::POWER,
    weapon: 1,
};

fn stack(uid: u32, item: u8, slot: u8) -> ItemStack {
    ItemStack {
        uid,
        item,
        plus: 0,
        slot,
    }
}

/// 무거운 언월도를 들고 가방에 나무 언월도 `spares`개를 넣은 30레벨. 전념이 셋 쌓였다.
fn elder(at: Pos, level: u8, spares: u32) -> Me {
    let mut truth = Truth::new(level);
    truth.items[0].item = HEAVY_GLAIVE;
    let spares = (2..2 + spares).map(|uid| stack(uid, GLAIVE, slot::BAG));
    truth.items.extend(spares);
    truth.gold = 77;
    truth.hp = truth.ability().max_hp;
    let mut me = Me::at(at, truth);
    me.own
        .focus
        .start((&FOCUS, 0), level, 1, &RULES, &mut Findings::default());
    assert_eq!(me.kinds(), []);
    me
}

const FOCUS: [u8; 9] = [3, 0, 0, 0, 0, 0, 0, 0, 0];

fn pray(me: &mut Me, Wish { boon, weapon }: Wish) {
    me.own.asked(&ClientMsg::Rebirth { boon, weapon });
}

/// 공격력 은혜를 고르고 환생한 다음의 나. 2번 나무 언월도를 든다.
fn newborn(me: &Me) -> Truth {
    newborn_with(me, None)
}

/// 새로 받은 장비가 있으면 그것까지.
fn newborn_with(me: &Me, given: Option<ItemStack>) -> Truth {
    let mut items = me.truth.items.clone();
    for stack in &mut items {
        stack.slot = match stack.uid {
            2 => slot::MAIN,
            _ => slot::BAG,
        };
    }
    items.extend(given);
    let mut truth = Truth {
        items,
        gold: me.truth.gold,
        boons: me.truth.boons.with(POWER),
        ..Truth::new(1)
    };
    truth.hp = truth.ability().max_hp;
    truth
}

/// `truth`가 된 환생을 알리는 프레임.
fn told(truth: &Truth) -> Vec<ServerMsg> {
    vec![
        ServerMsg::Reborn {
            id: ME,
            rebirths: truth.boons.total(),
            step_ms: 300,
        },
        ServerMsg::Weapon {
            id: ME,
            item: GLAIVE,
            plus: 0,
        },
        truth.list(),
        ServerMsg::Focus {
            counts: FOCUS.to_vec(),
            band: 0,
        },
        truth.boons.msg(),
        truth.stats(),
    ]
}

/// 환생하면서 `change`만큼 틀렸을 때 무엇이 잘못됐다고 하는지.
fn born_with(change: impl FnOnce(&mut Truth, &mut Vec<ServerMsg>)) -> Vec<Violation> {
    let mut me = elder(TOWN, 30, 2);
    pray(&mut me, POWER);
    let mut truth = newborn(&me);
    let mut msgs = told(&truth);
    change(&mut truth, &mut msgs);
    me.next(1, &msgs);
    me.kinds()
}

#[test]
fn a_new_life_keeps_the_focus_and_the_gold_and_adds_the_boon() {
    let mut me = elder(TOWN, 30, 2);
    pray(&mut me, POWER);
    let truth = newborn(&me);
    me.next(1, &told(&truth));
    assert_eq!(me.kinds(), []);
    assert_eq!(me.own.focus(), FOCUS);
    assert_eq!((me.own.boons().power(1), me.own.boons().total()), (1, 1));
    // 나무 언월도를 든 1레벨의 공격력 14가 10% 는다.
    assert_eq!(me.own.stats().unwrap().atk, 15);
    assert!(!me.own.is_waiting());
    me.next(1, &[]);
    assert_eq!(me.kinds(), []);
}

#[test]
fn every_message_of_a_new_life_must_come_and_be_right() {
    let without = |at: usize| born_with(|_, msgs| _ = msgs.remove(at));
    for (at, what) in [(1, "Weapon"), (2, "Inventory"), (3, "Focus"), (4, "Boons")] {
        assert!(without(at).contains(&WRONG[0]), "{what}이 없다");
    }
    assert!(without(5).contains(&WRONG[0]), "Stats가 없다");
    let replaced = |at: usize, msg: ServerMsg| born_with(|_, msgs| msgs[at] = msg);
    let reborn = |rebirths, step_ms| ServerMsg::Reborn {
        id: ME,
        rebirths,
        step_ms,
    };
    assert_eq!(replaced(0, reborn(2, 300)), WRONG);
    assert_eq!(replaced(0, reborn(1, 200)), WRONG, "고르지 않은 이동");
    let focus = |counts: [u8; 9], band| ServerMsg::Focus {
        counts: counts.to_vec(),
        band,
    };
    let lost = [Violation::BadFocus];
    assert_eq!(replaced(3, focus([0; 9], 0)), lost, "쌓인 전념을 잃음");
    assert_eq!(replaced(3, focus(FOCUS, 1)), lost, "이어지는 구간");
    let other = Wish {
        boon: boon::COOLDOWN,
        weapon: 1,
    };
    for boons in [
        Boons::default(),
        Boons::default().with(other),
        Boons::default().with(POWER).with(POWER),
    ] {
        let kinds = replaced(4, boons.msg());
        assert!(kinds.contains(&Violation::BadBoons), "{boons:?}");
    }
}

#[test]
fn a_new_life_begins_in_the_first_town() {
    let born = |from: Pos, to: &[ServerMsg]| {
        let mut me = elder(from, 30, 2);
        pray(&mut me, POWER);
        let msgs = [&told(&newborn(&me)), to].concat();
        me.next(1, &msgs);
        me.kinds()
    };
    let east = (336, 119);
    assert_eq!(born(east, &[teleport(ME, (120, 136))]), []);
    assert_eq!(born(east, &[]), WRONG, "그 자리에");
    assert_eq!(born(east, &[teleport(ME, (119, 128))]), WRONG, "아홉 칸");
    // 이미 처음 마을이면 서 있던 그대로다.
    assert_eq!(born((110, 110), &[]), []);
    assert_eq!(born((110, 110), &[teleport(ME, TOWN)]), WRONG);
}

#[test]
fn a_new_life_starts_from_nothing_but_full() {
    let stats = |change: fn(&mut Truth)| {
        born_with(|truth, msgs| {
            change(truth);
            msgs[5] = truth.stats();
        })
    };
    assert_eq!(stats(|_| {}), []);
    assert_eq!(stats(|t| t.exp = 5), [Violation::LostProgress]);
    assert_eq!(stats(|t| t.hp -= 1), [Violation::UnexplainedVitals]);
    assert_eq!(stats(|t| t.mp -= 1), [Violation::UnexplainedVitals]);
    assert_eq!(stats(|t| t.gold += 1), [Violation::WrongPurse]);
    assert!(stats(|t| t.level = 2).contains(&Violation::LostProgress));

    let gear = |change: fn(&mut Truth)| {
        born_with(|truth, msgs| {
            change(truth);
            msgs[2] = truth.list();
        })
    };
    let wrong = Violation::WrongGear;
    assert!(gear(|t| _ = t.items.pop()).contains(&wrong), "하나를 잃음");
    let second = |t: &mut Truth| (t.items[1].slot, t.items[2].slot) = (slot::BAG, slot::MAIN);
    assert!(gear(second).contains(&wrong), "번호가 작은 것을 든다");
}

#[test]
fn a_rebirth_heals_out_loud_only_when_it_shows() {
    let healed = hit(ME, ME, 100, HEAL, 100);
    let born = |hurt: bool, tell: bool| {
        let mut me = elder(TOWN, 30, 2);
        if hurt {
            me.truth.hp /= 2;
            me = Me::at(TOWN, me.truth);
            me.own
                .focus
                .start((&FOCUS, 0), 30, 1, &RULES, &mut Findings::default());
        }
        pray(&mut me, POWER);
        let mut msgs = told(&newborn(&me));
        if tell {
            msgs.insert(2, healed.clone());
        }
        me.next(1, &msgs);
        me.kinds()
    };
    assert_eq!((born(true, true), born(false, false)), (vec![], vec![]));
    assert_eq!(born(true, false), WRONG);
    assert_eq!(born(false, true), WRONG);
}

#[test]
fn a_beginner_without_a_weapon_is_given_a_wooden_one() {
    let given = |uid| {
        let mut me = elder(TOWN, 30, 0);
        pray(&mut me, POWER);
        let given = stack(uid, GLAIVE, slot::MAIN);
        let truth = newborn_with(&me, Some(given));
        me.next(1, &told(&truth));
        me.kinds()
    };
    assert_eq!(given(2), []);
    assert!(given(1).contains(&Violation::BadGear), "있던 번호");
}

#[test]
fn each_refusal_must_give_the_first_reason() {
    let refused = |me: &mut Me, wish, code| {
        pray(me, wish);
        me.next(1, &[ServerMsg::Reject { code }]);
        let kinds: Vec<_> = me.found.drain().map(|found| found.kind).collect();
        assert!(!me.own.is_waiting() || kinds.is_empty());
        (kinds, me.own.is_waiting())
    };
    let nothing = Wish { boon: 5, weapon: 1 };
    let slots = Wish {
        boon: boon::SLOT,
        weapon: 0,
    };
    let full = |mut me: Me| {
        me.truth.boons = (0..7).fold(Boons::default(), |boons, _| boons.with(slots));
        Me::at(TOWN, me.truth)
    };
    let cases = [
        (elder(FIELD, 30, 2), POWER, reject::OUT_OF_RANGE),
        (elder(TOWN, 29, 2), nothing, reject::LEVEL_TOO_LOW),
        (elder(TOWN, 30, 2), nothing, reject::NOT_FOUND),
        (full(elder(TOWN, 30, 2)), slots, reject::MAX_BOON),
        (elder(TOWN, 30, 30), POWER, reject::INVENTORY_FULL),
    ];
    // 손에 들던 것이 가방으로 가고 하나를 꺼내 들어, 가방이 가득 차 있어도 30칸 그대로다.
    let (_, waits) = refused(&mut elder(TOWN, 30, 30), POWER, reject::CHAT_LIMIT);
    assert!(waits, "다른 것의 답이다");
    for (mut me, wish, code) in cases {
        if code != reject::INVENTORY_FULL {
            assert_eq!(refused(&mut me, wish, code), (vec![], false), "{code}");
        }
        for wrong in [
            reject::LEVEL_TOO_LOW,
            reject::MAX_BOON,
            reject::INVENTORY_FULL,
        ] {
            if wrong != code || code == reject::INVENTORY_FULL {
                let found = refused(&mut me, wish, wrong);
                assert_eq!(found, (WRONG.to_vec(), false), "{code}이어야 할 {wrong}");
            }
        }
    }
}

#[test]
fn a_bag_that_would_overflow_must_stop_the_rebirth() {
    // 가방 30칸과, 1레벨이 못 드는 예비 무기 하나.
    let crowded = || {
        let mut me = elder(TOWN, 30, 30);
        me.truth.items.push(stack(40, HEAVY_GLAIVE, slot::SPARE));
        Me::at(TOWN, me.truth)
    };
    let mut me = crowded();
    pray(&mut me, POWER);
    let code = reject::INVENTORY_FULL;
    me.next(1, &[ServerMsg::Reject { code }]);
    assert_eq!((me.kinds(), me.own.is_waiting()), (vec![], false));

    let mut me = crowded();
    pray(&mut me, POWER);
    let mut msgs = told(&newborn(&me));
    if let ServerMsg::Focus { counts, .. } = &mut msgs[3] {
        *counts = vec![0; 9];
    }
    me.next(1, &msgs);
    assert!(me.kinds().contains(&WRONG[0]), "그래도 환생시킴");
}

#[test]
fn of_two_wishes_in_one_tick_only_the_first_comes_true() {
    let twice = |more: &[ServerMsg]| {
        let mut me = elder(TOWN, 30, 2);
        pray(&mut me, POWER);
        pray(&mut me, POWER);
        let truth = newborn(&me);
        let msgs = told(&truth);
        me.next(1, &[&msgs[..1], more, &msgs[1..]].concat());
        (me.kinds(), me.own.is_waiting())
    };
    let refused = |code| ServerMsg::Reject { code };
    let low = refused(reject::LEVEL_TOO_LOW);
    assert_eq!(twice(std::slice::from_ref(&low)), (vec![], false));
    assert_eq!(twice(&[]), (vec![], true), "둘째의 답이 아직이다");
    let again = ServerMsg::Reborn {
        id: ME,
        rebirths: 2,
        step_ms: 300,
    };
    assert!(twice(&[again]).0.contains(&WRONG[0]));
    let (kinds, _) = twice(&[refused(reject::MAX_BOON)]);
    assert_eq!(kinds, WRONG, "이제는 1레벨이라 레벨이 까닭이다");
}

#[test]
fn nobody_is_reborn_or_given_boons_unasked() {
    let mut me = elder(TOWN, 30, 2);
    let truth = newborn(&me);
    me.next(1, &told(&truth));
    assert!(me.kinds().contains(&WRONG[0]));

    let mut me = elder(TOWN, 30, 2);
    pray(&mut me, POWER);
    let boons = me.truth.boons.with(POWER);
    me.next(1, &[boons.msg()]);
    assert!(me.kinds().contains(&Violation::BadBoons), "환생 없이");

    // 접속할 때도 끝을 넘은 은혜는 없다.
    let greeted = |boon, times| {
        let wish = Wish { boon, weapon: 0 };
        let mut truth = Truth::new(1);
        truth.boons = (0..times).fold(truth.boons, |boons, _| boons.with(wish));
        Me::at(TOWN, truth).kinds()
    };
    assert_eq!(
        (greeted(boon::SLOT, 7), greeted(boon::SPEED, 2)),
        (vec![], vec![])
    );
    let wrong = [Violation::BadBoons];
    assert_eq!(greeted(boon::SLOT, 8), wrong);
    assert_eq!(greeted(boon::SPEED, 3), wrong);
}

#[tokio::test(start_paused = true)]
async fn a_wish_without_an_answer_is_given_up() {
    let mut me = elder(TOWN, 30, 2);
    pray(&mut me, POWER);
    assert_eq!(me.own.give_up_waiting(Instant::now()), None);
    tokio::time::advance(std::time::Duration::from_secs(1)).await;
    assert!(me.own.give_up_waiting(Instant::now()).is_some());
    assert!(!me.own.is_waiting());
}
