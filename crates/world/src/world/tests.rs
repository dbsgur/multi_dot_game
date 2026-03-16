mod fuzz;
mod ledger;
mod screens;

use protocol::dir::{DOWN, LEFT, RIGHT};
use protocol::slot;

use super::testing::Sim;
use super::*;
use crate::map::MAP_SIZE;
use crate::player::{CharacterSave, WEAPON_KINDS};
use crate::zone::zone_at;

#[test]
fn joining_sends_what_is_mine_then_everyone_nearby() {
    let mut sim = Sim::new();
    let a = sim.join_at("가", 100, 100);
    let b = sim.join_at("나", 105, 100);
    let msgs = sim.tick(b);
    let ServerMsg::Welcome {
        self_id,
        x,
        y,
        guest,
        ref name,
        map_hash,
        ..
    } = msgs[0]
    else {
        panic!("{msgs:?}");
    };
    assert_eq!(
        (self_id, x, y, guest, name.as_str()),
        (b, 105, 100, true, "나")
    );
    assert_eq!(map_hash, sim.world.map.hash());
    assert!(matches!(msgs[1], ServerMsg::Stats { level: 1, .. }));
    // 1~6번은 `Stats`, `Inventory`, `Focus`, `Boons`, `Blocked`, `Boss`.
    assert!(
        matches!(&msgs[7], ServerMsg::EnterPlayer { id, name, weapon: 7, .. } if *id == a && name == "가"),
        "{msgs:?}"
    );
    assert_eq!(msgs.len(), 8);

    for _ in 0..VIEW_PERIOD {
        sim.advance();
    }
    assert_eq!(sim.sees(a), [b], "먼저 있던 사람에게는 5틱 안에 보인다");
}

#[test]
fn someone_walking_the_moment_i_join_is_shown_where_they_went() {
    let mut sim = Sim::new();
    let walker = sim.join_at("가", 100, 100);
    sim.tick(walker);
    let me = sim.join_at("나", 105, 100);
    sim.step(walker, 1, RIGHT);
    sim.advance();
    let seen = &sim.clients[&me].others[&walker];
    assert_eq!((seen.pos, seen.dir), (Pos::new(101, 100), RIGHT));
}

#[test]
fn rejoining_does_not_reset_the_limits() {
    let mut sim = Sim::new();
    let mut id = sim.join_at("가", 100, 100);
    let rejoin = |sim: &mut Sim, id: &mut u16| {
        let pos = sim.leave(*id).pos.unwrap();
        *id = sim.join_at("가", pos.x, pos.y);
        sim.tick(*id);
    };

    let mut said = 0;
    for _ in 0..4 {
        for _ in 0..3 {
            sim.say(id, "안녕");
        }
        let msgs = sim.tick(id);
        said += msgs
            .iter()
            .filter(|m| matches!(m, ServerMsg::Chat { .. }))
            .count();
        rejoin(&mut sim, &mut id);
    }
    assert_eq!(said, 5);

    let start = sim.world.save(id).unwrap().pos.unwrap().x;
    for _ in 0..30 {
        for seq in 1..=3 {
            sim.step(id, seq, RIGHT);
        }
        sim.tick(id);
        rejoin(&mut sim, &mut id);
    }
    let walked = sim.world.save(id).unwrap().pos.unwrap().x - start;
    assert!(walked <= 60 / 3 + 1, "60틱에 {walked}칸");

    // 기억해 둔 것은 시간이 지나면 지운다.
    sim.leave(id);
    for _ in 0..2 * REMEMBER_TICKS {
        sim.advance();
    }
    assert!(sim.world.names.remembers_nobody());
}

#[test]
fn newcomers_start_in_town_and_bad_positions_are_corrected() {
    let mut sim = Sim::new();
    sim.wall(200, 200);
    let fresh = CharacterSave::new_guest("가".into(), 1);
    let stuck = CharacterSave {
        pos: Some(Pos::new(200, 200)),
        ..fresh.clone()
    };
    for save in [fresh, stuck] {
        let id = sim.world.join(save).unwrap();
        let pos = sim.world.leave(id).unwrap().pos.unwrap();
        assert!(zone_at(pos).is_safe());
    }
}

#[test]
fn leaving_returns_the_state_to_save_and_is_seen_at_once() {
    let mut sim = Sim::new();
    let a = sim.join_at("가", 100, 100);
    let b = sim.join_at("나", 105, 100);
    for _ in 0..5 {
        sim.advance();
    }
    sim.step(a, 1, LEFT);
    sim.advance();

    let save = sim.leave(a);
    assert_eq!(save.name, "가");
    assert_eq!((save.pos, save.dir), (Some(Pos::new(99, 100)), LEFT));
    assert_eq!(sim.tick(b), [ServerMsg::Leave { ids: vec![a] }]);
    assert_eq!(sim.world.online(), 1);
    assert!(sim.world.leave(a).is_none());
    sim.world.handle(a, ClientMsg::Step { seq: 1, dir: LEFT });

    let again = sim.world.join(save).unwrap();
    assert_ne!(again, a, "방금 나간 번호를 바로 다시 쓰지 않는다");
}

#[test]
fn a_full_world_refuses_until_someone_leaves() {
    let config = Config {
        max_players: 2,
        seed: 1,
        boss_first_ticks: None,
    };
    let map = Map::load(&vec![0; MAP_SIZE * MAP_SIZE]).unwrap();
    let mut world = World::new(config, map);
    let guest = || CharacterSave::new_guest("가".into(), 2);
    let first = world.join(guest()).unwrap();
    world.join(guest()).unwrap();
    assert_eq!(world.join(guest()), None);
    world.leave(first).unwrap();
    assert!(world.join(guest()).is_some());
}

#[test]
fn people_appear_and_disappear_for_both_sides() {
    let mut sim = Sim::new();
    let still = sim.join_at("가", 128, 100);
    // 구역 (8, 6)에서 오른쪽으로 두 구역까지 보인다. 176부터는 안 보인다.
    let walker = sim.join_at("나", 170, 100);
    let mut seq = 0;
    let mut walk = |sim: &mut Sim, dir: u8| {
        for _ in 0..10 {
            seq += 1;
            sim.step(walker, seq, dir);
            for _ in 0..3 {
                sim.advance();
            }
        }
        for _ in 0..VIEW_PERIOD {
            sim.advance();
        }
    };
    walk(&mut sim, DOWN);
    assert_eq!(
        (sim.sees(still), sim.sees(walker)),
        (vec![walker], vec![still])
    );
    walk(&mut sim, RIGHT);
    assert_eq!((sim.sees(still), sim.sees(walker)), (vec![], vec![]));
    walk(&mut sim, LEFT);
    assert_eq!(
        (sim.sees(still), sim.sees(walker)),
        (vec![walker], vec![still])
    );
}

#[test]
fn a_crowd_is_capped_and_does_not_flicker() {
    let mut sim = Sim::new();
    let ids: Vec<u16> = (0..200)
        .map(|i| sim.join_at(&format!("p{i}"), 120 + i % 15, 120 + i / 15))
        .collect();
    for _ in 0..VIEW_PERIOD {
        sim.advance();
    }
    for &id in &ids {
        assert_eq!(sim.clients[&id].others.len(), VIEW_CAP);
    }
    for _ in 0..50 {
        sim.advance();
        for &id in &ids {
            assert!(sim.last(id).is_empty(), "가만히 있으면 보낼 것이 없다");
        }
    }
}
