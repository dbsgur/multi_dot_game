//! 참여하고 빠지는 것, 그에 따라 달라지는 체력과 점수.

use super::*;

const ACTIVE: u32 = 300;
const RESET: u32 = 900;
const WINDOW: u32 = 50;

/// 받은 `BossPoints`의 점수들.
fn scored(msgs: &[ServerMsg]) -> Vec<u8> {
    let points = msgs.iter().filter_map(|msg| match *msg {
        ServerMsg::BossPoints { points, need } => {
            assert_eq!(need, 6);
            Some(points)
        }
        _ => None,
    });
    points.collect()
}

fn health(sim: &Sim) -> (u32, u32) {
    (boss(sim).hp, boss(sim).max_hp)
}

fn help(sim: &mut Sim, by: u16, to: Option<u16>) {
    let by = slot_of(sim, by);
    let to = match to {
        Some(id) => Who::Player(slot_of(sim, id)),
        None => Who::Monster(sim.world.boss.slot),
    };
    sim.world.boss_helped(by, to);
}

/// 보스의 체력이 몇 명 몫인지로 참여 중인 30레벨의 수를 센다.
fn fighters(sim: &Sim) -> usize {
    let count = (0..4).find(|&count| boss(sim).max_hp == max_hp(&vec![30; count]));
    count.expect("모두 30레벨이다")
}

#[test]
fn a_newcomer_adds_health_before_the_first_blow_lands() {
    let mut sim = arena();
    let veteran = sim.join_as("가", KATANA, 30, 227, 236);
    let novice = sim.join_as("나", KATANA, 3, 229, 236);
    let alone = max_hp(&[30]);
    hit(&mut sim, veteran, 1035);
    assert_eq!(health(&sim), (alone - 1000, alone));
    hit(&mut sim, veteran, 1035);
    assert_eq!(health(&sim), (alone - 2000, alone));
    let both = max_hp(&[30, 3]);
    let kept = keep_ratio(alone - 2000, alone, both);
    hit(&mut sim, novice, 1);
    assert_eq!(health(&sim), (kept - 1, both));
}

#[test]
fn onlookers_and_far_away_helpers_do_not_make_it_tougher() {
    let mut sim = arena();
    let fighter = sim.join_as("가", KATANA, 30, EDGE.0, EDGE.1);
    let watcher = sim.join_as("나", KATANA, 30, 212, 236);
    let outside = sim.join_as("다", KATANA, 30, EDGE.0 - 1, EDGE.1);
    let in_town = sim.join_as("라", KATANA, 30, 128, 128);
    sim.advance_by(60);
    assert_eq!(fighters(&sim), 0, "서 있기만 한 것은 참여가 아니다");

    help(&mut sim, watcher, Some(fighter));
    assert_eq!(fighters(&sim), 0, "아직 아무도 싸우지 않는다");
    hit(&mut sim, fighter, 100);
    assert_eq!(fighters(&sim), 1);

    help(&mut sim, outside, Some(fighter));
    help(&mut sim, outside, None);
    help(&mut sim, in_town, Some(fighter));
    help(&mut sim, fighter, Some(fighter));
    help(&mut sim, watcher, Some(watcher));
    assert_eq!(fighters(&sim), 1);

    // 싸우던 사람이 20칸 밖으로 나가 있으면 그를 도와도 세지 않는다.
    put(&mut sim, fighter, EDGE.0 - 1, EDGE.1);
    help(&mut sim, watcher, Some(fighter));
    assert_eq!(fighters(&sim), 1);
    put(&mut sim, fighter, EDGE.0, EDGE.1);

    help(&mut sim, watcher, Some(fighter));
    assert_eq!(fighters(&sim), 2, "싸우는 사람을 도우면 참여한 것이다");
    put(&mut sim, outside, EDGE.0, EDGE.1);
    help(&mut sim, outside, None);
    assert_eq!(fighters(&sim), 3, "보스를 약하게 해도 참여한 것이다");
}

#[test]
fn being_struck_counts_as_fighting() {
    let mut sim = Sim::new();
    let id = sim.join_as("가", KATANA, 30, 222, 236);
    summon(&mut sim);
    sim.advance_by(19);
    assert_eq!(fighters(&sim), 0);
    assert_eq!(scored(&sim.tick(id)), [1]);
    assert_eq!(fighters(&sim), 1);
}

