use super::*;

/// 1번 사람이 `now`에 건, `ticks` 동안 가는 효과.
fn effect(kind: EffectKind, value: f64, now: u32, ticks: u32) -> Lasting {
    Lasting::new(kind, value, 0, 1, now, ticks)
}

fn with(kind: EffectKind, value: f64) -> Statuses {
    let mut statuses = Statuses::default();
    statuses.put(effect(kind, value, 0, 100), 9, 0);
    statuses
}

/// (백분율, 남은 ms, 건 사람)
fn told(msg: Option<ServerMsg>) -> Option<(u8, u16, u16)> {
    msg.map(|msg| match msg {
        ServerMsg::Status {
            id: 9,
            value,
            ms,
            src,
            ..
        } => (value, ms, src),
        other => panic!("{other:?}"),
    })
}

#[test]
fn the_stronger_one_stays_and_equals_only_add_time() {
    let mut statuses = Statuses::default();
    let mut put = |by, value, now, ticks| {
        let new = Lasting::new(AtkUp, value, 0, by, now, ticks);
        told(statuses.put(new, 9, now))
    };
    assert_eq!(put(1, 0.2, 0, 100), Some((20, 10_000, 1)));
    assert_eq!(put(2, 0.19, 10, 1000), None, "더 약한 것은 걸리지 않는다");
    assert_eq!(
        put(2, 0.2, 50, 100),
        Some((20, 10_000, 1)),
        "세기가 같으면 시간만 새로 한다"
    );
    assert_eq!(put(2, 0.2, 51, 10), None, "남은 시간이 줄지는 않는다");
    assert_eq!(put(2, 0.374, 60, 10), Some((37, 1000, 2)));
    assert_eq!(statuses.atk(100), 137);
    statuses.advance(69);
    assert!(statuses.has(AtkUp));
    statuses.advance(70);
    assert!(!statuses.has(AtkUp), "약했던 것이 되살아나지 않는다");
}

#[test]
fn different_effects_live_side_by_side() {
    let mut statuses = with(AtkUp, 0.2);
    statuses.put(effect(DefUp, 0.5, 0, 100), 9, 0);
    statuses.put(effect(Stun, 0.0, 0, 5), 9, 0);
    assert_eq!((statuses.atk(10), statuses.def(10)), (12, 15));
    assert!(statuses.is_helpless());
    assert_eq!(statuses.msgs(9, 0).count(), 3);
}

#[test]
fn the_last_taunt_always_wins() {
    let mut statuses = Statuses::default();
    for (by, ticks) in [(1, 60), (2, 10), (1, 5)] {
        let taunt = Lasting::new(Taunt, 0.0, 0, by, 0, ticks);
        let news = told(statuses.put(taunt, 9, 0));
        assert_eq!(news, Some((0, ticks as u16 * 100, by)));
        assert_eq!(statuses.taunter(), Some(by));
    }
    statuses.advance(5);
    assert_eq!(statuses.taunter(), None, "앞의 도발로 돌아가지 않는다");
}

#[test]
fn harm_over_time_comes_every_second_starting_one_second_later() {
    for (kind, ticks, times) in [(Burn, 30, 3), (Bleed, 50, 5), (Poison, 60, 6)] {
        let mut statuses = Statuses::default();
        statuses.put(Lasting::new(kind, 0.2, 7, 3, 100, ticks), 9, 100);
        let mut hurt_at = Vec::new();
        for now in 101..200 {
            for hurt in statuses.advance(now) {
                assert_eq!((hurt.by, hurt.amount), (3, 7));
                hurt_at.push(now);
            }
        }
        let expected: Vec<u32> = (1..=times).map(|second| 100 + second * 10).collect();
        assert_eq!(hurt_at, expected);
        assert!(!statuses.has(kind));
    }
    let mut statuses = with(AtkUp, 0.2);
    assert!((1..200).all(|now| statuses.advance(now).is_empty()));
}

