//! 보스와 싸우는 나.

use protocol::{boon, boss_state};

use super::*;
use crate::map::Coord;
use crate::rules::Wish;

const BOSS: u16 = 900;
const WRONG: [Violation; 1] = [Violation::BadBoss];

fn points(points: u8) -> ServerMsg {
    ServerMsg::BossPoints { points, need: 6 }
}

/// 제단에서 왼쪽으로 `away`칸 떨어진 자리.
fn beside(away: Coord) -> Pos {
    let (x, y) = RULES.boss.altar();
    (x - away, y)
}

fn slam(away: Coord, radius: u8) -> ServerMsg {
    let (x, y) = beside(away);
    ServerMsg::Slam {
        x,
        y,
        radius,
        ms: 1500,
    }
}

/// 보스가 제단에 나와 있고, 나는 거기서 `away`칸 떨어져 있다. 접속한 지 2초가 지났다.
fn facing(level: u8, away: Coord, visible: bool) -> Me {
    facing_as(Truth::new(level), away, visible)
}

fn facing_as(truth: Truth, away: Coord, visible: bool) -> Me {
    let (x, y) = RULES.boss.altar();
    let mut me = Me::at(beside(away), truth);
    let state = ServerMsg::Boss {
        state: boss_state::ALIVE,
        next_in: 600,
        id: BOSS,
        x,
        y,
        hp: 10_000,
        max_hp: 10_000,
    };
    let enter = ServerMsg::EnterMonster {
        id: BOSS,
        kind: RULES.boss.kind.id,
        x,
        y,
        dir: 0,
        hp_pct: 100,
    };
    me.next(20, &[state]);
    if visible {
        me.next(1, &[enter]);
    }
    assert_eq!(me.kinds(), []);
    me
}

#[test]
fn armor_never_stops_a_quarter_of_the_boss() {
    let struck = |def: u16, amount: u32, weak: bool| {
        let mut me = facing(30, 2, true);
        me.own.stats.as_mut().unwrap().def = def;
        if weak {
            // 오브의 쇠약은 6초 동안 공격력을 25% 낮춘다.
            let curse = [
                crate::check::testing::enter(5),
                skill_fx(5, 60),
                put(5, BOSS, status::ATK_DOWN, 25, 6000),
            ];
            me.view.reliable(me.tick, &curse, &mut Findings::default());
        }
        me.tick += 1;
        me.own.frame(
            me.tick,
            &[hit(BOSS, ME, amount, NORMAL, 90)],
            &me.view,
            &mut me.found,
        );
        me.kinds().contains(&Violation::WrongDamage)
    };
    assert!(!struck(30, 50, false));
    assert!(!struck(84, 20, false));
    assert!(struck(84, 1, false), "방어력이 다 막음");
    assert!(struck(84, 19, false));
    assert!(!struck(84, 15, true), "약화된 공격력의 25%");
    assert!(struck(84, 20, true));
}

#[test]
fn a_slam_lands_only_where_and_when_it_was_marked() {
    // 1레벨의 방어력은 1이라 내려치기에 169, 기본 공격에 79를 잃는다.
    let slammed = |marks: &[ServerMsg], ticks, visible| {
        let mut me = facing(1, 3, visible);
        me.next(1, marks);
        me.then(ticks, &[hit(BOSS, ME, 169, NORMAL, 0), death(ME)], |t| {
            t.hp = 0;
        });
        me.kinds()
    };
    assert_eq!(slammed(&[slam(0, 3)], 15, true), []);
    assert_eq!(
        slammed(&[slam(5, 2)], 15, false),
        [],
        "보이지 않아도 표시는 옴"
    );
    let wrong = [Violation::WrongDamage];
    assert_eq!(slammed(&[], 15, true), wrong);
    assert_eq!(slammed(&[slam(0, 3)], 14, true), wrong);
    assert_eq!(slammed(&[slam(6, 2)], 15, true), wrong, "한 칸 밖");
    assert_eq!(slammed(&[], 15, false), WRONG, "표시도 없고 보이지도 않음");

    // 접속하기 전에 표시한 것은 모른다.
    let mut me = facing(1, 0, true);
    me.view.join(me.tick);
    me.then(14, &[hit(BOSS, ME, 169, NORMAL, 0), death(ME)], |t| {
        t.hp = 0;
    });
    assert_eq!(me.kinds(), []);
}

