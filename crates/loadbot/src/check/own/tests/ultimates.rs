//! 내가 쓴 필살기와, 은혜로 달라진 내 스킬.

use std::ops::Range;

use protocol::boon;

use super::*;
use crate::rules::Wish;

/// 천지개벽: 화면 전체에 공격력의 8배, 체력이 10%로.
const HEAVEN: u8 = 73;
/// 독의 비: 10초 동안 1초마다 공격력의 2배.
const DOWNPOUR: u8 = 80;
const ORB: u8 = 43;
/// 1레벨에 언월도로 전념 여섯이면 14 × 8 × 1.9 = 212이고, 몬스터의 방어력은 2다.
const BLOW: u16 = 210;

/// `weapon`의 전념이 `focus`이고 몬스터 옆에 선 1레벨.
fn master(weapon: u8, focus: u8, truth: Truth) -> Me {
    let mut me = Me::at(FIELD, truth);
    me.next(1, &[monster_at(FOE, (91, 128), 100)]);
    let mut counts = [0; 9];
    counts[usize::from(weapon) - 1] = focus;
    me.own
        .focus
        .start((&counts, 0), 1, 1, &RULES, &mut Findings::default());
    assert_eq!(me.kinds(), []);
    me
}

fn price(amount: u16, hp_pct: u8) -> ServerMsg {
    hit(ME, ME, amount, OVER_TIME, hp_pct)
}

fn strike(amount: u16) -> ServerMsg {
    hit(ME, FOE, amount, SKILL, 0)
}

/// 체력 `hp`에서 천지개벽을 써 `left`가 남았다.
fn cast(focus: u8, hp: u16, hits: &[ServerMsg], left: u16) -> Vec<Violation> {
    let mut truth = Truth::new(1);
    truth.hp = hp;
    let mut me = master(1, focus, truth);
    // 저절로 회복하지 않게 방금 싸운 것으로 한다.
    me.own.hurt = Some(me.tick);
    me.then(1, &[&accepted(HEAVEN)[..], hits].concat(), |t| {
        (t.hp, t.mp) = (left, t.mp - 30);
    });
    me.kinds()
}

#[test]
fn heaven_leaves_exactly_a_tenth_of_my_health() {
    // 최대 체력 61의 10%는 6이고 9%로 보인다.
    assert_eq!(cast(6, 61, &[price(55, 9), strike(BLOW)], 6), []);
    let unexplained = [Violation::UnexplainedVitals];
    assert_eq!(cast(6, 61, &[price(54, 9), strike(BLOW)], 7), unexplained);
    assert_eq!(cast(6, 61, &[price(55, 9), strike(BLOW)], 7), unexplained);
    assert_eq!(cast(6, 61, &[strike(BLOW)], 61), unexplained, "그대로다");
    assert_eq!(cast(6, 61, &[strike(BLOW)], 6), unexplained, "알리지 않음");
    let bad = [Violation::BadHit];
    assert_eq!(cast(6, 61, &[price(55, 10), strike(BLOW)], 6), bad);

    // 이미 그보다 적으면 그대로 두고 알리지 않는다.
    assert_eq!(cast(6, 6, &[strike(BLOW)], 6), []);
    assert_eq!(cast(6, 4, &[strike(BLOW)], 4), []);
    assert_eq!(cast(6, 4, &[strike(BLOW)], 6), unexplained);
}

#[test]
fn a_level_gained_by_heaven_does_not_hide_its_price() {
    let leveled = |hp, price: &[ServerMsg]| {
        let mut truth = Truth::new(1);
        (truth.hp, truth.exp) = (hp, 10);
        let mut me = master(1, 6, truth);
        let up = ServerMsg::LevelUp { id: ME, level: 2 };
        let won = [strike(BLOW), death(FOE), reward(11, 3), up];
        me.then(1, &[&accepted(HEAVEN)[..], price, &won].concat(), |t| {
            (*t, t.exp, t.gold) = (Truth::new(2), 1, 3);
        });
        me.kinds()
    };
    assert_eq!(leveled(61, &[price(55, 9)]), []);
    assert_eq!(leveled(61, &[]), [Violation::UnexplainedVitals]);
    assert_eq!(leveled(4, &[]), [], "깎일 것이 없었다");
}

