//! 체력, 마력, 경험치.

use super::*;

const WRONG: [Violation; 1] = [Violation::UnexplainedVitals];

fn hurt(amount: u32) -> ServerMsg {
    hit(8, ME, amount, NORMAL, 50)
}

#[test]
fn health_falls_by_exactly_the_damage_shown() {
    assert_eq!(judge(&[hurt(10)], |t| t.hp = 41), []);
    assert_eq!(judge(&[hurt(10)], |t| t.hp = 40), WRONG);
    assert_eq!(judge(&[hurt(10)], |t| t.hp = 42), WRONG);
    assert_eq!(judge(&[], |t| t.hp = 52), WRONG, "맞자마자 회복");
    let mut me = Me::fighting();
    me.next(1, &[hurt(10)]);
    assert_eq!(me.kinds(), [Violation::MissingStats]);
}

#[test]
fn health_comes_back_only_after_a_calm_moment_or_faster_in_town() {
    let mut me = Me::fighting();
    me.then(50, &[], |t| t.hp = 52);
    me.then(10, &[hit(ME, ME, 1, HEAL, 86)], |t| t.hp = 53);
    assert_eq!(me.kinds(), []);
    me.then(10, &[], |t| t.hp = 56);
    assert_eq!(me.kinds(), WRONG, "1초에 2%까지");

    let mut weak = Truth::new(1);
    weak.hp = 30;
    let mut me = Me::at(TOWN, weak);
    me.then(1, &[], |t| t.hp = 36);
    assert_eq!(me.kinds(), []);
    me.then(1, &[], |t| t.hp = 44);
    assert_eq!(me.kinds(), WRONG);
}

#[test]
fn a_blow_after_a_calm_moment_comes_after_the_recovery() {
    let mut me = Me::fighting();
    me.then(60, &[hurt(9)], |t| t.hp = 43);
    assert_eq!(me.kinds(), []);
}

#[test]
fn a_skill_costs_its_mana() {
    assert_eq!(judge(&accepted(1), |t| t.mp = 29), []);
    assert_eq!(judge(&accepted(1), |t| t.mp = 30), WRONG);
    assert_eq!(judge(&accepted(1), |t| t.mp = 28), WRONG);
    assert_eq!(judge(&accepted(1), |_| {}), WRONG);
    assert_eq!(judge(&[], |t| t.mp = 29), WRONG);
}

#[test]
fn a_potion_fills_two_fifths_and_is_used_up() {
    let drink = |change: fn(&mut Truth)| {
        let mut truth = Truth::new(1);
        (truth.hp, truth.potions) = (20, [2, 0]);
        let mut me = Me::at(FIELD, truth);
        let ms = RULES.shop.potion.cooldown_ms;
        let drank = ServerMsg::Cooldown {
            skill: HP_POTION,
            ms,
        };
        me.then(1, &[drank, hit(ME, ME, 24, HEAL, 72)], change);
        me.kinds()
    };
    assert_eq!(drink(|t| (t.hp, t.potions[0]) = (44, 1)), []);
    assert_eq!(drink(|t| t.hp = 44), [Violation::WrongPurse]);
    assert_eq!(drink(|t| (t.hp, t.potions[0]) = (30, 1)), WRONG);
}

#[test]
fn progress_follows_rewards() {
    let up = |level| ServerMsg::LevelUp { id: ME, level };
    let grown = |t: &mut Truth| {
        *t = Truth {
            exp: 1,
            gold: 3,
            ..Truth::new(2)
        }
    };
    let earned = |t: &mut Truth| (t.exp, t.gold) = (15, 2);
    assert_eq!(judge(&[reward(5, 2)], earned), []);
    assert_eq!(judge(&[reward(11, 3), up(2)], grown), []);
    // 레벨이 오르고 나서 맞을 수도 있다.
    let mut after = Me::fighting();
    after.then(1, &[hurt(9), reward(11, 3), up(2)], |t| {
        grown(t);
        t.hp -= 9;
    });
    assert_eq!(after.kinds(), []);

    let lost = [Violation::LostProgress];
    assert_eq!(judge(&[], |t| t.exp = 9), lost);
    let less = |t: &mut Truth| (t.exp, t.gold) = (14, 2);
    assert_eq!(judge(&[reward(5, 2)], less), lost);
    assert!(
        judge(&[reward(11, 3)], grown).contains(&lost[0]),
        "LevelUp이 없음"
    );
    assert!(judge(&[], |t| *t = Truth::new(2)).contains(&lost[0]));
}