#[test]
fn the_share_of_health_left_is_kept_as_people_come_and_go() {
    let mut sim = arena();
    let ids: Vec<u16> = (0..3)
        .map(|i| sim.join_as(&format!("p{i}"), KATANA, 30, EDGE.0, EDGE.1))
        .collect();
    hit(&mut sim, ids[0], 1);
    let [one, two, three] = [1, 2, 3].map(|count| max_hp(&vec![30; count]));
    boss_mut(&mut sim).hp = one / 2;
    help(&mut sim, ids[1], None);
    assert_eq!(health(&sim), (two / 2, two));
    help(&mut sim, ids[2], None);
    assert_eq!(health(&sim), (three / 2, three));

    // 한 사람만 계속 싸우면 30초 뒤에 나머지의 몫이 빠진다.
    let since = sim.world.tick;
    for &id in &ids {
        put(&mut sim, id, 190, 236);
    }
    for _ in 0..ACTIVE + 10 {
        sim.world
            .boss
            .fighters
            .fought("p0".into(), (30, 100), sim.world.tick, 0, 6);
        sim.advance();
        let left = sim.world.tick - since;
        match left {
            0..ACTIVE => assert_eq!(health(&sim), (three / 2, three), "{left}"),
            _ if left >= ACTIVE + 10 => assert_eq!(health(&sim), (one / 2, one)),
            _ => {}
        }
    }
    assert_eq!(boss(&sim).hp_pct(), 50);
}

#[test]
fn health_never_rounds_down_to_nothing() {
    assert_eq!(keep_ratio(1, 46_000, 10_000), 1);
    assert_eq!(keep_ratio(5, 10, 5), 3, "2.5는 올린다");
    assert_eq!(keep_ratio(46_000, 46_000, 82_000), 82_000);
    assert_eq!(keep_ratio(36_010_000, 36_010_000, 36_046_000), 36_046_000);
}

#[test]
fn every_screen_learns_the_new_share_when_rounding_moves_it() {
    let mut sim = arena();
    let id = sim.join_as("가", KATANA, 30, EDGE.0, EDGE.1);
    let helper = sim.join_as("나", KATANA, 1, EDGE.0, EDGE.1);
    hit(&mut sim, id, 1);
    sim.advance_by(5);
    let target = boss(&sim).id;
    for hp in (2..46_000).step_by(1531) {
        boss_mut(&mut sim).hp = hp;
        boss_mut(&mut sim).max_hp = 46_000;
        hit(&mut sim, id, 1);
        sim.world.boss.fighters.drop_idle(u32::MAX);
        help(&mut sim, id, None);
        help(&mut sim, helper, None);
        sim.advance();
        let seen = sim.clients[&id].others[&target].hp_pct;
        assert_eq!(seen, boss(&sim).hp_pct(), "{hp}");
    }
}

#[test]
fn a_point_for_every_five_seconds_with_a_fight_in_it() {
    let mut sim = arena();
    let id = sim.join_as("가", KATANA, 30, EDGE.0, EDGE.1);
    sim.player(id).stats.def = 1000;
    let since = sim.world.boss.since.unwrap();
    let mut seen = Vec::new();
    // 내려치기에 맞지 않게 옮겨 두고, 싸울 때만 돌아온다.
    put(&mut sim, id, 190, 236);
    for _ in 0..12 * WINDOW {
        let elapsed = sim.world.tick - since;
        // 네 번째 구간은 쉰다.
        if elapsed % 7 == 3 && elapsed / WINDOW != 3 {
            put(&mut sim, id, EDGE.0, EDGE.1);
            hit(&mut sim, id, 1);
            put(&mut sim, id, 190, 236);
        }
        let points = scored(&sim.tick(id));
        seen.extend(points.into_iter().map(|points| (elapsed / WINDOW, points)));
    }
    assert_eq!(
        seen,
        [(0, 1), (1, 2), (2, 3), (4, 4), (5, 5), (6, 6)],
        "여섯 점까지만 세고, 바뀔 때만 알린다"
    );
}

