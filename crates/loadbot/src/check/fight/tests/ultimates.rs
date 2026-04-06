//! 남이 쓴 필살기와, 환생한 만큼 넓어지는 한계.

use protocol::status::RAIN;

use super::*;
use crate::map::Pos;

/// 언월도의 천지개벽과 오브의 독의 비.
const HEAVEN: u8 = 73;
const DOWNPOUR: u8 = 80;
const ORB: u8 = 43;

/// 한 번 환생한 `weapon`을 든 30레벨과, `foes`마다 하나씩 몬스터가 보인다.
fn facing(weapon: u8, foes: &[Pos]) -> Session {
    facing_from((1, 1), weapon, foes)
}

fn facing_from(at: Pos, weapon: u8, foes: &[Pos]) -> Session {
    let mut s = Session::new();
    let mut hero = with_past(2, 30, 1, STEP_MS);
    if let ServerMsg::EnterPlayer {
        x, y, weapon: hand, ..
    } = &mut hero
    {
        ((*x, *y), *hand) = (at, weapon);
    }
    let foes = foes
        .iter()
        .zip(9..)
        .map(|(&at, id)| monster_at(id, at, 100));
    s.stream(2, &[hero].into_iter().chain(foes).collect::<Vec<_>>());
    s
}

fn price(hp_pct: u8) -> ServerMsg {
    hit(2, 2, 200, OVER_TIME, hp_pct)
}

/// 몬스터를 한 번에 쓰러뜨린다.
fn slain(id: u16) -> [ServerMsg; 2] {
    [hit(2, id, 900, SKILL, 0), death(id)]
}

#[test]
fn a_whole_screen_falls_at_once_for_nine_tenths_of_a_life() {
    let cast = |foes: &[Pos], price: &[ServerMsg]| {
        let mut s = facing(GLAIVE, foes);
        let (hits, deaths): (Vec<_>, Vec<_>) = (9..)
            .zip(foes)
            .map(|(id, _)| slain(id))
            .map(|[hit, death]| (hit, death))
            .unzip();
        s.stream(
            3,
            &[&[skill_fx(2, HEAVEN)][..], price, &hits, &deaths].concat(),
        );
        s.kinds()
    };
    let edge = [(33, 17), (1, 1), (20, 10)];
    assert_eq!(cast(&edge, &[price(10)]), []);
    let bad_hit = [Violation::BadHit];
    assert_eq!(cast(&[(34, 1)], &[price(10)]), bad_hit);
    assert_eq!(cast(&[(1, 18)], &[price(10)]), bad_hit);
    assert_eq!(cast(&[], &[price(10)]), bad_hit, "아무도 맞지 않음");
    let bad_hp = [Violation::BadHp];
    assert_eq!(cast(&edge, &[]), bad_hp, "값을 치르지 않음");
    assert_eq!(cast(&edge, &[price(11)]), bad_hp, "덜 치름");
    assert_eq!(cast(&edge, &[price(0)]).first(), bad_hp.first());
}

#[test]
fn only_the_price_of_an_ultimate_hurts_oneself() {
    let mut s = facing(GLAIVE, &[(1, 1)]);
    s.stream(3, &[price(10)]);
    assert_eq!(s.kinds(), [Violation::BadHit]);
    let mut s = facing(GLAIVE, &[(1, 1)]);
    let sweep = [skill_fx(2, 1), price(10), hit(2, 9, 5, SKILL, 92)];
    s.stream(3, &sweep);
    assert_eq!(s.kinds(), [Violation::BadHit], "휩쓸기는 값이 없다");

    // 이미 10%보다 적으면 깎이지 않는다.
    let mut s = facing(GLAIVE, &[(1, 1)]);
    s.stream(3, &[hit(9, 2, 300, NORMAL, 8)]);
    let [blow, fall] = slain(9);
    s.stream(4, &[skill_fx(2, HEAVEN), blow, fall]);
    assert_eq!(s.kinds(), []);
}

#[test]
fn an_ultimate_needs_a_rebirth_and_strikes_each_foe_once() {
    let cast = |rebirths, times| {
        let mut s = Session::new();
        s.stream(2, &[with_past(2, 30, rebirths, STEP_MS), monster(9)]);
        let mut msgs = vec![skill_fx(2, HEAVEN), price(10)];
        msgs.extend((0..times).map(|_| hit(2, 9, 5, SKILL, 90)));
        s.stream(3, &msgs);
        s.kinds()
    };
    assert_eq!(cast(1, 1), []);
    assert_eq!(cast(0, 1), [Violation::WrongSkill], "한 삶에는 셋까지");
    assert!(cast(1, 2).contains(&Violation::BadHit));
}