#[test]
fn an_ultimate_strikes_as_hard_as_six_focuses_make_it() {
    let struck = |amount| cast(6, 61, &[price(55, 9), strike(amount)], 6);
    let wrong = [Violation::WrongDamage];
    assert_eq!((struck(BLOW), struck(BLOW - 1)), (vec![], wrong.to_vec()));
    assert_eq!(struck(BLOW + 1), wrong);
    // 다섯이면 아직 잠겨 있고 1.75배라 196이다.
    let locked = cast(5, 61, &[price(55, 9), strike(194)], 6);
    assert_eq!(locked, [Violation::WrongSkill]);
    let twice = cast(6, 61, &[price(55, 9), strike(BLOW), strike(BLOW)], 6);
    assert_eq!(twice, [Violation::BadHit], "두 번 맞음");
}

#[test]
fn skills_strike_only_what_they_reach() {
    let sweep = |at: Pos, amount| {
        let mut me = Me::fighting();
        me.next(1, &[monster_at(77, at, 100)]);
        let hits = [FOE, 77].map(|id| hit(ME, id, amount, SKILL, 70));
        me.then(1, &[&accepted(1)[..], &hits].concat(), |t| t.mp = 29);
        me.kinds()
    };
    // 휩쓸기는 앞쪽 두 칸에 공격력의 1.2배.
    let power = (14.0 * RULES.skill(1).unwrap().power) as u16 - 2;
    assert_eq!(sweep((92, 130), power), []);
    assert_eq!(sweep((92, 130), power + 1), [Violation::WrongDamage; 2]);
    assert_eq!(sweep((88, 128), power), [Violation::BadHit], "등 뒤");
    assert_eq!(sweep((93, 128), power), [Violation::BadHit], "세 칸");

    let mut me = Me::fighting();
    let [cooldown, _] = accepted(1);
    let struck = hit(ME, FOE, power, SKILL, 70);
    me.then(1, &[cooldown, skill_fx(ME, 1), struck], |t| t.mp = 29);
    assert_eq!(me.kinds(), [Violation::BadHit], "먼 곳을 고름");
}

/// 오브를 든 1레벨이 독의 비를 내린 뒤 `falls`의 틱마다 `amount`를 깎는다.
fn pour(falls: Range<u32>, amount: u16) -> Me {
    let mut truth = Truth::new(1);
    truth.items[0].item = ORB;
    let ability = truth.ability();
    (truth.hp, truth.mp) = (ability.max_hp, ability.max_mp);
    let mut me = master(8, 6, truth);
    let rain = put(ME, ME, status::RAIN, 0, 10_000);
    let start = [
        &accepted(DOWNPOUR)[..],
        &[hit(ME, FOE, amount, SKILL, 90), rain],
    ]
    .concat();
    me.then(1, &start, |t| t.mp -= 30);
    me.own.fought = Some(me.tick + 1000);
    for _ in falls {
        me.next(10, &[hit(ME, FOE, amount, SKILL, 90)]);
    }
    me
}

/// 1레벨이 나무 오브로 내리는 비의 한 번.
fn drop() -> u16 {
    let mut truth = Truth::new(1);
    truth.items[0].item = ORB;
    (f64::from(truth.ability().atk) * 2.0 * 1.9) as u16 - 2
}

#[test]
fn my_rain_falls_ten_times_with_the_strength_it_began_with() {
    assert_eq!(pour(0..9, drop()).kinds(), []);
    assert_eq!(pour(0..10, drop()).kinds(), [Violation::BadHit], "열한 번");
    assert_eq!(pour(0..1, drop() + 1).kinds(), [Violation::WrongDamage; 2]);
    let mut early = pour(0..2, drop());
    early.next(9, &[hit(ME, FOE, drop(), SKILL, 90)]);
    assert_eq!(early.kinds(), [Violation::BadHit], "0.9초");

    // 도중에 더 센 무기로 바꿔도 비의 힘은 그대로다.
    let later = |amount| {
        let mut me = pour(0..2, drop());
        me.own.stats.as_mut().unwrap().atk = 500;
        me.next(10, &[hit(ME, FOE, amount, SKILL, 90)]);
        me.kinds().contains(&Violation::WrongDamage)
    };
    assert!(!later(drop()) && later(1898));
}

