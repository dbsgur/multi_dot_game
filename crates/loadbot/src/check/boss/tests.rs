use protocol::channel;
use protocol::hit_kind::*;

use super::*;
use crate::check::testing::*;
use crate::rules::tests::RULES;

const BOSS: u16 = 9;
const WRONG: [Violation; 1] = [Violation::BadBoss];

/// 제단에 서 있는 보스가 보이게 됐다.
fn arrive(hp_pct: u8) -> ServerMsg {
    let (x, y) = RULES.boss.altar();
    ServerMsg::EnterMonster {
        id: BOSS,
        kind: RULES.boss.kind.id,
        x,
        y,
        dir: 0,
        hp_pct,
    }
}

fn alive(next_in: u16, hp: u32) -> ServerMsg {
    let (x, y) = RULES.boss.altar();
    ServerMsg::Boss {
        state: boss_state::ALIVE,
        next_in,
        id: BOSS,
        x,
        y,
        hp,
        max_hp: 14_140,
    }
}

fn waiting(next_in: u16) -> ServerMsg {
    ServerMsg::Boss {
        state: boss_state::WAITING,
        next_in,
        id: 0,
        x: 0,
        y: 0,
        hp: 0,
        max_hp: 0,
    }
}

fn notice(name: &str) -> ServerMsg {
    ServerMsg::Chat {
        channel: channel::NOTICE,
        id: 0,
        name: name.into(),
        text: "알림".into(),
    }
}

/// 달라진 보스 체력을 보는 사람 모두에게 알린다.
fn shown(hp_pct: u8) -> ServerMsg {
    hit(BOSS, BOSS, 0, HEAL, hp_pct)
}

/// 2번이 보이는 채로 체력이 절반인 보스와 싸우다가 `msgs`를 받았다.
fn fighting(msgs: &[ServerMsg]) -> Vec<Violation> {
    let mut s = Session::new();
    s.stream(2, &[enter(2), arrive(50)]);
    s.stream(10, msgs);
    s.kinds()
}

#[test]
fn the_boss_seen_is_the_boss_announced() {
    let moved = |by| {
        let mut msg = alive(600, 7_100);
        if let ServerMsg::Boss { x, .. } = &mut msg {
            *x += by;
        }
        msg
    };
    assert_eq!(fighting(&[moved(0)]), []);
    assert_eq!(fighting(&[moved(2)]), WRONG, "다른 자리");
    assert_eq!(fighting(&[alive(600, 9_000)]), WRONG, "다른 체력");
    assert_eq!(fighting(&[alive(600, 0)]), WRONG, "죽은 보스");
}

#[test]
fn blows_on_the_boss_are_told_only_by_those_in_sight() {
    let blow = |src, hp_pct| hit(src, BOSS, 100, NORMAL, hp_pct);
    assert_eq!(fighting(&[blow(2, 50), blow(ME, 50)]), []);
    assert_eq!(fighting(&[blow(77, 50)]), [Violation::UnseenCombat]);
    // 쓰러뜨린 것은 보이지 않는 사람이 때렸어도 모두에게 온다.
    assert_eq!(fighting(&[blow(77, 0), death(BOSS)]), []);
    // 보이는 사람이 때린 것은 보스가 보이지 않아도 온다.
    let mut s = Session::new();
    s.stream(2, &[enter(2)]);
    s.stream(3, &[blow(2, 49)]);
    assert_eq!(s.kinds(), []);
}

#[test]
fn changed_health_is_shown_once_after_every_other_blow() {
    let blow = |hp_pct| hit(2, BOSS, 100, NORMAL, hp_pct);
    let other = hit(ME, 78, 5, SKILL, 50);
    assert_eq!(fighting(&[blow(49), shown(49)]), []);
    assert_eq!(fighting(&[shown(48)]), [], "보이지 않는 사람들이 때림");
    assert_eq!(fighting(&[blow(49)]), WRONG, "모두에게 알리지 않음");
    assert_eq!(fighting(&[shown(49), blow(49)]), WRONG);
    assert_eq!(fighting(&[shown(49), other]), WRONG);
    assert_eq!(fighting(&[shown(49), shown(48)]), WRONG);
    assert_eq!(fighting(&[hit(BOSS, BOSS, 5, HEAL, 49)]), WRONG);
    assert_eq!(fighting(&[hit(2, BOSS, 5, HEAL, 50)]), WRONG);
}

