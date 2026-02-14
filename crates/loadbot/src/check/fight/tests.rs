use protocol::boss_state;
use protocol::hit_kind::*;
use protocol::status::{BURN, FREEZE, HASTE, STUN};

use super::*;
use crate::check::testing::*;
use crate::rules::tests::RULES;

/// 나무 지팡이를 든 30레벨인 사람. 스킬 41은 화염구(화상), 44는 얼리기, 46부터는 전념 스킬.
fn mage(id: u16) -> ServerMsg {
    with_weapon(id, 31)
}

fn with_weapon(id: u16, item: u8) -> ServerMsg {
    let mut msg = at_level(id, 30);
    if let ServerMsg::EnterPlayer { weapon, .. } = &mut msg {
        *weapon = item;
    }
    msg
}

fn freeze(id: u16) -> ServerMsg {
    put(2, id, FREEZE, 0, 2000)
}

#[test]
fn a_fight_seen_from_start_to_end_has_no_findings() {
    let mut s = Session::new();
    s.stream(2, &[enter(2), monster(9), monster(10)]);
    s.stream(3, &[hit(ME, 9, 10, NORMAL, 85)]);
    s.stream(
        4,
        &[
            skill_fx(2, 1),
            hit(9, 2, 10, NORMAL, 86),
            hit(2, 9, 20, SKILL, 55),
        ],
    );
    // 돌아가면서 체력을 채운다.
    s.stream(5, &[hit(9, 9, 30, HEAL, 100)]);
    // 보이지 않는 사람이 범위 안의 둘을 때리고 하나를 죽인다.
    s.stream(
        6,
        &[
            skill_fx(77, 41),
            hit(77, 9, 70, SKILL, 0),
            hit(77, 10, 17, SKILL, 74),
            put(77, 10, BURN, 20, 3000),
            death(9),
            ServerMsg::LevelUp { id: 2, level: 2 },
        ],
    );
    // 불은 1초마다 타고 끝나는 틱에 마지막으로 탄다.
    s.stream(16, &[hit(77, 10, 3, OVER_TIME, 70)]);
    s.stream(36, &[hit(77, 10, 3, OVER_TIME, 65)]);
    // 보이지 않는 대상을 보이는 사람이 때린다. 다시 나온 몬스터는 새 번호다.
    s.stream(37, &[hit(2, 78, 5, NORMAL, 0), monster(11)]);
    assert_eq!(s.kinds(), []);
    s.stream(46, &[hit(77, 10, 3, OVER_TIME, 61)]);
    assert_eq!(s.kinds(), [Violation::BadStatus], "꺼진 불");
}

#[test]
fn combat_messages_come_in_a_fixed_order() {
    let mut s = Session::new();
    s.stream(2, &[enter(2), monster(9)]);
    s.stream(3, &[hit(2, 9, 5, NORMAL, 92), skill_fx(2, 1)]);
    let up = ServerMsg::LevelUp { id: 2, level: 2 };
    s.stream(14, &[up, hit(2, 9, 5, NORMAL, 85)]);
    let list = ServerMsg::Inventory { items: Vec::new() };
    s.stream(15, &[list.clone(), list]);
    assert_eq!(s.kinds(), [Violation::CombatOrder; 3]);
}

#[test]
fn what_an_arrival_already_carries_comes_right_after_it() {
    let mut s = Session::new();
    // 남은 시간이라 스킬의 시간보다 짧다.
    s.stream(2, &[monster(9), put(77, 9, STUN, 0, 300), monster(10)]);
    assert_eq!(s.kinds(), []);
    s.stream(4, &[put(77, 10, STUN, 0, 300)]);
    s.stream(5, &[put(2, 10, STUN, 0, 1500)]);
    assert_eq!(s.kinds(), [Violation::BadStatus]);
}