#[test]
fn rain_stops_at_the_town() {
    let walk = |ticks, at: Pos| {
        let mut me = pour(0..2, drop());
        me.own.at = (103, 128);
        let (x, y) = at;
        me.next(
            1,
            &[ServerMsg::StepAck {
                seq: 1,
                x,
                y,
                ok: true,
            }],
        );
        me.next(ticks, &[]);
        me.kinds()
    };
    assert_eq!(walk(1, (103, 127)), []);
    assert_eq!(walk(1, (104, 128)), [Violation::BadStatus], "그치지 않음");
    let mut me = pour(0..2, drop());
    me.own.at = (103, 128);
    let step = ServerMsg::StepAck {
        seq: 1,
        x: 104,
        y: 128,
        ok: true,
    };
    me.next(1, &[step, put(ME, ME, status::RAIN, 0, 0)]);
    me.next(1, &[]);
    assert_eq!(me.kinds(), []);
    me.next(8, &[hit(ME, FOE, drop(), SKILL, 90)]);
    assert_eq!(me.kinds(), [Violation::BadHit], "그친 뒤");
}

#[test]
fn only_i_can_bring_rain_on_myself() {
    let mut me = Me::fighting();
    me.next(1, &[crate::check::testing::enter(5)]);
    let rain = put(5, ME, status::RAIN, 0, 10_000);
    me.next(1, &[skill_fx(5, DOWNPOUR), rain]);
    assert_eq!(me.kinds(), [Violation::BadStatus]);
}

#[test]
fn a_cooldown_boon_shortens_only_the_skills_of_its_weapon() {
    let waits = |weapon, ms| {
        let mut truth = Truth::new(1);
        let boon = boon::COOLDOWN;
        truth.boons = truth.boons.with(Wish { boon, weapon });
        let mut me = Me::at(FIELD, truth);
        let cooldown = ServerMsg::Cooldown { skill: 1, ms };
        me.then(1, &[cooldown, my_cast(1)], |t| t.mp -= 5);
        me.kinds()
    };
    // 휩쓸기는 4초에 한 번.
    assert_eq!((waits(1, 3000), waits(2, 4000)), (vec![], vec![]));
    let wrong = [Violation::BadCooldown];
    assert_eq!(waits(1, 4000), wrong);
    assert_eq!(waits(2, 3000), wrong);
}

#[test]
fn a_power_boon_makes_my_orb_support_more() {
    // 고양은 공격력을 20% 높이고, 공격력 4짜리 나무 오브는 그것을 4% 더 세게 한다.
    let uplift = |times, value| {
        let mut truth = Truth::new(1);
        truth.items[0].item = ORB;
        let wish = Wish {
            boon: boon::POWER,
            weapon: 8,
        };
        truth.boons = (0..times).fold(truth.boons, |boons, _| boons.with(wish));
        let ability = truth.ability();
        (truth.hp, truth.mp) = (ability.max_hp, ability.max_mp);
        let mut me = Me::at(FIELD, truth);
        me.truth.mp -= RULES.skill(57).unwrap().mp;
        let mut stats = me.truth.stats();
        if let ServerMsg::Stats { atk, .. } = &mut stats {
            *atk = (f64::from(*atk) * (1.0 + f64::from(value) / 100.0)) as u16;
        }
        let status = put(ME, ME, status::ATK_UP, value, 15_000);
        me.next(1, &[&accepted(57)[..], &[status, stats]].concat());
        me.kinds()
    };
    assert_eq!((uplift(0, 21), uplift(10, 22)), (vec![], vec![]));
    let wrong = [Violation::BadStatus];
    assert_eq!(uplift(10, 21), wrong);
    assert_eq!(uplift(0, 22), wrong);
}
