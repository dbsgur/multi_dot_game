//! 때리고 맞은 것과 스킬.

use super::*;

/// 지금 든 무기로 몬스터를 때려 `amount`를 깎았다.
fn strike(amount: u32) -> ServerMsg {
    hit(ME, FOE, amount, NORMAL, 80)
}

#[test]
fn a_blow_takes_attack_minus_defense() {
    assert_eq!(judge(&[strike(12)], |_| {}), []);
    let wrong = [Violation::WrongDamage];
    assert_eq!(judge(&[strike(13)], |_| {}), wrong);
    assert_eq!(judge(&[strike(11)], |_| {}), wrong);
    let struck = |amount| judge(&[hit(FOE, ME, amount, NORMAL, 70)], |t| t.hp -= amount);
    assert_eq!(struck(5), []);
    assert_eq!(struck(6), wrong);
}

#[test]
fn buffs_and_curses_change_the_damage() {
    let mut me = Me::fighting();
    // 다른 사람이 몬스터의 방어력을 25% 낮추고 내 피해를 30% 줄여 준다.
    let helper = crate::check::testing::enter(5);
    let curse = [skill_fx(5, 60), put(5, FOE, status::DEF_DOWN, 25, 8000)];
    let guard = [skill_fx(5, 29), put(5, ME, status::REDUCE, 30, 6000)];
    me.next(1, &[helper]);
    me.next(1, &curse);
    me.next(1, &guard);
    // 방어력 2 → 1.
    me.next(1, &[strike(13)]);
    // 5의 70%. 줄어든 피해는 정확히 재지 않는다.
    me.then(20, &[hit(FOE, ME, 3, NORMAL, 70)], |t| t.hp -= 3);
    assert_eq!(me.kinds(), []);
}

#[test]
fn attacks_and_skills_keep_their_pace() {
    let mut me = Me::fighting();
    me.next(1, &[strike(12)]);
    me.next(11, &[strike(12)]);
    // 베어넘기기: 공격력 14의 1.4배에서 방어력 2를 뺀다.
    let [cooldown, shown] = accepted(1);
    let msgs = [cooldown, shown, hit(ME, FOE, 17, SKILL, 80)];
    me.then(1, &msgs, |t| t.mp = 29);
    assert_eq!(me.kinds(), []);
    me.next(6, &[strike(12)]);
    assert_eq!(me.kinds(), [Violation::TooSoon], "스킬을 쓰고 0.7초를 쉰다");
    me.then(20, &msgs, |t| t.mp = 25);
    assert_eq!(me.kinds()[1..], [Violation::TooSoon], "재사용 대기 4초");
}

#[test]
fn my_skill_strikes_whatever_stands_where_it_lands() {
    // 맞힐 것이 없으면 아무도 맞지 않아도 된다.
    let mut me = Me::at(FIELD, Truth::new(1));
    me.then(1, &accepted(1), |t| t.mp = 29);
    assert_eq!(me.kinds(), []);
    // 그 자리에 다친 몬스터가 서 있으면 맞아야 한다.
    let mut me = Me::fighting();
    me.next(1, &[strike(12)]);
    me.then(11, &accepted(1), |t| t.mp = 29);
    assert_eq!(me.kinds(), [Violation::MissedHit]);
}

#[test]
fn only_open_skills_of_the_weapon_in_hand_are_accepted() {
    let cast = |level, skill: u8| {
        let mut me = Me::at(FIELD, Truth::new(level));
        let mp = RULES.skill(skill).unwrap().mp;
        let mut msgs = accepted(skill).to_vec();
        if (5..30).contains(&level) {
            msgs.push(ServerMsg::Focus {
                counts: vec![0; 9],
                band: 1,
            });
        }
        me.then(1, &msgs, |t| t.mp -= mp);
        me.kinds()
    };
    assert_eq!(cast(10, 3), []);
    let wrong = [Violation::WrongSkill];
    assert_eq!(cast(9, 3), wrong, "10레벨부터");
    assert_eq!(cast(30, 6), wrong, "전념이 없다");
    assert_eq!(cast(30, 9), wrong, "카타나의 스킬");
}

#[test]
fn accepted_skills_are_shown_and_wait_as_long_as_the_data_says() {
    let [cooldown, shown] = accepted(1);
    let cost = |t: &mut Truth| t.mp = 29;
    let wrong = [Violation::BadCooldown];
    assert_eq!(judge(&[cooldown], cost), wrong);
    assert_eq!(judge(std::slice::from_ref(&shown), |_| {}), wrong);
    let short = ServerMsg::Cooldown { skill: 1, ms: 3000 };
    assert_eq!(judge(&[short, shown], cost), wrong);
}

