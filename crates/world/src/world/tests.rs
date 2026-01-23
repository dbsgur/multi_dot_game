use std::collections::HashMap;

use protocol::dir::{DOWN, LEFT, RIGHT};

use super::testing::{Client, Seen, Sim};
use super::*;
use crate::Zone;
use crate::growth;
use crate::map::{MAP_SIZE, zone_at};
use crate::monster::Mood;

#[test]
fn joining_sends_welcome_and_stats_then_everyone_nearby() {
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
    assert!(
        matches!(&msgs[2], ServerMsg::EnterPlayer { id, name, .. } if *id == a && name == "가")
    );
    assert_eq!(msgs.len(), 3);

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

/// 무작위로 들어오고, 나가고, 걷고, 말하고, 싸우는 동안 모든 화면이 서버와 같은지 본다.
#[test]
fn every_screen_matches_the_server() {
    for seed in 0..4 {
        // 뒤의 두 번은 좁은 곳에 몰아 50명과 64마리 제한에 걸리게 한다.
        let (people, area) = if seed < 2 { (120, 100) } else { (200, 24) };
        random_play(seed, people, area);
    }
}

/// 이때부터 아무도 새 요청을 보내지 않는다.
const QUIET_FROM: usize = 300;

fn random_play(seed: u64, people: usize, area: usize) {
    let mut rng = Rng::new(seed);
    // 마을 왼쪽 위 모서리에 걸쳐서, 마을 안팎을 오가며 싸우게 한다.
    let spot = |rng: &mut Rng| {
        let near = |rng: &mut Rng| (90 - area / 2 + rng.below(area)) as u8;
        Pos::new(near(rng), near(rng))
    };
    let mut sim = Sim::with_monsters(&battlefield(&mut rng, spot));
    for i in 0..60 {
        sim.wall(60 + (i * 7 % 80) as u8, 60 + (i * 13 % 80) as u8);
    }
    let mut datagram_clients: HashMap<u16, LossyClient> = HashMap::new();
    let mut seqs: HashMap<u16, u16> = HashMap::new();
    let mut ids: Vec<u16> = Vec::new();
    let (mut kills, mut deaths, mut revivals) = (0, 0, 0);

    for round in 0..QUIET_FROM + 50 {
        // 마지막에는 요청을 멈추고 싸움도 멈춘다. 줄에 남은 세 걸음(9틱)과 다시 알리는
        // 시간(5틱)이 지나면 잃어버린 데이터그램이 있어도 위치가 맞아야 한다.
        let quiet = round >= QUIET_FROM;
        if quiet {
            sim.hold_monsters();
        } else {
            if ids.len() < people && rng.below(3) > 0 {
                let Pos { x, y } = spot(&mut rng);
                let (job, level) = (rng.below(2) as u8, 1 + rng.below(30) as u8);
                let id = sim.join_as(&format!("p{round}"), job, level, x, y);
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
                match rng.below(12) {
                    0..4 => {
                        let seq = seqs.get_mut(&id).unwrap();
                        *seq += 1;
                        sim.step(id, *seq, rng.below(4) as u8);
                    }
                    4..8 => {
                        let target = nearest_monster(&sim.clients[&id], &mut rng);
                        match rng.below(6) {
                            slot @ 0..3 => sim.skill(id, slot as u8, target),
                            _ => sim.attack(id, target),
                        }
                    }
                    8 if rng.below(8) == 0 => sim.say(id, "안녕"),
                    _ => {}
                }
            }
        }

        sim.world.tick(|id, output| {
            if let Some(frame) = output.single_frame() {
                let msgs = sim.clients.get_mut(&id).unwrap().receive_frame(&frame);
                kills += count(&msgs, |msg| matches!(msg, ServerMsg::Reward { .. }));
                deaths += count(&msgs, |msg| *msg == ServerMsg::Death { id });
                revivals += count(
                    &msgs,
                    |msg| matches!(msg, ServerMsg::Teleport { id: who, .. } if *who == id),
                );
            }
            let lossy = datagram_clients.get_mut(&id).unwrap();
            lossy.receive(output, &mut rng);
        });

        for &id in &ids {
            check_self(&mut sim, id);
            let truth = truth(&sim.world, id);
            assert_eq!(
                screen(&sim.clients[&id]),
                truth,
                "seed {seed} round {round}"
            );

            let lossy = &datagram_clients[&id].client;
            if round >= QUIET_FROM + 15 {
                assert_eq!(screen(lossy), truth, "seed {seed} round {round}");
            } else {
                // 자리는 늦게 알 수 있지만 누가 있고 얼마나 다쳤는지는 언제나 맞다.
                assert_eq!(without_place(screen(lossy)), without_place(truth));
            }
            check_view_rule(&sim.world, id);
            check_monster_view_rule(&sim.world, id);
        }
    }
    assert!(
        kills > 50 && deaths > 5 && revivals > 5,
        "잡음 {kills}, 죽음 {deaths}, 부활 {revivals}"
    );
}

fn count(msgs: &[ServerMsg], wanted: impl Fn(&ServerMsg) -> bool) -> usize {
    msgs.iter().filter(|msg| wanted(msg)).count()
}

/// `spot`이 고른 마을 밖의 서로 다른 칸에 종류를 섞어 100마리.
fn battlefield(rng: &mut Rng, spot: impl Fn(&mut Rng) -> Pos) -> Vec<(u8, u8, u8)> {
    let mut spots = std::collections::HashSet::new();
    while spots.len() < 100 {
        let pos = spot(rng);
        if zone_at(pos) != Zone::Town {
            spots.insert((pos.x, pos.y));
        }
    }
    let mut spots: Vec<_> = spots.into_iter().collect();
    spots.sort_unstable();
    spots
        .into_iter()
        .map(|(x, y)| (1 + rng.below(9) as u8, x, y))
        .collect()
}

/// 화면에 보이는 가장 가까운 몬스터. 가끔은 아무 번호나 고른다.
fn nearest_monster(client: &Client, rng: &mut Rng) -> u16 {
    if rng.below(10) == 0 {
        return rng.below(500) as u16;
    }
    let me = client.pos.unwrap_or(Pos::new(0, 0));
    client
        .others
        .iter()
        .filter(|(_, seen)| seen.monster.is_some())
        .min_by_key(|(id, seen)| (seen.pos.distance(me), **id))
        .map_or(0, |(&id, _)| id)
}

/// 내 자리와 능력치는 언제나 서버와 같다.
fn check_self(sim: &mut Sim, id: u16) {
    let player = sim.player(id);
    let (pos, dead) = (player.pos, player.is_dead());
    let stats = (player.level, player.exp, player.hp, player.mp);
    assert!(player.hp <= player.stats.max_hp && player.mp <= player.stats.max_mp);
    assert_eq!(dead, player.hp == 0);
    let client = &sim.clients[&id];
    assert_eq!(client.pos, Some(pos));
    assert_eq!(client.dead, dead);
    assert_eq!(client.stats, Some(stats));
}

/// 화면에 보이는 하나.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    id: u16,
    pos: Pos,
    dir: u8,
    hp_pct: u8,
    dead: bool,
    monster: Option<u8>,
}