#[test]
fn points_outlive_a_break_but_the_weight_returns_with_the_fighter() {
    let mut sim = arena();
    let steady = sim.join_as("가", KATANA, 30, 190, 236);
    let tourist = sim.join_as("나", KATANA, 20, EDGE.0, EDGE.1);
    sim.world
        .boss
        .fighters
        .fought("가".into(), (30, 100), 0, 0, 6);
    hit(&mut sim, tourist, 1);
    assert_eq!(boss(&sim).max_hp, max_hp(&[30, 20]));
    put(&mut sim, tourist, 190, 236);
    for _ in 0..ACTIVE + 10 {
        let now = sim.world.tick;
        sim.world
            .boss
            .fighters
            .fought("가".into(), (30, 100), now, 0, 6);
        sim.advance();
    }
    assert_eq!(boss(&sim).max_hp, max_hp(&[30]));
    assert_eq!(sim.world.boss.fighters.points("나"), Some(1));

    // 그사이 오른 레벨로 다시 참여한다.
    sim.player(tourist).level = 25;
    put(&mut sim, tourist, EDGE.0, EDGE.1);
    hit(&mut sim, tourist, 1);
    assert_eq!(boss(&sim).max_hp, max_hp(&[30, 25]));
    assert_eq!(scored(&sim.tick(tourist)), [2]);
    assert!(scored(sim.last(steady)).is_empty());
}

#[test]
fn leveling_up_in_the_middle_changes_nothing() {
    let mut sim = arena();
    let id = sim.join_as("가", KATANA, 10, EDGE.0, EDGE.1);
    hit(&mut sim, id, 1);
    sim.player(id).level = 30;
    hit(&mut sim, id, 1);
    assert_eq!(boss(&sim).max_hp, max_hp(&[10]));
}

#[test]
fn a_fallen_party_can_come_back_and_go_on() {
    let mut sim = arena();
    let party = ["가", "나"].map(|name| sim.join_as(name, KATANA, 30, EDGE.0, EDGE.1));
    for _ in 0..2 {
        for id in party {
            hit(&mut sim, id, 5035);
        }
        sim.advance_by(WINDOW);
    }
    assert_eq!(boss(&sim).max_hp, max_hp(&[30, 30]));
    let pct = boss(&sim).hp_pct();
    assert!(pct < 80);
    let by = sim.world.boss.slot;
    for id in party {
        let slot = slot_of(&sim, id);
        sim.world.hurt_player(by, slot, u16::MAX);
    }
    assert_eq!(scored(&sim.tick(party[0])), [3]);

    // 부활해서 걸어오면 두 사람 몫의 체력 짐은 이미 빠져 있다.
    sim.advance_by(649);
    assert_eq!(boss(&sim).max_hp, max_hp(&[]));
    assert_eq!(boss(&sim).hp_pct(), pct);
    for id in party {
        put(&mut sim, id, EDGE.0, EDGE.1);
        hit(&mut sim, id, 1);
        assert_eq!(scored(&sim.tick(id)), [4]);
        assert!(notices(sim.last(id), channel::SYSTEM).is_empty());
    }
    assert_eq!(boss(&sim).max_hp, max_hp(&[30, 30]));
    assert_eq!(boss(&sim).hp_pct(), pct);
}