#[test]
fn my_own_blessing_is_exactly_as_strong_as_my_focus() {
    // 스킬 7: 10초 동안 공격력 25%. 전념 2면 32.5%라 33으로 온다.
    let bless = |value| {
        let mut truth = Truth::new(20);
        truth.mp -= 14;
        let mut me = Me::at(FIELD, Truth::new(20));
        me.own.focus.start(
            (&[2, 0, 0, 0, 0, 0, 0, 0, 0], 0),
            20,
            1,
            &RULES,
            &mut Findings::default(),
        );
        let mut stats = truth.stats();
        if let ServerMsg::Stats { atk, .. } = &mut stats {
            *atk = (f64::from(*atk) * 1.325) as u32;
        }
        let status = put(ME, ME, status::ATK_UP, value, 10_000);
        let [cooldown, shown] = accepted(7);
        let focus = ServerMsg::Focus {
            counts: vec![2, 0, 0, 0, 0, 0, 0, 0, 0],
            band: 1,
        };
        me.next(1, &[cooldown, shown, status, focus, stats]);
        me.kinds()
    };
    assert_eq!(bless(33), []);
    assert_eq!(bless(25), [Violation::BadStatus, Violation::BadStats]);
}

#[test]
fn swapping_changes_the_hand_and_waits() {
    let mut truth = Truth::new(1);
    truth.items.push(ItemStack {
        uid: 2,
        item: 7,
        plus: 0,
        slot: slot::SPARE,
    });
    let mut me = Me::at(FIELD, truth);
    let swap = |me: &mut Me, ticks, item| {
        for stack in &mut me.truth.items {
            stack.slot = slot::MAIN + slot::SPARE - stack.slot;
        }
        let max_hp = me.truth.ability().max_hp;
        let cooldown = ServerMsg::Cooldown {
            skill: SWAP,
            ms: 1500,
        };
        let msgs = [
            cooldown,
            ServerMsg::Weapon {
                id: ME,
                item,
                plus: 0,
            },
            me.truth.list(),
        ];
        me.own.asked(&ClientMsg::Swap { slot: slot::SPARE });
        me.then(ticks, &msgs, |t| t.hp = max_hp);
    };
    swap(&mut me, 1, 7);
    assert_eq!(me.own.weapon().unwrap().id, 2);
    swap(&mut me, 15, GLAIVE);
    assert_eq!(me.kinds(), []);
    swap(&mut me, 14, 7);
    assert_eq!(me.kinds(), [Violation::TooSoon]);
}

#[test]
fn a_blow_with_an_unknown_weapon_is_found_and_the_bot_keeps_watching() {
    let mut me = Me::at(FIELD, Truth::new(6));
    me.next(1, &[monster_at(FOE, (91, 128), 100)]);
    let hold = |item| ServerMsg::Weapon {
        id: ME,
        item,
        plus: 0,
    };
    let blow = strike(me.truth.ability().atk - 2);
    me.next(1, &[hold(250), blow.clone()]);
    assert_eq!(me.kinds(), [Violation::WrongGear]);
    // 다시 아는 무기로 때린 것은 전념으로 센다.
    let focus = ServerMsg::Focus {
        counts: vec![0; 9],
        band: 1,
    };
    me.next(20, &[hold(GLAIVE), blow, focus]);
    assert_eq!(me.kinds(), [Violation::WrongGear]);
}

#[test]
fn only_a_shield_blocks_and_only_a_mirror_returns() {
    let blocked = hit(FOE, ME, 5, BLOCKED, 83);
    let returned = hit(ME, FOE, 2, SKILL, 97);
    assert_eq!(
        judge(std::slice::from_ref(&blocked), |_| {}),
        [Violation::BadStatus]
    );
    assert_eq!(
        judge(std::slice::from_ref(&returned), |_| {}),
        [Violation::BadHit]
    );

    // 막 걸린 것은 `Hit`보다 뒤에 온다.
    let mut me = Me::fighting();
    me.next(1, &[crate::check::testing::enter(5)]);
    let shield = put(5, ME, status::SHIELD, 20, 8000);
    me.next(1, &[skill_fx(5, 59), blocked.clone(), shield]);
    me.next(20, &[blocked]);
    let mirror = put(5, ME, status::REFLECT, 40, 6000);
    let struck = hit(FOE, ME, 5, NORMAL, 75);
    me.then(
        20,
        &[skill_fx(5, 31), struck.clone(), returned.clone(), mirror],
        |t| {
            t.hp -= 5;
        },
    );
    assert_eq!(me.kinds(), []);
    // 맞지도 않았는데 되돌려주거나, 한 번 맞고 두 번 되돌려준다.
    me.next(1, std::slice::from_ref(&returned));
    assert_eq!(me.kinds(), [Violation::BadHit]);
    me.then(20, &[struck, returned.clone(), returned], |t| t.hp -= 5);
    assert_eq!(me.kinds(), [Violation::BadHit; 2]);
}