#[test]
fn slams_are_marked_for_those_near_the_altar_or_in_sight() {
    let marked = |away, visible| {
        let mut me = facing(20, away, visible);
        me.next(1, &[slam(0, 3)]);
        me.kinds()
    };
    assert_eq!(marked(22, false), []);
    assert_eq!(marked(23, true), []);
    assert_eq!(marked(23, false), WRONG);
}

#[test]
fn points_rise_one_by_one_and_are_lost_only_after_a_long_rest() {
    let rest = |ticks, told: bool| {
        let mut me = facing(20, 2, true);
        me.next(1, &[points(1)]);
        me.next(50, &[points(2)]);
        let guide = ServerMsg::Chat {
            channel: channel::SYSTEM,
            id: 0,
            name: String::new(),
            text: "싸우는 사람이 없어 잿빛 이무기가 기운을 되찾았습니다".into(),
        };
        let mut msgs = vec![points(0)];
        if told {
            msgs.insert(0, guide);
        }
        me.next(ticks, &msgs);
        me.kinds()
    };
    assert_eq!(rest(900, true), []);
    assert_eq!(rest(899, true), WRONG, "90초가 되기 전");
    assert_eq!(rest(900, false), WRONG, "까닭을 알리지 않음");

    // 점수가 가득 찬 뒤에도 누가 때리고 있으면 싸우는 중이다.
    let mut me = facing(20, 2, true);
    me.next(1, &[points(1)]);
    me.next(600, &[hit(ME, BOSS, 1, SKILL, 100)]);
    assert!(me.view.may_start_over(me.tick + 1), "되돌려준 피해");
    me.next(1, &[hit(ME, BOSS, 1, NORMAL, 100)]);
    assert!(!me.view.may_start_over(me.tick + 899));
    assert!(me.view.may_start_over(me.tick + 900));

    let mut me = facing(20, 2, true);
    me.next(1, &[points(2)]);
    me.next(1, &[ServerMsg::BossPoints { points: 3, need: 5 }]);
    assert_eq!(me.kinds(), [Violation::BadBoss; 2]);
}

#[test]
fn the_boss_pays_those_who_fought_long_enough_with_gear() {
    // `rest`는 첫 점수를 얻고 쉰 시간이다.
    let raid_after = |rest: u32, upto: u8, idle: u32, loot: bool| {
        let mut me = Me::at(FIELD, Truth::new(20));
        for point in 1..=upto {
            me.next(if point == 2 { rest } else { 50 }, &[points(point)]);
        }
        assert_eq!(me.kinds(), []);
        let mut msgs = vec![reward(2000, 2000)];
        if loot {
            let found = ItemStack {
                uid: 2,
                item: 3,
                plus: 0,
                slot: slot::BAG,
            };
            me.truth.items.push(found);
            msgs.extend([me.truth.list(), ServerMsg::Loot { uid: 2, item: 3 }]);
        }
        me.then(idle, &msgs, |t| (t.exp, t.gold) = (2000, 2000));
        me.kinds()
    };
    let raid = |upto, idle, loot| raid_after(50, upto, idle, loot);
    assert_eq!(raid(6, 1, true), []);
    assert_eq!(raid(6, 1, false), [Violation::BadBoss], "장비가 없음");
    // 금방 쓰러뜨렸으면 처음부터 싸운 사람은 여섯 점이 안 되어도 받는다.
    assert_eq!(raid(3, 1, true), []);
    assert_eq!(raid(3, 199, true), []);
    assert_eq!(raid(3, 200, true), [Violation::BadBoss], "6구간에 3점");
    assert_eq!(raid(5, 1000, true), [Violation::BadBoss]);
    // 30초 넘게 쉬었다가 돌아왔으면 돌아온 때부터 센다.
    assert_eq!(raid_after(300, 3, 1, true), []);
    assert_eq!(raid_after(299, 3, 1, true), [Violation::BadBoss]);
    assert_eq!(raid(0, 1, true), [Violation::BadBoss]);
}