fn without_place(shown: Vec<Shown>) -> Vec<(u16, u8, bool, Option<u8>)> {
    shown
        .into_iter()
        .map(|s| (s.id, s.hp_pct, s.dead, s.monster))
        .collect()
}

fn screen(client: &Client) -> Vec<Shown> {
    let shown = client.others.iter().map(|(&id, seen)| {
        let Seen { pos, dir, .. } = *seen;
        Shown {
            id,
            pos,
            dir,
            hp_pct: seen.hp_pct,
            dead: seen.dead,
            monster: seen.monster,
        }
    });
    let mut all: Vec<_> = shown.collect();
    all.sort_unstable_by_key(|s| s.id);
    all
}

/// 서버가 `id`에게 보여 주기로 한 플레이어와 몬스터의 실제 상태.
fn truth(world: &World, id: u16) -> Vec<Shown> {
    let slot = world.slot(id).unwrap();
    let players = world.views.visible(slot).iter().map(|&slot| {
        let p = world.players[usize::from(slot)].as_ref().unwrap();
        Shown {
            id: p.id,
            pos: p.pos,
            dir: p.dir,
            hp_pct: p.hp_pct(),
            dead: p.is_dead(),
            monster: None,
        }
    });
    let monsters = world.monsters.views.visible(slot).iter().map(|&slot| {
        let m = &world.monsters.all[usize::from(slot)];
        let kind = &world.data.monsters[m.kind];
        assert!(!matches!(m.mood, Mood::Dead { .. }));
        Shown {
            id: m.id,
            pos: m.pos,
            dir: m.dir,
            hp_pct: m.hp_pct(kind),
            dead: false,
            monster: Some(kind.id),
        }
    });
    let mut all: Vec<_> = players.chain(monsters).collect();
    all.sort_unstable_by_key(|s| s.id);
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

/// 몬스터는 플레이어와 따로 64마리까지 보인다.
fn check_monster_view_rule(world: &World, id: u16) {
    let slot = world.slot(id).unwrap();
    if !(world.tick + u32::from(slot)).is_multiple_of(VIEW_PERIOD) {
        return;
    }
    let at = world.players[usize::from(slot)].as_ref().unwrap().pos;
    let near = world
        .monsters
        .all
        .iter()
        .filter(|m| !matches!(m.mood, Mood::Dead { .. }) && crate::grid::in_sight(at, m.pos))
        .count();
    let shown = world.monsters.views.visible(slot).len();
    assert_eq!(shown, near.min(64));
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

/// 실제 맵에서 아무 요청이나 마구 보내도 지켜져야 하는 것들.
#[test]
fn random_requests_never_break_the_world() {
    for (seed, churn) in [(1, false), (2, true)] {
        fuzz(seed, churn);
    }
}

fn fuzz(seed: u64, churn: bool) {
    let bytes =
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/map.bin")).unwrap();
    let config = Config {
        max_players: 60,
        seed,
    };
    let mut world = World::new(config, Map::load(&bytes).unwrap());
    let mut rng = Rng::new(seed);
    world.tick(|_, _| {});

    let mut ids: Vec<u16> = Vec::new();
    let mut progress: HashMap<u16, u32> = HashMap::new();
    let (mut kills, mut deaths) = (0, 0);
    for round in 0..4000 {
        if ids.len() < 40 {
            let id = world
                .join(random_save(&world, &mut rng, round, churn))
                .unwrap();
            ids.push(id);
            progress.insert(id, progress_of(&world, id));
        }
        if churn && rng.below(20) == 0 {
            let id = ids.swap_remove(rng.below(ids.len()));
            progress.remove(&id);
            let save = world.leave(id).unwrap();
            assert_eq!(world.save(id), None);
            assert!(save.level <= MAX_LEVEL);
        }
        for &id in &ids {
            for _ in 0..rng.below(3) {
                let target = nearby_target(&world, id, &mut rng);
                world.handle(id, random_request(&mut rng, target));
            }
        }

        let (mut paid, mut payouts) = (0, 0);
        let mut told = HashMap::new();
        world.tick(|id, output| {
            let Some(frame) = output.single_frame() else {
                return;
            };
            let (_, msgs) = protocol::decode_frame(&frame).unwrap();
            for msg in msgs {
                match msg {
                    ServerMsg::Reward { exp, .. } => {
                        paid += exp;
                        payouts += 1;
                        *told.entry(id).or_insert(0) += exp;
                    }
                    ServerMsg::Death { id: dead } if dead == id => deaths += 1,
                    _ => {}
                }
            }
        });

        // 나눠 준 경험치의 합은 반올림한 만큼만 달라질 수 있다.
        let tick = world.tick;
        let fallen = world.monsters.all.iter().filter_map(|monster| {
            let kind = &world.data.monsters[monster.kind];
            (monster.mood
                == Mood::Dead {
                    respawn_at: tick + kind.respawn_ticks,
                })
            .then(|| growth::exp_of(kind.level))
        });
        let worth: Vec<u32> = fallen.collect();
        kills += worth.len();
        let worth: u32 = worth.iter().sum();
        assert!(paid <= worth + payouts, "{paid} {worth}");
        if !churn {
            assert!(paid + payouts >= worth, "{paid} {worth}");
        }

        crate::monster::tests::check_tiles(&world);
        for &id in &ids {
            let player = world.players[usize::from(world.slot(id).unwrap())]
                .as_ref()
                .unwrap();
            assert!(player.hp <= player.stats.max_hp && player.mp <= player.stats.max_mp);
            assert_eq!(player.hp == 0, player.is_dead());
            assert!(world.map.is_walkable(player.pos));
            assert!(player.level == MAX_LEVEL || player.exp < exp_need(player.level));

            // 받았다고 알린 만큼만 늘고, 죽은 틱에만 줄 수 있다.
            let now = progress_of(&world, id);
            let expected = progress[&id] + told.get(&id).copied().unwrap_or(0);
            let died_now = player.revive_at == Some(tick + 30);
            assert!(
                now == expected || (died_now && now < expected) || player.level == MAX_LEVEL,
                "{expected} {now}"
            );
            progress.insert(id, now);
        }
    }
    assert!(kills > 50 && deaths > 10, "잡음 {kills}, 죽음 {deaths}");
}

#[test]
fn the_same_seed_and_requests_replay_exactly() {
    let play = || {
        let mut rng = Rng::new(3);
        let mut sim = Sim::with_monsters(&[(1, 90, 90), (4, 70, 70), (7, 30, 30), (5, 60, 60)]);
        let mut frames = Vec::new();
        for (i, (x, y)) in [(91, 90), (69, 70), (31, 30), (60, 61)].iter().enumerate() {
            sim.join_as(&format!("p{i}"), (i % 2) as u8, 20, *x, *y);
        }
        let ids: Vec<u16> = (5..9).collect();
        for _ in 0..1500 {
            for &id in &ids {
                let target = nearby_target(&sim.world, id, &mut rng);
                sim.world.handle(id, random_request(&mut rng, target));
            }
            sim.world
                .tick(|id, output| frames.push((id, output.single_frame())));
        }
        frames
    };
    assert!(play() == play());
}

/// 1레벨부터 쌓은 경험치.
fn progress_of(world: &World, id: u16) -> u32 {
    let save = world.save(id).unwrap();
    (1..save.level).map(exp_need).sum::<u32>() + save.exp
}

/// 아무 몬스터 근처의 캐릭터. `wild`면 말이 안 되는 값도 섞는다.
fn random_save(world: &World, rng: &mut Rng, round: usize, wild: bool) -> CharacterSave {
    let monsters = &world.monsters.all;
    let near = monsters[rng.below(monsters.len())].pos;
    let jitter = |at: u8, rng: &mut Rng| at.saturating_add(rng.below(5) as u8).saturating_sub(2);
    let pos = Pos::new(jitter(near.x, rng), jitter(near.y, rng));
    let save = CharacterSave {
        level: 1 + rng.below(20) as u8,
        pos: Some(pos),
        ..CharacterSave::new_guest(format!("p{}", round % 50), rng.below(2) as u8)
    };
    if !wild {
        return save;
    }
    CharacterSave {
        level: rng.below(256) as u8,
        exp: rng.next() as u32,
        hp: rng.below(3) as u16 * 40,
        mp: rng.next() as u16,
        dir: rng.below(4) as u8,
        ..save
    }
}

fn nearby_target(world: &World, id: u16, rng: &mut Rng) -> u16 {
    let at = world.save(id).unwrap().pos.unwrap();
    let near: Vec<u16> = world.monsters.hittable(at, 6);
    match rng.below(10) {
        0 => rng.next() as u16,
        _ if near.is_empty() => 0,
        _ => world.monsters.all[usize::from(near[rng.below(near.len())])].id,
    }
}

fn random_request(rng: &mut Rng, target: u16) -> ClientMsg {
    let byte = |rng: &mut Rng| rng.next() as u8;
    match rng.below(20) {
        0..5 => ClientMsg::Step {
            seq: rng.next() as u16,
            dir: rng.below(5) as u8,
        },
        5..11 => ClientMsg::Attack { target },
        11..15 => ClientMsg::Skill {
            slot: rng.below(4) as u8,
            target,
        },
        15 => ClientMsg::Skill {
            slot: byte(rng),
            target,
        },
        16 => ClientMsg::Chat {
            text: "안녕".into(),
        },
        17 => ClientMsg::Buy {
            entry: byte(rng),
            count: byte(rng),
        },
        18 => ClientMsg::UsePotion { kind: byte(rng) },
        _ => ClientMsg::Equip {
            uid: rng.next() as u32,
        },
    }
}