#[test]
fn rain_falls_ten_times_a_second_apart_around_the_caster() {
    let rain = |ticks: &[u32]| {
        let mut s = facing(ORB, &[(30, 10)]);
        let start = [
            skill_fx(2, DOWNPOUR),
            hit(2, 9, 1, SKILL, 98),
            put(2, 2, RAIN, 0, 10_000),
        ];
        s.stream(10, &start);
        for (&tick, taken) in ticks.iter().zip(2_u16..) {
            let left = ((67 - taken) * 100 / 67) as u8;
            s.stream(tick, &[hit(2, 9, 1, SKILL, left)]);
        }
        s.kinds()
    };
    let all: Vec<u32> = (2..=10).map(|nth| nth * 10).collect();
    assert_eq!(rain(&all), []);
    let wrong = [Violation::BadHit];
    assert_eq!(rain(&[19]), wrong, "1초가 되기 전");
    let eleventh = [&all[..], &[110]].concat();
    assert_eq!(rain(&eleventh), wrong, "열한 번째");
    let status = |src, ms| {
        let mut s = facing(ORB, &[(1, 1)]);
        s.stream(3, &[enter(3)]);
        let strike = hit(2, 9, 1, SKILL, 98);
        s.stream(
            4,
            &[skill_fx(2, DOWNPOUR), strike, put(src, 2, RAIN, 0, ms)],
        );
        s.kinds()
    };
    assert_eq!(status(2, 10_000), []);
    assert_eq!(status(2, 9000), [Violation::BadStatus]);
    assert!(status(3, 10_000).contains(&Violation::BadStatus), "남의 비");

    // 내린 비는 쓴 사람을 따라다닌다.
    let mut s = facing(ORB, &[(33, 1)]);
    s.stream(
        3,
        &[
            skill_fx(2, DOWNPOUR),
            hit(2, 9, 1, SKILL, 98),
            put(2, 2, RAIN, 0, 10_000),
        ],
    );
    s.stream(4, &[move_to(2, 1, 2, 0)]);
    s.stream(9, &[teleport(2, (128, 1)), monster_at(10, (150, 1), 100)]);
    s.found = Findings::default();
    s.stream(13, &[hit(2, 10, 1, SKILL, 98)]);
    assert_eq!(s.kinds(), []);
    s.stream(23, &[9, 10].map(|id| hit(2, id, 1, SKILL, 97)));
    assert_eq!(s.kinds(), [Violation::BadHit], "이제는 멀다");
}

/// `at`에 선 2번이 9번부터의 몬스터를 모두 때리며 비를 부른다.
fn downpour((x, y): Pos, foes: u16) -> Vec<ServerMsg> {
    let mut msgs = vec![ServerMsg::SkillFx {
        src: 2,
        skill: DOWNPOUR,
        x,
        y,
    }];
    msgs.extend((9..9 + foes).map(|id| hit(2, id, 1, SKILL, 98)));
    msgs.push(put(2, 2, RAIN, 0, 10_000));
    msgs
}

#[test]
fn rain_falls_where_one_stood_before_a_dash() {
    // 바꿔 든 카타나의 그림자 걸음.
    const DASH: u8 = 11;
    let (from, near, far) = ((60, 60), (64, 60), (28, 60));
    let mut s = facing_from(from, ORB, &[near, far]);
    s.stream(10, &downpour(from, 2));
    s.stream(
        12,
        &[ServerMsg::Weapon {
            id: 2,
            item: 7,
            plus: 0,
        }],
    );
    // 비가 먼저 때리고 뛰어들지만 `Teleport`가 `Hit`보다 앞에 온다.
    let dash = ServerMsg::SkillFx {
        src: 2,
        skill: DASH,
        x: near.0,
        y: near.1,
    };
    let rain = [9, 10].map(|id| hit(2, id, 1, SKILL, 97));
    let blow = hit(2, 9, 1, SKILL, 95);
    let leap = teleport(2, (63, 60));
    s.stream(20, &[&[dash, leap], &rain[..], &[blow]].concat());
    assert_eq!(s.kinds(), []);
    s.stream(30, &[9, 10].map(|id| hit(2, id, 1, SKILL, 94)));
    assert_eq!(s.kinds(), [Violation::BadHit], "이제는 멀다");
}

#[test]
fn rain_may_fall_ahead_of_someone_whose_steps_were_lost() {
    let rained = |lossy: bool| {
        let (from, far) = ((60, 60), (105, 60));
        let mut s = facing_from(from, ORB, &[from]);
        s.view.lossy = lossy;
        s.stream(10, &downpour(from, 1));
        s.stream(15, &[monster_at(10, far, 100)]);
        // 여덟 칸을 걷는 동안 이동이 하나도 오지 않았다.
        s.stream(20, &[hit(2, 9, 1, SKILL, 97)]);
        s.stream(30, &[hit(2, 9, 1, SKILL, 95)]);
        s.stream(40, &[hit(2, 9, 1, SKILL, 94), hit(2, 10, 1, SKILL, 98)]);
        s.kinds()
    };
    assert_eq!(rained(true), []);
    assert_eq!(rained(false), [Violation::BadHit]);
}

#[test]
fn others_may_only_be_as_quick_with_skills_as_their_rebirths() {
    // 휩쓸기의 재사용은 4초이고 한 번에 1초씩 준다. 0초가 되어도 스킬 뒤 0.7초는 쉰다.
    let again = |rebirths, ticks: u32| {
        let mut s = Session::new();
        s.stream(2, &[with_past(2, 1, rebirths, STEP_MS), monster(9)]);
        let sweep = |hp_pct| [skill_fx(2, 1), hit(2, 9, 5, SKILL, hp_pct)];
        s.stream(3, &sweep(92));
        s.stream(3 + ticks, &sweep(85));
        s.kinds()
    };
    assert_eq!(again(0, 40), []);
    let wrong = [Violation::TooSoon];
    assert_eq!(again(0, 39), wrong);
    assert_eq!((again(1, 30), again(1, 29)), (vec![], wrong.to_vec()));
    assert_eq!((again(3, 10), again(3, 9)), (vec![], wrong.to_vec()));
    assert_eq!((again(50, 7), again(50, 6)), (vec![], wrong.to_vec()));
}