#[test]
fn rewards_are_at_most_those_of_a_monster_five_levels_above() {
    let paid = |exp, gold| {
        let mut me = Me::at(FIELD, Truth::new(3));
        me.then(1, &[reward(exp, gold)], |t| (t.exp, t.gold) = (exp, gold));
        me.kinds()
    };
    // 8레벨 몬스터는 29, 12레벨이어도 8레벨로 쳐준다.
    assert_eq!(paid(29, 16), []);
    assert_eq!(paid(41, 12), [Violation::BadReward]);
    assert_eq!(paid(29, 17), [Violation::BadReward]);
}

#[test]
fn only_the_highest_level_may_find_gear_without_a_reward() {
    // 경험치는 적어도 1을 주므로 29레벨까지는 `Reward`가 꼭 온다. 30레벨은 몫이 아주 작으면
    // 골드도 0으로 반올림되어 오지 않지만, 장비는 몫만큼의 확률로 따로 뽑는다.
    let found = |level| {
        let mut me = Me::at(FIELD, Truth::new(level));
        me.truth.items.push(ItemStack {
            uid: 2,
            item: 5,
            plus: 0,
            slot: slot::BAG,
        });
        let loot = ServerMsg::Loot { uid: 2, item: 5 };
        me.next(1, &[me.truth.list(), loot]);
        me.kinds()
    };
    assert_eq!(found(30), []);
    assert_eq!(found(29), [Violation::BadReward]);
}

#[test]
fn dying_costs_a_twentieth_of_the_level_and_revival_fills_everything() {
    let me = || {
        let mut truth = Truth::new(3);
        truth.exp = 100;
        Me::at(FIELD, truth)
    };
    let die = |me: &mut Me, amount, exp| {
        me.then(1, &[hurt(amount), death(ME)], |t| (t.hp, t.exp) = (0, exp));
    };
    let full = Truth::new(3).hp;
    let revive = |me: &mut Me, at, hp| me.then(30, &[teleport(ME, at)], |t| t.hp = hp);

    let mut fine = me();
    die(&mut fine, 99, 95);
    assert!(fine.own.is_dead());
    revive(&mut fine, TOWN, full);
    assert!(!fine.own.is_dead());
    assert_eq!(fine.kinds(), []);

    for exp in [100, 90] {
        let mut unfair = me();
        die(&mut unfair, 99, exp);
        assert_eq!(unfair.kinds(), [Violation::LostProgress], "{exp}");
    }
    let mut weak = me();
    die(&mut weak, 99, 95);
    revive(&mut weak, TOWN, full / 2);
    assert_eq!(weak.kinds(), WRONG);

    let mut early = me();
    die(&mut early, 9, 95);
    assert_eq!(early.kinds(), WRONG, "체력이 남아 있었다");

    // 마을 밖과 마을의 구석.
    for at in [FIELD, (110, 110)] {
        let mut stranded = me();
        die(&mut stranded, 99, 95);
        revive(&mut stranded, at, full);
        assert_eq!(stranded.kinds(), [Violation::BadLeap], "{at:?}");
    }
}

#[test]
fn i_wake_at_the_home_of_the_land_i_fell_in() {
    let wake = |fell: Pos, at, zones| {
        let truth = Truth::new(3);
        let full = truth.hp;
        let mut me = Me::at(fell, truth);
        me.then(1, &[hurt(99), death(ME)], |t| t.hp = 0);
        // 깨어난 곳도 가 본 곳이 된다.
        let visited = ServerMsg::Visited { zones };
        let told = [visited, teleport(ME, at)];
        let told = &told[usize::from(zones == 1)..];
        me.then(30, told, |t| t.hp = full);
        me.kinds()
    };
    assert_eq!(wake((310, 0), (340, 115), 0b11), [], "동쪽");
    assert_eq!(wake((123, -300), (123, -76), 0b1001), [], "북쪽 우주");
    assert_eq!(wake((310, 0), TOWN, 1), [Violation::BadLeap]);
    let edge = wake((123, -300), (123, -59), 0b1001);
    assert_eq!(edge, [Violation::BadLeap], "아홉 칸");
}

#[test]
fn nobody_carries_me_away_while_i_live() {
    let mut me = Me::at(FIELD, Truth::new(1));
    me.next(1, &[teleport(ME, TOWN)]);
    assert_eq!(me.kinds(), [Violation::BadLeap]);
}

/// 나무 염주. 이것을 든 3레벨은 마력 54, 4레벨은 59다.
const BEADS: u8 = 49;