#[test]
fn the_boss_recovers_only_when_nobody_fought_for_long() {
    // 사람이 들고 나며 반올림된 만큼은 오른다.
    assert_eq!(fighting(&[shown(51)]), []);
    assert_eq!(fighting(&[shown(52)]), WRONG);
    let after = |ticks: u32, hp_pct| {
        let mut s = Session::new();
        s.stream(2, &[enter(2), arrive(50)]);
        s.stream(10, &[hit(2, BOSS, 100, NORMAL, 50)]);
        s.stream(10 + ticks, &[shown(hp_pct)]);
        s.kinds()
    };
    assert_eq!(after(900, 100), []);
    assert_eq!(after(899, 100), WRONG, "90초가 되기 전");
    assert_eq!(after(900, 90), WRONG, "일부만 회복함");
}

#[test]
fn the_time_left_only_runs_down() {
    let heard = |times: &[(u32, u16)]| {
        let mut s = Session::new();
        for &(tick, next_in) in times {
            let news = (next_in == 60).then(|| notice(""));
            let msgs: Vec<_> = news.into_iter().chain([alive(next_in, 14_140)]).collect();
            s.stream(tick, &msgs);
        }
        s.kinds()
    };
    assert_eq!(heard(&[(10, 600), (20, 599), (30, 598), (5410, 60)]), []);
    assert_eq!(heard(&[(10, 601)]), WRONG);
    assert_eq!(heard(&[(10, 0)]), WRONG);
    assert_eq!(heard(&[(10, 600), (20, 600)]), WRONG);
    assert_eq!(heard(&[(10, 600), (20, 598)]), WRONG);

    // 접속하며 받은 것은 한 틱 앞에 센 것이라 같은 틱에 모두가 받은 것보다 1초 많을 수 있다.
    let mut s = Session::new();
    s.stream(
        21,
        &[welcome((1, 1)), alive(598, 14_140), alive(597, 14_140)],
    );
    s.stream(31, &[alive(596, 14_140)]);
    assert_eq!(s.kinds(), []);
}

#[test]
fn the_boss_leaves_when_its_time_is_up() {
    let leave_at = |tick| {
        let mut s = Session::new();
        s.stream(10, &[arrive(100), alive(2, 14_140)]);
        s.stream(20, &[alive(1, 14_140)]);
        s.stream(tick, &[leave(&[BOSS]), notice(""), waiting(1200)]);
        s.kinds()
    };
    assert_eq!(leave_at(30), []);
    assert_eq!(leave_at(28), []);
    assert_eq!(leave_at(35), WRONG);
    // 쓰러뜨리면 언제든 끝난다.
    let mut s = Session::new();
    s.stream(10, &[arrive(3), alive(500, 500)]);
    let blow = hit(ME, BOSS, 900, SKILL, 0);
    s.stream(15, &[notice(""), blow, death(BOSS), waiting(1700)]);
    assert_eq!(s.kinds(), []);
}

#[test]
fn everyone_hears_when_the_boss_comes_is_about_to_leave_and_ends() {
    let live = |news: [usize; 4]| {
        let mut s = Session::new();
        s.stream(5, &[waiting(1)]);
        let steps = [
            (10, alive(600, 14_140)),
            (5400, alive(61, 14_140)),
            (5410, alive(60, 14_140)),
            (6010, waiting(1200)),
        ];
        for ((tick, state), count) in steps.into_iter().zip(news) {
            let mut msgs = vec![notice(""); count];
            msgs.push(state);
            s.stream(tick, &msgs);
        }
        s.kinds()
    };
    assert_eq!(live([1, 0, 1, 1]), []);
    assert_eq!(live([0, 0, 1, 1]), WRONG, "나타남");
    assert_eq!(live([1, 1, 1, 1]), WRONG, "1분이 남기 전");
    assert_eq!(live([1, 0, 0, 1]), WRONG, "1분 남음");
    assert_eq!(live([1, 0, 2, 1]), WRONG, "두 번");
    assert_eq!(live([1, 0, 1, 0]), WRONG, "끝남");
}

#[test]
fn notices_are_from_the_operators_or_about_the_boss() {
    assert_eq!(fighting(&[notice("공지")]), []);
    assert_eq!(fighting(&[notice("나")]), [Violation::BadChat]);
}

#[test]
fn the_ground_is_marked_around_the_boss_or_under_one_who_stepped_back() {
    let (x, y) = RULES.boss.altar();
    let slam = |x, radius, ms| ServerMsg::Slam { x, y, radius, ms };
    assert_eq!(fighting(&[slam(x + 6, 3, 1500)]), []);
    assert_eq!(fighting(&[slam(x - 20, 2, 1500)]), []);
    assert_eq!(fighting(&[slam(x, 4, 1500)]), WRONG);
    assert_eq!(fighting(&[slam(x, 3, 500)]), WRONG);
    assert_eq!(
        fighting(&[slam(x + 7, 3, 1500)]),
        WRONG,
        "보스가 가지 않는 자리"
    );
    assert_eq!(
        fighting(&[slam(x - 21, 2, 1500)]),
        WRONG,
        "제단에서 먼 자리"
    );
}
