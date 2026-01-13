use std::collections::HashMap;

use protocol::dir::{DOWN, LEFT, RIGHT};

use super::testing::{Client, Seen, Sim};
use super::*;
use crate::map::{MAP_SIZE, zone_at};

#[test]
fn joining_sends_welcome_then_everyone_nearby() {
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
    assert!(
        matches!(&msgs[1], ServerMsg::EnterPlayer { id, name, .. } if *id == a && name == "가")
    );
    assert_eq!(msgs.len(), 2);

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
    assert!(sim.world.departed.is_empty());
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
        assert_eq!(zone_at(pos), crate::Zone::Town);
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
    };
    let map = Map::load(&vec![0; MAP_SIZE * MAP_SIZE]).unwrap();
    let mut world = World::new(config, map);
    let guest = || CharacterSave::new_guest("가".into(), 0);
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

/// 무작위로 들어오고, 나가고, 걷고, 말하는 동안 모든 화면이 서버와 같은지 본다.
#[test]
fn every_screen_matches_the_server() {
    for seed in 0..4 {
        // 뒤의 두 번은 좁은 곳에 몰아 50명 제한에 걸리게 한다.
        let (people, area) = if seed < 2 { (120, 100) } else { (200, 24) };
        random_play(seed, people, area);
    }
}

/// 이때부터 아무도 새 요청을 보내지 않는다.
const QUIET_FROM: usize = 300;

fn random_play(seed: u64, people: usize, area: usize) {
    let mut rng = Rng::new(seed);
    let mut sim = Sim::new();
    for i in 0..60 {
        sim.wall(90 + (i * 7 % 80) as u8, 90 + (i * 13 % 80) as u8);
    }
    let mut datagram_clients: HashMap<u16, LossyClient> = HashMap::new();
    let mut seqs: HashMap<u16, u16> = HashMap::new();
    let mut ids: Vec<u16> = Vec::new();

    for round in 0..QUIET_FROM + 20 {
        // 마지막에는 요청을 멈춘다. 줄에 남은 세 걸음(9틱)과 다시 알리는 시간(5틱)이 지나면
        // 잃어버린 데이터그램이 있어도 위치가 맞아야 한다.
        let quiet = round >= QUIET_FROM;
        if !quiet {
            if ids.len() < people && rng.below(3) > 0 {
                let x = 128 - area / 2 + rng.below(area);
                let y = 128 - area / 2 + rng.below(area);
                let id = sim.join_at(&format!("p{round}"), x as u8, y as u8);
                datagram_clients.insert(id, LossyClient::default());
                seqs.insert(id, 0);
                ids.push(id);
            }
            if !ids.is_empty() && rng.below(6) == 0 {
                let id = ids.swap_remove(rng.below(ids.len()));
                datagram_clients.remove(&id);
                sim.leave(id);
            }
            for &id in &ids {
                if rng.below(3) == 0 {
                    let seq = seqs.get_mut(&id).unwrap();
                    *seq += 1;
                    sim.step(id, *seq, rng.below(4) as u8);
                }
                if rng.below(100) == 0 {
                    sim.say(id, "안녕");
                }
            }
        }

        sim.world.tick(|id, output| {
            if let Some(frame) = output.single_frame() {
                sim.clients.get_mut(&id).unwrap().receive_frame(&frame);
            }
            let lossy = datagram_clients.get_mut(&id).unwrap();
            lossy.receive(output, &mut rng);
        });

        for &id in &ids {
            let truth = truth(&sim.world, id);
            assert_eq!(sim.clients[&id].pos, sim.world.save(id).unwrap().pos);
            assert_eq!(
                screen(&sim.clients[&id]),
                truth,
                "seed {seed} round {round}"
            );

            let lossy = &datagram_clients[&id].client;
            if round >= QUIET_FROM + 15 {
                assert_eq!(screen(lossy), truth, "seed {seed} round {round}");
            } else {
                let ids = |s: &[(u16, Pos, u8)]| s.iter().map(|e| e.0).collect::<Vec<_>>();
                assert_eq!(ids(&screen(lossy)), ids(&truth));
            }
            check_view_rule(&sim.world, id);
        }
    }
}

fn screen(client: &Client) -> Vec<(u16, Pos, u8)> {
    let mut all: Vec<_> = client
        .others
        .iter()
        .map(|(&id, Seen { pos, dir, .. })| (id, *pos, *dir))
        .collect();
    all.sort_unstable_by_key(|e| e.0);
    all
}

/// 서버가 `id`에게 보여 주기로 한 사람들의 실제 위치.
fn truth(world: &World, id: u16) -> Vec<(u16, Pos, u8)> {
    let mut all: Vec<_> = world
        .views
        .visible(world.slot(id).unwrap())
        .iter()
        .map(|&slot| {
            let p = world.players[usize::from(slot)].as_ref().unwrap();
            (p.id, p.pos, p.dir)
        })
        .collect();
    all.sort_unstable_by_key(|e| e.0);
    all
}

/// 이번 틱에 다시 계산한 사람의 목록이 규칙과 맞는지, 구역 표를 쓰지 않고 확인한다.
fn check_view_rule(world: &World, id: u16) {
    let slot = world.slot(id).unwrap();
    if !(world.tick + u32::from(slot)).is_multiple_of(VIEW_PERIOD) {
        return;
    }
    let me = world.players[usize::from(slot)].as_ref().unwrap();
    let in_range = |other: &Player| {
        (other.pos.x / 16).abs_diff(me.pos.x / 16) <= 2
            && (other.pos.y / 16).abs_diff(me.pos.y / 16) <= 1
    };
    let visible = world.views.visible(slot);
    let (mut shown, mut hidden) = (Vec::new(), Vec::new());
    for (i, other) in world.players.iter().enumerate() {
        let Some(other) = other.as_ref().filter(|o| o.id != id) else {
            continue;
        };
        let distance = other.pos.distance(me.pos);
        if visible.contains(&(i as u16)) {
            assert!(in_range(other));
            shown.push(distance);
        } else if in_range(other) {
            hidden.push(distance);
        }
    }
    assert_eq!(shown.len(), VIEW_CAP.min(shown.len() + hidden.len()));
    if let (Some(farthest), Some(nearest)) = (shown.iter().max(), hidden.iter().min()) {
        assert!(farthest <= &(nearest + 2));
    }
}

/// 데이터그램의 20%를 잃어버리고, 나머지는 최대 3틱 늦게 뒤섞여 받는다.
#[derive(Default)]
struct LossyClient {
    client: Client,
    in_flight: Vec<Vec<u8>>,
}

impl LossyClient {
    fn receive(&mut self, output: Output<'_>, rng: &mut Rng) {
        if let Some(frame) = output.stream_frame() {
            self.client.receive_frame(&frame);
        }
        self.in_flight.extend(output.datagrams());
        let mut i = 0;
        while i < self.in_flight.len() {
            match rng.below(10) {
                0..2 => drop(self.in_flight.swap_remove(i)),
                2..7 => {
                    let datagram = self.in_flight.swap_remove(i);
                    self.client.receive_datagram(&datagram);
                }
                _ => i += 1,
            }
        }
    }
}