/// `weapon`을 든 3레벨이 몬스터를 잡아 레벨이 오르고 마력이 `mp`에서 `left`가 됐다.
/// `fallen`은 잡기 몇 틱 앞에 쓰러졌는지다. 0이면 같은 틱이고, 살아 있으면 `None`.
fn leveled(weapon: u8, mp: u16, fallen: Option<u32>, left: u16) -> Vec<Violation> {
    let level = |level| {
        let mut truth = Truth::new(level);
        truth.items[0].item = weapon;
        truth.hp = truth.ability().max_hp;
        truth
    };
    let (before, after) = (level(3), level(4));
    let mut me = Me::at(
        FIELD,
        Truth {
            mp,
            exp: 179,
            ..before
        },
    );
    let paid = [reward(29, 8), ServerMsg::LevelUp { id: ME, level: 4 }];
    let fall = [hurt(999), death(ME)];
    let msgs = match fallen {
        None => paid.to_vec(),
        Some(0) => [fall, paid].concat(),
        Some(_) => {
            me.then(1, &fall, |t| (t.hp, t.exp) = (0, 171));
            paid.to_vec()
        }
    };
    let (hp, exp) = match fallen {
        None => (after.hp, 28),
        Some(_) => (0, 20),
    };
    me.then(fallen.unwrap_or(1).max(1), &msgs, |t| {
        *t = Truth {
            hp,
            exp,
            mp: left,
            gold: 8,
            ..after
        }
    });
    me.kinds()
}

#[test]
fn a_level_fills_the_mana_of_the_living() {
    assert_eq!(leveled(GLAIVE, 0, None, 46), []);
    assert_eq!(leveled(GLAIVE, 0, None, 0), WRONG);
    assert_eq!(leveled(BEADS, 27, None, 27), WRONG);
}

#[test]
fn the_dead_wait_for_revival_to_be_filled() {
    assert_eq!(leveled(GLAIVE, 0, Some(5), 0), []);
    assert_eq!(leveled(BEADS, 27, Some(5), 27), []);
    assert_eq!(leveled(BEADS, 27, Some(5), 59), WRONG);
    // 쓰러지는 틱에 올랐으면 무엇이 먼저였는지 모른다.
    assert_eq!(leveled(BEADS, 27, Some(0), 27), []);
    assert_eq!(leveled(BEADS, 27, Some(0), 59), []);
    assert_eq!(leveled(BEADS, 27, Some(0), 40), WRONG);
}

#[test]
fn the_dead_neither_walk_nor_get_hurt() {
    let mut me = Me::fighting();
    me.then(1, &[hurt(99), death(ME)], |t| t.hp = 0);
    let step = |ok| ServerMsg::StepAck {
        seq: 1,
        x: 91,
        y: 128,
        ok,
    };
    me.next(1, &[step(false)]);
    assert_eq!(me.kinds(), []);
    me.next(1, &[step(true)]);
    me.next(1, &[hurt(5)]);
    me.next(1, &[death(ME)]);
    let wrong = [
        Violation::HeldMove,
        Violation::BadHit,
        Violation::UnknownDeath,
    ];
    assert_eq!(me.kinds(), wrong);
}

#[test]
fn nobody_is_hurt_in_town() {
    let mut me = Me::at(TOWN, Truth::new(1));
    me.then(1, &[hurt(5)], |t| t.hp -= 5);
    assert_eq!(me.kinds(), [Violation::BadHit]);
}

#[test]
fn a_blessing_heals_every_second_until_it_ends() {
    let mut me = Me::fighting();
    // 염주의 스킬 67은 6초 동안 1초마다 3%.
    let bless = [skill_fx(5, 67), put(5, ME, status::REGEN, 3, 6000)];
    me.view.reliable(
        me.tick,
        &[crate::check::testing::enter(5)],
        &mut Findings::default(),
    );
    me.next(1, &bless);
    me.then(10, &[hit(5, ME, 1, HEAL, 85)], |t| t.hp += 1);
    assert_eq!(me.kinds(), []);
    me.then(10, &[], |t| t.hp += 3);
    assert_eq!(me.kinds(), WRONG);
}

#[test]
fn mana_comes_from_a_skill_seen_or_from_someone_hidden_in_a_crowd() {
    let filled = |people: std::ops::Range<u16>, cast: bool| {
        let mut truth = Truth::new(1);
        truth.mp = 10;
        let mut me = Me::at(FIELD, truth);
        me.next(
            1,
            &people.map(crate::check::testing::enter).collect::<Vec<_>>(),
        );
        let msgs = cast.then(|| skill_fx(100, 62));
        me.then(1, msgs.as_slice(), |t| t.mp += 5);
        me.kinds()
    };
    assert_eq!(filled(100..101, true), []);
    assert_eq!(filled(100..150, false), []);
    assert_eq!(filled(100..101, false), WRONG);
}