#[test]
fn a_blow_between_two_blessings_is_not_measured() {
    let mut me = Me::fighting();
    me.next(1, &[crate::check::testing::enter(5)]);
    let renewed = put(5, ME, status::ATK_UP, 20, 15_000);
    // 버프가 끝난 틱에 맨손의 힘으로 때리고, 곧바로 다시 걸렸다.
    let mut stats = me.truth.stats();
    if let ServerMsg::Stats { atk, .. } = &mut stats {
        *atk = 16;
    }
    let first = [skill_fx(5, 57), renewed.clone(), stats.clone()];
    me.next(1, &first);
    me.next(150, &[skill_fx(5, 57), strike(12), renewed, stats]);
    assert_eq!(me.kinds(), []);
}

#[test]
fn a_blow_may_end_a_blessing_and_a_level_at_once() {
    let worn_off = |amount| {
        let mut truth = Truth::new(1);
        truth.exp = 10;
        let mut me = Me::at(FIELD, truth);
        let others = [
            crate::check::testing::enter(5),
            monster_at(FOE, (91, 128), 100),
        ];
        me.next(1, &others);
        let mut stats = me.truth.stats();
        if let ServerMsg::Stats { atk, .. } = &mut stats {
            *atk = 16;
        }
        let bless = put(5, ME, status::ATK_UP, 20, 15_000);
        me.next(1, &[skill_fx(5, 57), bless, stats]);
        let won = [
            hit(ME, FOE, amount, NORMAL, 0),
            death(FOE),
            reward(11, 3),
            ServerMsg::LevelUp { id: ME, level: 2 },
        ];
        me.then(150, &won, |t| {
            (*t, t.exp, t.gold) = (Truth::new(2), 1, 3);
        });
        me.kinds()
    };
    // 앞에 들은 공격력에는 버프가, 뒤의 것에는 오른 레벨이 들어 있지만 때린 것은 14로다.
    assert!(Truth::new(2).ability().atk > 14);
    assert_eq!(worn_off(14 - 2), []);
    assert_eq!(worn_off(14 - 3), [Violation::WrongDamage]);
}

#[test]
fn help_is_paid_only_when_it_is_worth_more_than_the_blows() {
    let paid = |exp, gold, help| {
        let mut me = Me::at(FIELD, Truth::new(3));
        me.then(1, &[ServerMsg::Reward { exp, gold, help }], |t| {
            (t.exp, t.gold) = (exp, gold);
        });
        me.kinds()
    };
    // 2레벨 몬스터는 경험치 11에 골드 2~4. 도운 몫은 절반까지다.
    assert_eq!(paid(6, 2, true), []);
    assert_eq!(paid(11, 3, false), []);
    assert_eq!(paid(11, 2, true), [Violation::BadReward], "혼자 다 잡음");
}

/// 무엇이 쓰러졌는지 보았으면, 다른 것을 잡아야 받을 보상도 틀린 것이다.
#[test]
fn a_reward_belongs_to_what_fell() {
    let slay = |blow: bool, paid: &[(u32, u32)], found: Option<u8>| {
        let mut truth = Truth::new(6);
        truth.exp = 10;
        let mut me = Me::at(FIELD, truth);
        me.next(1, &[monster_at(FOE, (91, 128), 100)]);
        let mut msgs = vec![death(FOE)];
        if blow {
            let amount = me.truth.ability().atk - 2;
            msgs.insert(0, hit(ME, FOE, amount, NORMAL, 0));
            let counts = vec![0; 9];
            msgs.push(ServerMsg::Focus { counts, band: 1 });
        }
        msgs.extend(paid.iter().map(|&(exp, gold)| reward(exp, gold)));
        if let Some(item) = found {
            let slot = slot::BAG;
            me.truth.items.push(ItemStack {
                uid: 2,
                item,
                plus: 0,
                slot,
            });
            msgs.extend([me.truth.list(), ServerMsg::Loot { uid: 2, item }]);
        }
        me.then(1, &msgs, |t| {
            t.exp += paid.iter().map(|paid| paid.0).sum::<u32>();
            t.gold = paid.iter().map(|paid| paid.1).sum();
        });
        me.kinds()
    };
    let wrong = [Violation::BadReward];
    // 2레벨 몬스터가 쓰러졌다. 38과 22는 11레벨 몬스터의 경험치와 골드다.
    assert_eq!(slay(true, &[(11, 4)], None), []);
    assert_eq!(slay(true, &[(38, 22)], None), wrong);
    assert_eq!(slay(false, &[(38, 22)], None), [], "내가 때린 것이 아님");
    let both = [(11, 4), (38, 22)];
    assert_eq!(slay(true, &both, None), [], "화면 밖에서도 하나 쓰러짐");
    // 1단계 언월도와 2단계 언월도.
    let (first, second) = (GLAIVE, GLAIVE + 2);
    assert_eq!(slay(true, &[(11, 4)], Some(first)), []);
    assert_eq!(slay(true, &[(11, 4)], Some(second)), wrong);
    assert_eq!(slay(true, &[], Some(first)), wrong, "보상 없이 온 장비");
}
