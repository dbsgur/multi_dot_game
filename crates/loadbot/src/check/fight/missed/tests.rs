use protocol::hit_kind::*;
use protocol::status::RAIN;

use super::*;
use crate::check::testing::*;

/// 유성(대상 둘레 세 칸)과 독의 비.
const METEOR: u8 = 45;
const DOWNPOUR: u8 = 80;
const STAFF: u8 = 31;
const ORB: u8 = 43;
const HERE: Pos = (60, 60);
const MISSED: [Violation; 1] = [Violation::MissedHit];

/// [`HERE`]에 `weapon`을 들고 선 2번과, 체력이 `foes`만큼 남은 9번부터의 몬스터가 보인다.
fn facing(lossy: bool, weapon: u8, foes: &[(Pos, u8)]) -> Session {
    let mut s = if lossy {
        Session::lossy()
    } else {
        Session::new()
    };
    let mut hero = with_past(2, 30, 1, STEP_MS);
    if let ServerMsg::EnterPlayer {
        x, y, weapon: hand, ..
    } = &mut hero
    {
        ((*x, *y), *hand) = (HERE, weapon);
    }
    let foes = (9..)
        .zip(foes)
        .map(|(id, &(at, hp))| monster_at(id, at, hp));
    s.stream(2, &[hero].into_iter().chain(foes).collect::<Vec<_>>());
    s
}

fn cast(skill: u8, (x, y): Pos) -> ServerMsg {
    ServerMsg::SkillFx {
        src: 2,
        skill,
        x,
        y,
    }
}

fn strike(id: u16, hp_pct: u8) -> ServerMsg {
    hit(2, id, 1, SKILL, hp_pct)
}

/// 다친 몬스터를 모두 때리며 비를 부른 뒤.
fn raining(lossy: bool, foes: &[(Pos, u8)]) -> Session {
    let mut s = facing(lossy, ORB, foes);
    let wounded = (9..).zip(foes).filter(|(_, (_, hp))| *hp < 100);
    let mut start = vec![cast(DOWNPOUR, HERE)];
    start.extend(wounded.map(|(id, _)| strike(id, 40)));
    start.push(put(2, 2, RAIN, 0, 10_000));
    s.stream(10, &start);
    assert_eq!(s.kinds(), []);
    s
}

#[test]
fn a_skill_must_strike_every_wounded_foe_around_it() {
    let meteor = |lossy, foes: &[(Pos, u8)], rest: &[ServerMsg]| {
        let mut s = facing(lossy, STAFF, foes);
        s.stream(3, &[&[cast(METEOR, HERE), strike(9, 40)], rest].concat());
        s.kinds()
    };
    let foes = |other, hp| [(HERE, 50), (other, hp)];
    let wounded = foes((63, 57), 50);
    assert_eq!(meteor(false, &wounded, &[strike(10, 40)]), []);
    assert_eq!(meteor(false, &wounded, &[]), MISSED);
    assert_eq!(meteor(false, &foes((64, 60), 50), &[]), [], "네 칸");
    // 돌아가는 중이면 맞지 않고, 그때는 체력이 모두 찼다.
    assert_eq!(meteor(false, &foes(HERE, 100), &[]), []);
    let slain = [hit(3, 10, 90, NORMAL, 0), death(10)];
    let mut s = facing(false, STAFF, &wounded);
    s.stream(3, &[with_past(3, 1, 0, STEP_MS)]);
    let msgs = [&[cast(METEOR, HERE), strike(9, 40)], &slain[..]].concat();
    s.stream(4, &msgs);
    assert_eq!(s.kinds(), [], "먼저 쓰러졌다");
    // 막 보이게 된 것은 그 틱의 싸움이 끝난 뒤에 고른 것이다.
    let entered = [monster_at(11, HERE, 50), strike(10, 40)];
    assert_eq!(meteor(false, &wounded, &entered), []);
    assert_eq!(meteor(true, &wounded, &[]), [], "이동이 사라졌을 수 있다");
}

#[test]
fn rain_must_fall_ten_times_on_every_wounded_foe() {
    let near = [(HERE, 50), ((70, 60), 50)];
    let both = [9, 10].map(|id| strike(id, 40));
    let missed = |ticks: &[u32]| {
        let mut s = raining(false, &near);
        for &tick in ticks {
            s.stream(tick, &both);
            // `Pong`은 앞 프레임의 틱을 달고 따로 온다.
            s.stream(tick, &[ServerMsg::Pong { t: 1 }]);
        }
        s.stream(105, &[]);
        s.kinds()
    };
    let all = [20, 30, 40, 50, 60, 70, 80, 90, 100];
    assert_eq!(missed(&all), []);
    // 알릴 것이 없는 틱에는 프레임이 오지 않으므로, 다음 프레임에서야 그친 것을 안다.
    let both_missed = [Violation::MissedHit; 2];
    assert_eq!(missed(&all[..8]), both_missed, "마지막 한 번");
    assert_eq!(missed(&all[..3]), both_missed, "도중에 그침");

    let mut s = raining(false, &near);
    s.stream(20, &both);
    s.stream(30, &both[..1]);
    assert_eq!(s.kinds(), MISSED, "하나만 맞음");
}

#[test]
fn rain_may_spare_what_it_may_not_reach() {
    let next = |lossy, at: Pos, hp, msgs: &[ServerMsg]| {
        let mut s = raining(lossy, &[(HERE, 50), (at, hp)]);
        s.stream(20, &[&[strike(9, 40)], msgs].concat());
        s.kinds()
    };
    assert_eq!(next(false, (91, 75), 50, &[]), MISSED);
    // 비를 부른 사람은 이 틱에 한 칸 걸었을 수 있다.
    assert_eq!(next(false, (92, 60), 50, &[]), []);
    assert_eq!(next(false, (60, 76), 50, &[]), []);
    assert_eq!(next(false, HERE, 100, &[]), [], "돌아가는 중");
    assert_eq!(next(true, HERE, 50, &[]), [], "이동이 사라졌을 수 있다");

    // 마을에 들어서거나 나가면 때리기 전에 그친다.
    let mut s = raining(false, &[(HERE, 50)]);
    s.stream(20, &[put(2, 2, RAIN, 0, 0)]);
    s.stream(30, &[enter(3)]);
    assert_eq!(s.kinds(), []);
    let mut s = raining(false, &[(HERE, 50)]);
    s.stream(20, &[leave(&[2])]);
    assert_eq!(s.kinds(), []);
}
