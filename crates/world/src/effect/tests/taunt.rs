use protocol::dir::{LEFT, RIGHT};

use super::*;
use crate::monster::LEASH;

/// 큰 방패의 도발. 주변 네 칸, 6초.
const TAUNT: u8 = 26;
const SHOUT: u8 = 35;
const SWORD_SHIELD: u8 = 5;

/// 몬스터를 때려 `dealt`만큼 준 것으로 한다.
fn angered(sim: &mut Sim, id: u16, dealt: u32) {
    sim.world.provoke(0, id);
    sim.world.monsters.all[0].blame(id, dealt);
}

/// 몬스터 0이 다음에 때리는 사람.
fn next_victim(sim: &mut Sim, watcher: u16) -> u16 {
    let src = sim.monster(0).id;
    for _ in 0..60 {
        let msgs = sim.tick(watcher);
        if let Some(hit) = hits(&msgs).iter().find(|hit| hit.0 == src) {
            return hit.1;
        }
    }
    panic!("아무도 때리지 않는다");
}

#[test]
fn a_taunted_monster_leaves_its_prey_until_the_taunt_ends() {
    let mut sim = Sim::with_monsters(&[(FOX, 21, 20)]);
    let dealer = sim.join(veteran("가", KATANA, 0, 20, 20));
    let tank = sim.join(veteran("나", GREAT_SHIELD, 0, 23, 20));
    sim.advance_by(2);
    angered(&mut sim, dealer, 200);
    assert_eq!(next_victim(&mut sim, dealer), dealer);
    sim.cast(tank, TAUNT, 0);
    let target = sim.monster(0).id;
    assert_eq!(told(&sim, dealer), [(target, status::TAUNT, 0, 6000, tank)]);
    assert_eq!(next_victim(&mut sim, dealer), tank);
    sim.advance_by(60);
    sim.player(dealer).fill();
    assert_eq!(next_victim(&mut sim, dealer), dealer, "끝나면 돌아간다");
}

#[test]
fn the_last_one_to_taunt_is_chased() {
    let (mut sim, first, _) = duel(FOX, GREAT_SHIELD, 0);
    let second = sim.join(veteran("나", SWORD_SHIELD, 0, 22, 20));
    sim.advance_by(2);
    let slot = |sim: &Sim, id| sim.world.slot(id);
    for (by, skill) in [(first, TAUNT), (second, SHOUT), (first, TAUNT)] {
        sim.cast(by, skill, 0);
        assert_eq!(sim.world.pick_target(0), slot(&sim, by));
    }
    // 도발한 사람이 쓰러지면 다른 사람을 노린다.
    sim.player(first).revive_at = Some(u32::MAX);
    sim.world.monsters.all[0].blame(second, 1);
    assert_eq!(sim.world.pick_target(0), slot(&sim, second));
}

#[test]
fn a_taunt_wakes_peaceful_monsters_too() {
    let mut sim = Sim::with_monsters(&[(RABBIT, 94, 90), (RABBIT, 95, 90)]);
    let id = sim.join(veteran("가", GREAT_SHIELD, 0, 90, 90));
    sim.advance_by(2);
    sim.cast(id, TAUNT, 0);
    assert_eq!(sim.monster(0).mood, Mood::Chase);
    assert_eq!(sim.monster(1).mood, Mood::Idle, "네 칸 밖");
    assert_eq!(next_victim(&mut sim, id), id);
}

#[test]
fn taunts_from_the_town_are_not_heard() {
    let mut sim = Sim::with_monsters(&[(RABBIT, 103, 120)]);
    sim.world.monsters.all[0].move_at = u32::MAX;
    let id = sim.join(veteran("가", GREAT_SHIELD, 0, 104, 120));
    sim.advance_by(2);
    sim.cast(id, TAUNT, 0);
    assert!(told(&sim, id).is_empty());
    assert_eq!(sim.monster(0).mood, Mood::Idle);
}

#[test]
fn a_taunt_cannot_drag_someone_elses_prey_back_home() {
    let home = Pos::new(20, 20);
    let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
    let dealer = sim.join(veteran("가", KATANA, 0, 22, 21));
    let thief = sim.join(veteran("나", GREAT_SHIELD, 0, 23, 20));
    sim.advance_by(2);
    for id in [dealer, thief] {
        sim.player(id).stats.def = 1000;
    }
    angered(&mut sim, dealer, 200);
    sim.world.monsters.all[0].hp = 100;
    // 도발을 이어 가며 끝까지 끌고 간다.
    let mut freed = false;
    for seq in 0..120 {
        sim.step(thief, seq, RIGHT);
        if seq % 30 == 0 && sim.monster(0).pos.distance(sim.player(thief).pos) <= 4 {
            sim.cast(thief, TAUNT, 0);
        } else {
            sim.advance();
        }
        let monster = sim.monster(0);
        assert!(monster.pos.distance(home) <= LEASH, "도발로는 넘지 않는다");
        assert_eq!((monster.mood, monster.hp), (Mood::Chase, 100));
        let ended = (monster.id, status::TAUNT, 0, 0, 0);
        freed |= told(&sim, dealer).contains(&ended);
    }
    assert!(freed);
    assert_eq!(
        next_victim(&mut sim, dealer),
        dealer,
        "원래 상대에게 돌아온다"
    );
}

#[test]
fn dragging_your_own_prey_away_still_ends_the_chase() {
    let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
    let id = sim.join(veteran("가", GREAT_SHIELD, 0, 22, 20));
    sim.advance_by(2);
    sim.player(id).stats.def = 1000;
    sim.cast(id, TAUNT, 0);
    let mut seen = Vec::new();
    for seq in 0..200 {
        sim.step(id, seq, RIGHT);
        sim.advance();
        seen.extend(told(&sim, id));
        if sim.monster(0).mood == Mood::Return {
            assert!(sim.monster(0).statuses.taunter().is_none());
            let target = sim.monster(0).id;
            assert_eq!(seen, [(target, status::TAUNT, 0, 0, 0)], "한 번만 알린다");
            return;
        }
    }
    panic!("끝까지 쫓아온다");
}

#[test]
fn a_taunt_from_across_the_water_does_not_reset_the_fight() {
    let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
    for y in 0..60 {
        sim.wall(22, y);
    }
    let dealer = sim.join(veteran("가", KATANA, 0, 19, 20));
    let far = sim.join(veteran("나", GREAT_SHIELD, 0, 24, 20));
    sim.advance_by(2);
    sim.player(dealer).stats.def = 1000;
    angered(&mut sim, dealer, 200);
    sim.world.monsters.all[0].hp = 100;
    sim.cast(far, TAUNT, 0);
    for _ in 0..40 {
        sim.advance();
        assert_eq!((sim.monster(0).mood, sim.monster(0).hp), (Mood::Chase, 100));
    }
    assert!(sim.monster(0).statuses.taunter().is_none());
    assert_eq!(next_victim(&mut sim, dealer), dealer);
}

#[test]
fn a_monster_that_gives_up_forgets_every_effect() {
    let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
    let id = sim.join(veteran("가", STAFF, 2, 24, 20));
    sim.advance_by(2);
    sim.player(id).stats.def = 1000;
    let target = sim.monster(0).id;
    sim.cast(id, SEA_OF_FIRE, target);
    sim.world.give_up(0);
    sim.advance();
    assert!(told(&sim, id).contains(&(target, status::BURN, 0, 0, 0)));
    for seq in 0..40 {
        sim.step(id, seq, LEFT);
        assert!(hits(&sim.tick(id)).is_empty(), "돌아가는 동안 타지 않는다");
    }
}