#[test]
fn combat_far_away_is_not_told() {
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(3, &[skill_fx(77, 1)]);
    s.stream(4, &[hit(77, 78, 5, NORMAL, 50)]);
    s.stream(5, &[put(2, 78, STUN, 0, 1000)]);
    s.stream(6, &[ServerMsg::LevelUp { id: 77, level: 2 }]);
    s.stream(7, &[ServerMsg::Weapon { id: 77, item: 1 }]);
    assert_eq!(s.kinds(), [Violation::UnseenCombat; 5]);
}

#[test]
fn others_use_the_skills_of_the_weapon_in_their_hand() {
    let cast = |who: ServerMsg, skill| {
        let mut s = Session::new();
        s.stream(2, &[who]);
        s.stream(3, &[skill_fx(2, skill)]);
        s.kinds()
    };
    assert_eq!(cast(mage(2), 44), []);
    assert_eq!(cast(mage(2), 46), [], "남의 전념은 모른다");
    assert_eq!(cast(mage(2), 1), [Violation::WrongSkill]);
    assert_eq!(
        cast(at_level(2, 9), 3),
        [Violation::WrongSkill],
        "10레벨부터"
    );
    assert_eq!(cast(monster(2), 1), [Violation::WrongSkill]);
    assert_eq!(cast(mage(2), 73), [Violation::UnknownKind]);
}

#[test]
fn others_keep_their_pace() {
    let mut s = Session::new();
    // 나무 쌍칼은 6틱에 한 번이고, 스킬 22를 쓰면 30% 빨라진다.
    s.stream(2, &[with_weapon(2, 13), monster(9)]);
    s.stream(3, &[hit(2, 9, 1, NORMAL, 98)]);
    s.stream(9, &[hit(2, 9, 1, NORMAL, 97)]);
    s.stream(10, &[skill_fx(2, 22), put(2, 2, HASTE, 30, 8000)]);
    s.stream(17, &[hit(2, 9, 1, NORMAL, 95)]);
    s.stream(22, &[hit(2, 9, 1, NORMAL, 94)]);
    assert_eq!(s.kinds(), []);
    s.stream(25, &[hit(2, 9, 1, NORMAL, 92)]);
    s.stream(26, &[skill_fx(2, 22)]);
    s.stream(30, &[skill_fx(2, 17)]);
    assert_eq!(s.kinds(), [Violation::TooSoon; 3]);
}

#[test]
fn monsters_wait_between_attacks_and_never_attack_while_held() {
    let mut s = Session::new();
    s.stream(2, &[mage(2), monster(9)]);
    s.stream(10, &[hit(9, 2, 5, NORMAL, 90)]);
    s.stream(30, &[hit(9, 2, 5, NORMAL, 80)]);
    assert_eq!(s.kinds(), []);
    s.stream(49, &[hit(9, 2, 5, NORMAL, 70)]);
    assert_eq!(s.kinds(), [Violation::TooSoon]);
    s.stream(68, &[skill_fx(2, 44), hit(2, 9, 5, SKILL, 92), freeze(9)]);
    s.stream(70, &[hit(9, 2, 5, NORMAL, 60)]);
    assert_eq!(s.kinds()[1..], [Violation::HeldAttack]);
}

#[test]
fn deaths_match_the_hit_that_caused_them() {
    let mut s = Session::new();
    s.stream(2, &[enter(2), monster(9), monster(10)]);
    s.stream(3, &[death(9)]);
    s.stream(4, &[hit(ME, 10, 70, NORMAL, 0)]);
    assert_eq!(s.kinds(), [Violation::DeathMismatch; 2]);

    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(3, &[hit(9, 2, 90, NORMAL, 0), death(2)]);
    s.stream(4, &[death(77)]);
    s.stream(5, &[death(2)]);
    assert_eq!(s.kinds(), [Violation::UnknownDeath; 2]);
}

#[test]
fn frozen_monsters_do_not_walk() {
    let mut s = Session::new();
    s.stream(2, &[mage(2), monster(9)]);
    let cast = |hp_pct| [skill_fx(2, 44), hit(2, 9, 5, SKILL, hp_pct), freeze(9)];
    s.stream(10, &cast(92));
    s.stream(11, &[move_to(9, 1, 1, 0)]);
    s.stream(30, &[move_to(9, 2, 1, 3)]);
    assert_eq!(s.kinds(), []);
    s.stream(130, &cast(85));
    s.stream(149, &[move_to(9, 3, 1, 3)]);
    assert_eq!(s.kinds(), [Violation::HeldMove]);
}

