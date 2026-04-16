use protocol::hit_kind::{HEAL, NORMAL};
use protocol::{ItemStack, slot};

use super::*;
use crate::check::testing::*;
use crate::map::Pos;
use crate::rules::tests::RULES;

const PLAZA: Pos = (128, 128);
/// 21레벨부터 드는 언월도.
const HEAVY: u8 = 5;

/// 마을에 선 30레벨인 사람. 두 번 환생했고 한 칸에 200ms가 걸린다.
fn elder(id: u16, item: u8, hp: u8) -> ServerMsg {
    let mut msg = with_past(id, 30, 2, 200);
    if let ServerMsg::EnterPlayer {
        x,
        y,
        weapon,
        hp_pct,
        ..
    } = &mut msg
    {
        ((*x, *y), *weapon, *hp_pct) = (PLAZA, item, hp);
    }
    msg
}

fn reborn(id: u16, rebirths: u16, step_ms: u16) -> ServerMsg {
    ServerMsg::Reborn {
        id,
        rebirths,
        step_ms,
    }
}

fn held(item: u8, plus: u16) -> ServerMsg {
    ServerMsg::Weapon { id: 2, item, plus }
}

fn looks(id: u16, look: u32) -> ServerMsg {
    ServerMsg::Look { id, look }
}

fn after(who: ServerMsg, msgs: &[ServerMsg]) -> Vec<Violation> {
    let mut s = Session::new();
    s.stream(2, &[who]);
    s.stream(3, msgs);
    s.kinds()
}

#[test]
fn others_are_reborn_once_from_level_30_and_quicken_by_one_step_at_most() {
    let good = |step_ms| after(elder(2, GLAIVE, 100), &[reborn(2, 3, step_ms)]);
    assert_eq!(good(200), []);
    assert_eq!(good(150), []);
    let wrong = [Violation::BadRebirth];
    assert_eq!(good(300), wrong, "느려짐");
    assert_eq!(good(250), wrong, "없는 빠르기");
    let elder = || elder(2, GLAIVE, 100);
    assert_eq!(after(elder(), &[reborn(2, 4, 200)]), wrong);
    assert_eq!(after(elder(), &[reborn(2, 2, 200)]), wrong);
    let twice = [reborn(2, 3, 200), reborn(2, 4, 200)];
    assert_eq!(after(elder(), &twice), wrong, "한 틱에 두 번");
    let quick = after(with_past(2, 30, 0, 300), &[reborn(2, 1, 150)]);
    let both = [wrong[0], wrong[0]];
    assert_eq!(quick, both, "한 번에 두 단계, 게다가 사냥터에 그대로 남음");

    // 30레벨이 아니거나, 사냥터에서 환생했는데 그 자리에 남았거나, 몬스터이거나 보이지 않는다.
    let mut young = elder();
    if let ServerMsg::EnterPlayer { level, .. } = &mut young {
        *level = 29;
    }
    assert_eq!(after(young, &[reborn(2, 3, 200)]), wrong);
    assert_eq!(after(with_past(2, 30, 2, 200), &[reborn(2, 3, 200)]), wrong);
    assert_eq!(after(monster(2), &[reborn(2, 1, 300)]), wrong);
    let unseen = after(elder(), &[reborn(3, 1, 300)]);
    assert_eq!(unseen, [Violation::UnseenCombat]);
}

#[test]
fn the_reborn_are_back_in_the_first_town() {
    let mut there = elder(2, GLAIVE, 100);
    if let ServerMsg::EnterPlayer { x, y, .. } = &mut there {
        (*x, *y) = (336, 119);
    }
    let reborn = reborn(2, 3, 200);
    let from_east = |msgs: &[ServerMsg]| after(there.clone(), msgs);
    assert_eq!(from_east(&[reborn.clone(), teleport(2, PLAZA)]), []);
    let wrong = [Violation::BadRebirth];
    assert_eq!(from_east(std::slice::from_ref(&reborn)), wrong, "그 자리에");
    assert_eq!(from_east(&[reborn.clone(), teleport(2, (-80, 119))]), wrong);
    // 사냥터에서 환생한 사람도 처음 마을로 옮겨진다.
    let field = with_past(2, 30, 2, 200);
    assert_eq!(after(field, &[reborn, teleport(2, PLAZA)]), []);
}

