use protocol::dir::{DOWN, LEFT, RIGHT, UP};

use super::*;
use crate::Boons;
use crate::map::Pos;
use crate::player::CharacterSave;
use crate::rng::Rng;
use crate::world::testing::Sim;

/// (seq, x, y, ok)
type Ack = (u16, i16, i16, bool);

fn acks(sim: &mut Sim, id: u16) -> Vec<Ack> {
    sim.tick(id)
        .into_iter()
        .filter_map(|msg| match msg {
            ServerMsg::StepAck { seq, x, y, ok } => Some((seq, x, y, ok)),
            _ => None,
        })
        .collect()
}

#[test]
fn walks_one_tile_every_three_ticks() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 100, 100);
    for _ in 0..20 {
        sim.tick(id);
    }
    // 여유분을 다 쓰고 나면 정확히 3틱 간격이 되어야 한다.
    let mut walked_at = Vec::new();
    let mut seq = 0;
    for tick in 0..60u32 {
        seq += 1;
        sim.step(id, seq, RIGHT);
        if acks(&mut sim, id).iter().any(|a| a.3) {
            walked_at.push(tick);
        }
    }
    let gaps: Vec<u32> = walked_at.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps[2..].iter().all(|&gap| gap == 3), "{walked_at:?}");
    assert!(walked_at.len() <= 60 / 3 + 2, "{walked_at:?}");
}

#[test]
fn a_fourth_waiting_step_is_refused_without_disturbing_the_rest() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 100, 100);
    sim.tick(id);
    for seq in 1..=4 {
        sim.step(id, seq, RIGHT);
    }
    assert_eq!(
        acks(&mut sim, id),
        [(4, 100, 100, false), (1, 101, 100, true)]
    );
    let rest: Vec<Ack> = (0..6).flat_map(|_| acks(&mut sim, id)).collect();
    assert_eq!(rest, [(2, 102, 100, true), (3, 103, 100, true)]);
}

#[test]
fn a_blocked_step_turns_and_drops_the_queue() {
    let mut sim = Sim::new();
    sim.wall(102, 100);
    let id = sim.join_at("가", 100, 100);
    let watcher = sim.join_at("나", 100, 103);
    sim.tick(id);
    sim.tick(watcher);

    sim.step(id, 1, RIGHT);
    assert_eq!(acks(&mut sim, id), [(1, 101, 100, true)]);
    for _ in 0..10 {
        sim.tick(id);
    }
    sim.step(id, 2, UP);
    sim.step(id, 3, DOWN);
    for _ in 0..10 {
        sim.tick(id);
    }
    sim.step(id, 4, RIGHT);
    sim.step(id, 5, DOWN);
    sim.step(id, 6, LEFT);
    assert_eq!(
        acks(&mut sim, id),
        [
            (4, 101, 100, false),
            (5, 101, 100, false),
            (6, 101, 100, false)
        ]
    );
    assert_eq!(
        sim.moves(watcher),
        [(id, 101, 100, RIGHT)],
        "돌아선 방향은 남에게도 보여야 한다"
    );

    // 이미 벽을 보고 있으면 알릴 것이 없다.
    sim.step(id, 7, RIGHT);
    assert_eq!(acks(&mut sim, id), [(7, 101, 100, false)]);
    assert!(sim.moves(watcher).is_empty());
}

#[test]
fn bumping_into_a_wall_does_not_cancel_the_last_position_notice() {
    for bump_after in 1..=8 {
        let mut sim = Sim::new();
        sim.wall(102, 100);
        let id = sim.join_at("가", 100, 100);
        let watcher = sim.join_at("나", 100, 103);
        sim.tick(id);
        sim.step(id, 1, RIGHT);
        sim.tick(id);

        let mut notices = 0;
        for tick in 1..=30 {
            if tick == bump_after {
                sim.step(id, 2, RIGHT);
            }
            sim.world.tick(|viewer, output| {
                if viewer == watcher && output.stream_frame().is_some() {
                    notices += 1;
                }
            });
        }
        assert_eq!(notices, 1, "{bump_after}틱 뒤에 부딪힘");
    }
}