#[test]
fn hits_and_health_must_make_sense() {
    let one = |msg: ServerMsg| {
        let mut s = Session::new();
        s.stream(2, &[enter(2), monster(9)]);
        s.stream(3, &[msg]);
        s.kinds()
    };
    assert_eq!(one(hit(ME, 9, 0, NORMAL, 100)), [Violation::BadHit]);
    assert_eq!(one(hit(ME, 9, 5, 5, 92)), [Violation::BadHit]);
    assert_eq!(one(hit(2, ME, 5, NORMAL, 91)), [Violation::BadHit]);
    assert_eq!(one(hit(2, 9, 5, SKILL, 92)), [Violation::BadHit]);
    assert_eq!(one(hit(2, 9, 5, BLOCKED, 92)), [Violation::BadHit]);
    assert_eq!(one(hit(9, 2, 5, NORMAL, 101)), [Violation::BadHp]);
    assert_eq!(one(hit(ME, 9, 5, NORMAL, 50)), [Violation::BadHp]);

    // 다친 채로 나타나 남은 체력을 모르더라도 맞고 오를 수는 없다.
    let mut s = Session::new();
    let hurt = |id, hp_pct| monster_at(id, (1, 1), hp_pct);
    s.stream(2, &[hurt(9, 40)]);
    s.stream(3, &[hit(ME, 9, 5, NORMAL, 31)]);
    assert_eq!(s.kinds(), []);
    s.stream(4, &[hit(ME, 9, 5, NORMAL, 60)]);
    s.stream(5, &[hurt(10, 0)]);
    assert_eq!(s.kinds(), [Violation::BadHp; 2]);

    // 죽은 몬스터는 때리지 못한다.
    let mut s = Session::new();
    s.stream(2, &[enter(2), monster(9)]);
    s.stream(3, &[hit(ME, 9, 70, NORMAL, 0), death(9)]);
    s.stream(4, &[hit(9, 2, 9, NORMAL, 80)]);
    assert_eq!(s.kinds(), [Violation::BadHit]);
}

#[test]
fn levels_of_others_only_go_up() {
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(3, &[ServerMsg::LevelUp { id: 2, level: 3 }]);
    assert_eq!(s.kinds(), []);
    s.stream(4, &[ServerMsg::LevelUp { id: 2, level: 3 }]);
    assert_eq!(s.kinds(), [Violation::LostProgress]);
}

#[test]
fn the_boss_seen_is_the_boss_announced() {
    let (x, y) = RULES.boss.altar();
    let state = |x, hp| ServerMsg::Boss {
        state: boss_state::ALIVE,
        next_in: 0,
        id: 9,
        x,
        y,
        hp,
        max_hp: 14_140,
    };
    let enter = ServerMsg::EnterMonster {
        id: 9,
        kind: RULES.boss.kind.id,
        x,
        y,
        dir: 0,
        hp_pct: 50,
    };
    let one = |msg| {
        let mut s = Session::new();
        s.stream(2, std::slice::from_ref(&enter));
        s.stream(3, &[msg]);
        s.kinds()
    };
    let wrong = [Violation::BadBoss];
    assert_eq!(one(state(x, 7_100)), []);
    assert_eq!(one(state(x + 2, 7_100)), wrong, "다른 자리");
    assert_eq!(one(state(x, 9_000)), wrong, "다른 체력");
    assert_eq!(one(state(x, 0)), wrong, "죽은 보스");
    let slam = |radius, ms| ServerMsg::Slam { x, y, radius, ms };
    assert_eq!(one(slam(3, 1500)), []);
    assert_eq!(one(slam(4, 1500)), wrong);
    assert_eq!(one(slam(3, 500)), wrong);
}