#[test]
fn starts_over_when_nobody_fights_for_ninety_seconds() {
    let mut sim = arena();
    let id = sim.join_as("가", KATANA, 30, EDGE.0, EDGE.1);
    let watcher = sim.join_as("나", KATANA, 30, 246, 236);
    hit(&mut sim, id, 5035);
    let target = boss(&sim).id;
    assert_eq!(scored(&sim.tick(id)), [1]);
    put(&mut sim, id, 190, 236);
    let mut reset_at = None;
    let since = sim.world.tick;
    for _ in 0..RESET + 10 {
        let msgs = sim.tick(id);
        let told = notices(&msgs, channel::SYSTEM);
        assert!(notices(sim.last(watcher), channel::SYSTEM).is_empty());
        if told.is_empty() {
            assert!(scored(&msgs).is_empty());
        } else {
            assert_eq!(
                told,
                ["싸우는 사람이 없어 잿빛 이무기가 기운을 되찾았습니다"]
            );
            assert_eq!(scored(&msgs), [0]);
            assert_eq!(reset_at, None);
            reset_at = Some(sim.world.tick - since);
            let healed = hits(sim.last(watcher)).last().copied().unwrap();
            assert_eq!((healed.0, healed.1), (target, target));
            assert_eq!((healed.3, healed.4), (hit_kind::HEAL, 100));
        }
    }
    let reset_at = reset_at.expect("점수가 사라진 것을 알린다");
    assert!((RESET - 2..RESET + 10).contains(&reset_at), "{reset_at}");
    assert_eq!(health(&sim), (10_000, 10_000));
    assert!(boss(&sim).damage.is_empty());
    assert_eq!(sim.world.boss.fighters.points("가"), None);

    // 아무 일도 없으면 되돌릴 것도, 알릴 것도 없다.
    for _ in 0..50 {
        let msgs = sim.tick(watcher);
        assert!(hits(&msgs).is_empty() && scored(&msgs).is_empty());
    }
}

#[test]
fn starts_over_even_when_the_only_fighter_has_withdrawn() {
    let mut sim = arena();
    let id = sim.join_as("가", KATANA, 30, EDGE.0, EDGE.1);
    hit(&mut sim, id, 5035);
    let (hurt, max) = health(&sim);
    assert!(hurt < max);
    let since = sim.world.tick;
    sim.leave(id);
    sim.world.forget_withdrawn("가");
    let heir = sim.join_as("가", KATANA, 1, 190, 236);
    sim.advance_by(ACTIVE - 10);
    assert_eq!(health(&sim), (hurt, max), "체력 짐은 30초 뒤에 빠진다");
    let mut reset_at = None;
    while reset_at.is_none() {
        let msgs = sim.tick(heir);
        let told = notices(&msgs, channel::SYSTEM);
        assert!(
            told.is_empty() && scored(&msgs).is_empty(),
            "잃은 것이 없다"
        );
        let (hp, max_hp) = health(&sim);
        reset_at = (hp == max_hp).then_some(sim.world.tick - since);
    }
    let reset_at = reset_at.unwrap();
    assert!((RESET..RESET + 10).contains(&reset_at), "{reset_at}");
    assert_eq!(health(&sim), (10_000, 10_000));

    // 새 사람이 싸우면 처음부터 센다.
    put(&mut sim, heir, EDGE.0, EDGE.1);
    hit(&mut sim, heir, 1);
    assert_eq!(boss(&sim).max_hp, max_hp(&[1]));
    assert_eq!(scored(&sim.tick(heir)), [1]);
}

#[test]
fn dying_or_reconnecting_keeps_the_points() {
    let mut sim = arena();
    let id = sim.join_as("Gildong", KATANA, 30, EDGE.0, EDGE.1);
    hit(&mut sim, id, 1);
    sim.advance_by(WINDOW);
    hit(&mut sim, id, 1);
    let (slot, by) = (slot_of(&sim, id), sim.world.boss.slot);
    sim.world.hurt_player(by, slot, u16::MAX);
    assert_eq!(scored(&sim.tick(id)), [2]);
    assert!(sim.player(id).is_dead());
    sim.advance_by(40);
    assert_eq!(fighters(&sim), 1);
    assert_eq!(sim.world.boss.fighters.points("gildong"), Some(2));

    let save = sim.leave(id);
    sim.advance_by(10);
    assert_eq!(fighters(&sim), 1, "나가 있는 동안에도 30초는 참여 중이다");
    let id = sim.join(save);
    let msgs = sim.tick(id);
    assert_eq!(scored(&msgs), [2], "돌아오면 점수를 알려 준다");
    put(&mut sim, id, EDGE.0, EDGE.1);
    hit(&mut sim, id, 1);
    assert_eq!(fighters(&sim), 1, "두 사람으로 세지 않는다");
    assert_eq!(scored(&sim.tick(id)), [3]);

    let other = sim.join_as("Other", KATANA, 30, EDGE.0, EDGE.1);
    assert!(scored(&sim.tick(other)).is_empty());
}