#[test]
fn the_edge_of_the_map_is_a_wall() {
    let mut sim = Sim::new();
    let corner = Pos::new(crate::LEFT, crate::TOP + crate::HEIGHT as i16 - 1);
    let id = sim.join_at("가", corner.x, corner.y);
    sim.tick(id);
    sim.step(id, 1, LEFT);
    assert_eq!(acks(&mut sim, id), [(1, corner.x, corner.y, false)]);
    sim.step(id, 2, DOWN);
    assert_eq!(acks(&mut sim, id), [(2, corner.x, corner.y, false)]);
    assert_eq!(sim.world.save(id).unwrap().pos, Some(corner));
}

#[test]
fn an_unknown_direction_is_refused() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 100, 100);
    sim.tick(id);
    sim.step(id, 1, 9);
    assert_eq!(acks(&mut sim, id), [(1, 100, 100, false)]);
}

/// 이동 은혜를 `speed`번 고르고 (20, 100)에 선 사람.
fn walker(speed: u8) -> (Sim, u16) {
    let mut sim = Sim::new();
    let id = sim.join(CharacterSave {
        pos: Some(Pos::new(20, 100)),
        boons: Boons {
            speed,
            ..Boons::default()
        },
        ..CharacterSave::new_guest("가".into(), 1)
    });
    sim.tick(id);
    (sim, id)
}

/// 걸음 시간마다 보낸 걸음이 네트워크에서 최대 `jitter`ms 늦게, 순서대로 도착한다.
fn refused_with_jitter(speed: u8, jitter: usize, seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let (mut sim, id) = walker(speed);
    let step_ms = usize::from(sim.player(id).boons.step_ms());

    let steps = 2000;
    let mut arrivals = Vec::new();
    let mut last = 0;
    for i in 0..steps {
        last = last.max(i * step_ms + 37 + rng.below(jitter + 1));
        arrivals.push(last);
    }
    let mut sent = 0;
    let mut refused = 0;
    for tick in 0..steps * step_ms / 100 + 100 {
        while sent < steps && arrivals[sent] <= tick * 100 {
            let dir = if sent / 200 % 2 == 0 { RIGHT } else { LEFT };
            sim.step(id, sent as u16 + 1, dir);
            sent += 1;
        }
        refused += acks(&mut sim, id).iter().filter(|a| !a.3).count();
    }
    assert_eq!(sent, steps);
    refused
}

#[test]
fn an_honest_walker_is_never_refused_because_of_jitter() {
    for seed in 0..5 {
        for (speed, jitter) in [0, 1, 2, 3, 4]
            .into_iter()
            .flat_map(|speed| [0, 50, 150, 300].map(|jitter| (speed, jitter)))
            .chain([(0, 600)])
        {
            let refused = refused_with_jitter(speed, jitter, seed);
            assert_eq!(refused, 0, "이동 {speed}번, jitter {jitter}ms");
        }
    }
}

/// 이동 은혜의 횟수마다 600틱 동안 걷는 칸 수.
const IN_A_MINUTE: [usize; 5] = [200, 300, 400, 600, 800];

/// `ticks`틱 동안 쉬지 않고 걸음을 쏟아부어 간 칸 수. `rejoin`이면 틱마다 나갔다 들어온다.
fn walked(speed: u8, ticks: usize, rejoin: bool) -> usize {
    let (mut sim, mut id) = walker(speed);
    let mut walked = 0;
    for _ in 0..ticks {
        // 맵 끝에 닿지 않게 오간다.
        let dir = [RIGHT, LEFT][walked / 200 % 2];
        for seq in 0..5 {
            sim.step(id, seq, dir);
        }
        walked += acks(&mut sim, id).iter().filter(|a| a.3).count();
        if rejoin {
            let save = sim.leave(id);
            id = sim.join(save);
        }
    }
    walked
}