#[test]
fn the_reborn_start_over_at_level_one() {
    let mut s = Session::new();
    s.stream(2, &[elder(2, GLAIVE, 100)]);
    let up = |level| ServerMsg::LevelUp { id: 2, level };
    s.stream(3, &[reborn(2, 3, 200)]);
    s.stream(9, &[up(2)]);
    assert_eq!(s.kinds(), []);
    s.stream(10, &[reborn(2, 4, 200)]);
    assert_eq!(s.kinds(), [Violation::BadRebirth], "2레벨");
}

#[test]
fn the_reborn_hold_whatever_they_held_and_are_healed() {
    let to = |item| held(item, 0);
    let armed = |msgs: &[ServerMsg]| after(elder(2, HEAVY, 100), msgs);
    // 21레벨부터 드는 것을 든 채 1레벨이 되고, 무엇으로 바꿔 들어도 된다.
    assert_eq!(armed(&[reborn(2, 3, 200)]), []);
    assert_eq!(armed(&[reborn(2, 3, 200), to(GLAIVE)]), []);
    assert_eq!(armed(&[reborn(2, 3, 200), to(3)]), [], "11레벨 무기");
    // 환생한 적이 없는 사람은 레벨에 맞는 것만 든다.
    let first = |item| after(with_past(2, 5, 0, 300), &[to(item)]);
    assert_eq!(first(GLAIVE), []);
    assert_eq!(first(3), [Violation::UnknownKind], "11레벨 무기");
    let most = RULES.shop.enhance.max;
    let honed = |plus| after(elder(2, HEAVY, 100), &[held(HEAVY, plus)]);
    assert_eq!(honed(most), []);
    assert_eq!(
        honed(most + 1),
        [Violation::UnknownKind],
        "끝보다 높은 강화"
    );

    let healed = [reborn(2, 3, 200), hit(2, 2, 90, HEAL, 100)];
    let hurt = || elder(2, GLAIVE, 50);
    assert_eq!(after(hurt(), &healed), []);
    assert_eq!(after(hurt(), &healed[..1]), [Violation::BadRebirth]);
}

#[test]
fn a_rebirth_is_told_before_anything_else_in_its_tick() {
    let told = |msgs: &[ServerMsg]| {
        let mut s = Session::new();
        s.stream(2, &[elder(2, HEAVY, 100), monster(9)]);
        s.stream(3, msgs);
        s.kinds()
    };
    let (reborn, hand) = (reborn(2, 3, 200), held(1, 0));
    let blow = hit(ME, 9, 5, NORMAL, 92);
    assert_eq!(told(&[reborn.clone(), hand.clone(), blow.clone()]), []);
    let order = [Violation::CombatOrder];
    assert_eq!(told(&[hand.clone(), reborn.clone()]), order);
    assert_eq!(told(&[blow, reborn, hand]).first(), order.first());

    // 은혜는 전념과 함께 장비 뒤, 내 값의 앞에 온다.
    let boons = crate::rules::Boons::default().msg();
    let focus = ServerMsg::Focus {
        counts: vec![0; 9],
        band: 0,
    };
    let list = ServerMsg::Inventory {
        items: vec![ItemStack {
            uid: 1,
            item: 1,
            plus: 0,
            slot: slot::MAIN,
        }],
    };
    assert_eq!(told(&[list.clone(), focus, boons.clone()]), []);
    assert_eq!(told(&[boons, list]), order);
}

#[test]
fn nobody_arrives_quicker_than_their_rebirths_allow() {
    let arrive = |rebirths, step_ms| {
        let mut s = Session::new();
        s.stream(2, &[with_past(2, 1, rebirths, step_ms)]);
        s.kinds()
    };
    assert_eq!(arrive(1, 200), []);
    assert_eq!(arrive(9, 150), []);
    let wrong = [Violation::BadBoons];
    assert_eq!(arrive(0, 200), wrong);
    assert_eq!(arrive(1, 150), wrong);
    assert_eq!(arrive(9, 250), wrong);
}