#[test]
fn latecomers_need_every_point_and_nobody_who_fought_goes_unpaid() {
    // 보스의 체력이 `hp_pct`일 때부터 `upto`점까지 싸웠고, 쓰러지는 것을 보았다.
    let fight = |boons: Boons, hp_pct, upto: u8, paid: bool| {
        let mut truth = Truth::new(20);
        truth.boons = boons;
        let ability = truth.ability();
        (truth.hp, truth.mp) = (ability.max_hp, ability.max_mp);
        let mut me = facing_as(truth, 2, true);
        me.next(1, &[hit(5, BOSS, 100, NORMAL, hp_pct)]);
        for point in 1..=upto {
            me.next(50, &[points(point)]);
        }
        assert_eq!(me.kinds(), []);
        let mut msgs = vec![death(BOSS)];
        if paid {
            let slot = slot::BAG;
            let found = ItemStack {
                uid: 2,
                item: 3,
                plus: 0,
                slot,
            };
            me.truth.items.push(found);
            msgs.extend([
                reward(2000, 2000),
                me.truth.list(),
                ServerMsg::Loot { uid: 2, item: 3 },
            ]);
        }
        me.then(1, &msgs, |t| {
            if paid {
                (t.exp, t.gold) = (2000, 2000);
            }
        });
        me.kinds()
    };
    let reborn = Boons::default().with(Wish {
        boon: boon::SPEED,
        weapon: 0,
    });
    let raid = |hp_pct, upto, paid| fight(reborn, hp_pct, upto, paid);
    assert_eq!(raid(90, 3, true), []);
    assert_eq!(raid(90, 3, false), WRONG, "처음부터 싸웠는데 빈손");
    // 환생한 사람이 하나도 없으면 줄지 않는데, 남이 환생했는지는 견주지 않는다.
    assert_eq!(fight(Boons::default(), 90, 3, false), []);
    assert_eq!(fight(Boons::default(), 90, 6, false), WRONG);
    assert_eq!(raid(40, 5, true), WRONG, "거의 다 쓰러졌을 때 옴");
    assert_eq!(raid(40, 5, false), []);
    assert_eq!(raid(40, 6, true), []);
    assert_eq!(raid(40, 6, false), WRONG);
    // 절반 언저리는 보이는 1% 안에서 어느 쪽인지 모른다.
    assert_eq!(raid(50, 3, true), []);
    assert_eq!(raid(50, 3, false), []);
}

#[test]
fn whoever_joins_as_the_boss_drops_below_half_is_a_latecomer() {
    // 앞 프레임에는 `before`%였는데, 내가 첫 점수를 얻은 틱에 남들이 `after`%까지 깎았다.
    let fight = |before, after| {
        let mut truth = Truth::new(20);
        truth.boons = Boons::default().with(Wish {
            boon: boon::SPEED,
            weapon: 0,
        });
        let ability = truth.ability();
        (truth.hp, truth.mp) = (ability.max_hp, ability.max_mp);
        let mut me = facing_as(truth, 2, true);
        me.next(1, &[hit(5, BOSS, 100, NORMAL, before)]);
        me.next(1, &[points(1), hit(5, BOSS, 100, NORMAL, after)]);
        assert_eq!(me.kinds(), []);
        me.next(1, &[death(BOSS)]);
        me.kinds()
    };
    assert_eq!(fight(100, 60), WRONG, "일찍부터 싸웠는데 빈손");
    assert_eq!(fight(100, 40), []);
    assert_eq!(fight(58, 45), []);
}