#[test]
fn harm_over_time_is_compared_by_what_it_takes() {
    let mut statuses = Statuses::default();
    let mut put = |by, value, amount| {
        let new = Lasting::new(Poison, value, amount, by, 0, 60);
        told(statuses.put(new, 9, 0)).map(|(.., by)| by)
    };
    assert_eq!(put(1, 0.5, 5), Some(1));
    assert_eq!(put(2, 0.35, 30), Some(2), "공격력이 센 사람의 독이 더 세다");
    assert_eq!(put(1, 0.5, 5), None);
}

#[test]
fn a_shield_takes_damage_until_it_breaks() {
    let mut statuses = Statuses::default();
    let put = |statuses: &mut Statuses, amount| {
        let new = Lasting::new(Shield, 0.2, amount, 1, 0, 80);
        statuses.put(new, 9, 0).is_some()
    };
    assert_eq!(statuses.absorb(5), (0, false));
    assert!(put(&mut statuses, 30));
    assert_eq!(statuses.absorb(20), (20, false));
    assert!(!put(&mut statuses, 9), "남은 것보다 약하면 걸리지 않는다");
    assert!(put(&mut statuses, 30), "줄어든 보호막은 새것으로 바뀐다");
    assert_eq!(statuses.absorb(29), (29, false));
    assert_eq!(statuses.absorb(5), (1, true));
    assert!(!statuses.has(Shield));
    assert_eq!(statuses.absorb(5), (0, false));
}

#[test]
fn numbers_round_the_way_the_rules_say() {
    // 내림(능력치 × (1 ± value))
    assert_eq!(with(AtkUp, 0.25).atk(33), 41);
    assert_eq!(with(AtkDown, 0.2).atk(79), 63);
    assert_eq!(with(DefUp, 0.6).def(22), 35);
    assert_eq!(with(DefDown, 0.25).def(22), 16);
    assert_eq!(with(AtkUp, 0.25).def(33), 33, "공격력만 오른다");
    assert_eq!(with(AtkUp, 0.75).atk(100_000), 175_000);
    let most = with(DefUp, 1.0).def(u16::MAX);
    assert_eq!(most, u16::MAX, "방어력은 2바이트에서 멈춘다");
    // 올림(틱 × (1 − value)). 딱 떨어지는 것은 소수 오차로 커지지 않는다.
    assert_eq!(with(Haste, 0.3).attack_ticks(9), 7);
    assert_eq!(with(Haste, 0.3).attack_ticks(10), 7);
    assert_eq!(with(Haste, 0.75).attack_ticks(6), 2);
    // 올림(틱 ÷ (1 − value))
    assert_eq!(with(Slow, 0.4).step_ticks(3), 5);
    assert_eq!(with(Slow, 0.4).step_ticks(4), 7);
    assert_eq!(with(Slow, 0.75).step_ticks(5), 20);
    // 올림(피해 × (1 − value)), 내림(받은 피해 × value)
    assert_eq!(with(Reduce, 0.5).soften(7), 4);
    assert_eq!(with(Reduce, 0.3).soften(10), 7);
    assert_eq!(with(Reduce, 0.75).soften(1), 1);
    assert_eq!(with(Reflect, 0.4).returned(9), 3);
    assert_eq!(with(Reflect, 0.4).returned(2), 0);

    let nothing = Statuses::default();
    assert_eq!((nothing.atk(9), nothing.def(9)), (9, 9));
    assert_eq!((nothing.attack_ticks(9), nothing.step_ticks(9)), (9, 9));
    assert_eq!((nothing.soften(9), nothing.returned(9)), (9, 0));
}

#[test]
fn whoever_leaves_takes_only_their_taunts_and_poisons_along() {
    let mut statuses = Statuses::default();
    for (kind, by) in [(Taunt, 1), (Burn, 1), (Poison, 2), (Slow, 1), (DefDown, 1)] {
        statuses.put(Lasting::new(kind, 0.2, 5, by, 0, 50), 9, 0);
    }
    assert_eq!(statuses.forget(1), [Taunt, Burn]);
    assert_eq!(statuses.clear(), [Poison, Slow, DefDown]);
}