#[test]
fn flooding_or_reconnecting_does_not_make_anyone_faster() {
    for (speed, tiles) in (0..).zip(IN_A_MINUTE) {
        for rejoin in [false, true] {
            let walked = walked(speed, 600, rejoin);
            assert!(
                // 늦게 온 걸음을 봐주는 300ms만큼은 더 갈 수 있다. 가장 빠르면 네 칸이다.
                (tiles..=tiles + 4).contains(&walked),
                "이동 {speed}번, 재접속 {rejoin}: {walked}칸"
            );
        }
    }
}

#[test]
fn a_faster_step_never_covers_two_tiles_in_one_tick() {
    let (mut sim, id) = walker(2);
    let mut walked_at = Vec::new();
    for tick in 0..60u32 {
        for seq in 0..3 {
            sim.step(id, seq, RIGHT);
        }
        let steps = acks(&mut sim, id).iter().filter(|a| a.3).count();
        assert!(steps <= 1);
        walked_at.extend((steps == 1).then_some(tick));
    }
    // 봐준 만큼을 다 쓰고 나면 한 틱과 두 틱을 번갈아 걷는다.
    let gaps: Vec<u32> = walked_at.windows(2).map(|w| w[1] - w[0]).collect();
    let steady = &gaps[6..];
    assert!(steady.windows(2).all(|w| w[0] + w[1] == 3), "{gaps:?}");
}

#[test]
fn the_fastest_step_covers_two_tiles_in_a_tick_and_never_three() {
    // 한 칸에 100ms면 한 틱에 한 칸이다.
    let (mut sim, id) = walker(3);
    for _ in 0..60 {
        for seq in 0..3 {
            sim.step(id, seq, RIGHT);
        }
        assert_eq!(acks(&mut sim, id).iter().filter(|a| a.3).count(), 1);
    }
    // 한 칸에 75ms면 세 틱에 네 칸이다.
    let (mut sim, id) = walker(4);
    let mut walked = Vec::new();
    for _ in 0..60 {
        for seq in 0..3 {
            sim.step(id, seq, RIGHT);
        }
        let now = acks(&mut sim, id);
        let steps: Vec<_> = now.iter().filter(|a| a.3).collect();
        assert!((1..=2).contains(&steps.len()), "{steps:?}");
        // 걸음마다 그때의 자리를 알린다.
        assert!(steps.windows(2).all(|w| w[1].1 == w[0].1 + 1), "{steps:?}");
        walked.push(steps.len());
    }
    let steady = &walked[9..];
    let (threes, _) = steady.as_chunks::<3>();
    assert!(
        threes.iter().all(|three| three.iter().sum::<usize>() == 4),
        "{walked:?}"
    );
    // 둘레에는 틱마다 마지막 자리만 알린다.
    let x = sim.player(id).pos.x;
    assert_eq!(x, 20 + walked.iter().sum::<usize>() as i16);
}

#[test]
fn a_boon_changes_the_very_next_step() {
    let (mut sim, id) = walker(0);
    sim.advance_by(10);
    let mut walked_at = Vec::new();
    for tick in 0..40u32 {
        if tick == 20 {
            sim.player(id).boons.speed = 1;
        }
        sim.step(id, 1, RIGHT);
        if acks(&mut sim, id).iter().any(|a| a.3) {
            walked_at.push(tick);
        }
    }
    let gaps: Vec<u32> = walked_at.windows(2).map(|w| w[1] - w[0]).collect();
    let first_fast = gaps.iter().rposition(|&gap| gap == 3).unwrap();
    assert!(gaps[first_fast + 1..].iter().all(|&gap| gap == 2));
    assert!((20..24).contains(&walked_at[first_fast + 1]), "{gaps:?}");
}