#[test]
fn a_new_look_is_one_that_can_be_picked_and_is_told_only_when_it_changes() {
    let elf = 0b001;
    assert_eq!(after(enter(2), &[looks(2, elf), looks(2, 0)]), []);
    let wrong = [Violation::BadLook];
    assert_eq!(after(enter(2), &[looks(2, 0)]), wrong, "그대로다");
    assert_eq!(after(enter(2), &[looks(2, elf), looks(2, elf)]), wrong);
    assert_eq!(after(enter(2), &[looks(2, 0b011)]), wrong, "없는 인종");
    assert_eq!(after(enter(2), &[looks(2, 1 << 31)]), wrong);
    assert_eq!(after(monster(2), &[looks(2, elf)]), wrong);
    let unseen = [Violation::UnseenCombat];
    assert_eq!(after(enter(2), &[looks(3, elf)]), unseen);
    assert_eq!(after(enter(2), &[looks(ME, elf)]), [], "내 것은 따로 본다");
    // 같은 틱에는 때리는 것보다 먼저 온다.
    let blow = hit(2, 9, 5, NORMAL, 93);
    let out_of_order = |msgs: &[ServerMsg]| {
        let mut s = Session::new();
        s.stream(2, &[enter(2), monster(9)]);
        s.stream(3, msgs);
        s.kinds().contains(&Violation::CombatOrder)
    };
    assert!(out_of_order(&[blow.clone(), looks(2, elf)]));
    assert!(!out_of_order(&[looks(2, elf), blow]));
}

#[test]
fn worn_armor_and_accessory_fit_their_slots_and_are_told_only_when_they_change() {
    let wears = |armor, accessory| ServerMsg::Gear {
        id: 2,
        armor,
        accessory,
    };
    // 55는 무명옷, 61은 도토리 목걸이, 57은 11레벨부터 입는 갑옷.
    assert_eq!(after(enter(2), &[wears(55, 0), wears(55, 61)]), []);
    assert_eq!(after(enter(2), &[wears(55, 61), wears(0, 0)]), []);
    let wrong = [Violation::WrongDress];
    assert_eq!(after(enter(2), &[wears(0, 0)]), wrong, "그대로다");
    assert_eq!(after(enter(2), &[wears(55, 0), wears(55, 0)]), wrong);
    assert_eq!(after(enter(2), &[wears(61, 0)]), wrong, "갑옷 칸에 목걸이");
    assert_eq!(after(enter(2), &[wears(0, 55)]), wrong);
    assert_eq!(
        after(enter(2), &[wears(GLAIVE, 0)]),
        wrong,
        "갑옷 칸에 무기"
    );
    assert_eq!(after(enter(2), &[wears(255, 0)]), wrong, "없는 장비");
    assert_eq!(after(enter(2), &[wears(57, 0)]), wrong, "1레벨이 못 입는다");
    assert_eq!(after(at_level(2, 11), &[wears(57, 0)]), []);
    assert_eq!(after(with_past(2, 1, 1, 300), &[wears(57, 0)]), []);
    assert_eq!(after(monster(2), &[wears(55, 0)]), wrong);
    assert_eq!(after(enter(2), &[wears_by(3)]), [Violation::UnseenCombat]);
    assert_eq!(after(enter(2), &[wears_by(ME)]), [], "내 것은 따로 본다");

    // 들어올 때 입고 있던 것도 같은 규칙이다.
    let entered = |armor: u8, accessory: u8| {
        let mut who = enter(2);
        if let ServerMsg::EnterPlayer {
            armor: a,
            accessory: c,
            ..
        } = &mut who
        {
            (*a, *c) = (armor, accessory);
        }
        after(who, &[])
    };
    assert_eq!(entered(55, 61), []);
    assert_eq!(entered(61, 55), wrong);
    assert_eq!(entered(57, 0), wrong);
}

fn wears_by(id: u16) -> ServerMsg {
    ServerMsg::Gear {
        id,
        armor: 55,
        accessory: 0,
    }
}
