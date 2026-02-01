use protocol::ServerMsg;

use crate::output::Trace;
use crate::world::World;

/// 한 칸 걷는 데 걸리는 틱 수.
const STEP_TICKS: u32 = 3;
/// 줄 세워 두는 요청의 최대 수.
const QUEUE_LEN: usize = 3;
/// 요청이 네트워크 사정으로 늦게 왔을 때 다음 걸음을 이만큼까지 앞당겨 준다.
/// 이게 없으면 한 번 늦어진 만큼이 계속 쌓여, 정확히 0.3초마다 보내는
/// 정상 클라이언트도 결국 줄이 넘쳐 거절당한다. 평균 속도는 그대로 3틱에 1칸이다.
const STEP_SLACK: u32 = 3;
/// 멈춘 뒤 마지막 위치를 확실한 통로로 다시 보내기까지의 틱 수.
pub(crate) const SETTLE_TICKS: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Step {
    pub seq: u16,
    pub dir: u8,
}

/// 한 사람의 걸음 요청 줄.
pub(crate) struct StepQueue {
    waiting: [Option<Step>; QUEUE_LEN],
    /// 이 틱부터 다음 칸으로 갈 수 있다.
    ready_at: u32,
}

impl StepQueue {
    pub fn new(ready_at: u32) -> Self {
        Self {
            waiting: [None; QUEUE_LEN],
            ready_at,
        }
    }

    pub fn ready_at(&self) -> u32 {
        self.ready_at
    }

    /// 자리가 없으면 `false`.
    fn push(&mut self, step: Step) -> bool {
        match self.waiting.iter_mut().find(|slot| slot.is_none()) {
            Some(slot) => {
                *slot = Some(step);
                true
            }
            None => false,
        }
    }

    fn pop(&mut self) -> Option<Step> {
        let step = self.waiting[0].take();
        self.waiting.rotate_left(1);
        step
    }

    fn pop_ready(&mut self, now: u32) -> Option<Step> {
        if now >= self.ready_at {
            self.pop()
        } else {
            None
        }
    }

    fn walked(&mut self, now: u32) {
        self.ready_at = self.ready_at.max(now.saturating_sub(STEP_SLACK)) + STEP_TICKS;
    }
}

impl World {
    pub(crate) fn queue_step(&mut self, slot: u16, step: Step) {
        let player = self.player_mut(slot);
        if player.is_dead() || step.dir > protocol::dir::RIGHT || !player.steps.push(step) {
            player.ack(step.seq, false);
        }
    }

    /// 걸을 때가 된 사람을 한 칸씩 옮긴다.
    pub(crate) fn advance_steps(&mut self) {
        let now = self.tick;
        for slot in 0..self.players.len() as u16 {
            let Some(player) = &mut self.players[usize::from(slot)] else {
                continue;
            };
            let Some(step) = player.steps.pop_ready(now) else {
                if player.settle_at == Some(now) {
                    player.settle_at = None;
                    self.traces[usize::from(slot)] =
                        Trace::settled(player.id, player.pos, player.dir);
                }
                continue;
            };

            let turned = player.dir != step.dir;
            player.dir = step.dir;
            let from = player.pos;
            let to = from.step(step.dir).filter(|&to| self.map.is_walkable(to));
            if let Some(to) = to {
                player.pos = to;
                player.moved_at = Some(now);
                player.steps.walked(now);
                player.ack(step.seq, true);
                self.grid.relocate(slot, from, to);
            } else {
                player.ack(step.seq, false);
                player.refuse_steps();
            }
            if to.is_some() || turned {
                player.settle_at = Some(now + SETTLE_TICKS);
                self.traces[usize::from(slot)] = Trace::moved(player.id, player.pos, player.dir);
            } else if player.settle_at.is_some_and(|at| at <= now) {
                // 보던 쪽 벽에 다시 부딪힌 것은 움직인 것이 아니므로 다시 알리는 일을 미루지 않는다.
                player.settle_at = None;
                self.traces[usize::from(slot)] = Trace::settled(player.id, player.pos, player.dir);
            }
        }
    }
}

impl crate::player::Player {
    /// 줄에 남은 요청을 모두 거절한다.
    pub fn refuse_steps(&mut self) {
        while let Some(rest) = self.steps.pop() {
            self.ack(rest.seq, false);
        }
    }

    fn ack(&mut self, seq: u16, ok: bool) {
        self.send(&ServerMsg::StepAck {
            seq,
            x: self.pos.x,
            y: self.pos.y,
            ok,
        });
    }
}

#[cfg(test)]
mod tests {
    use protocol::dir::{DOWN, LEFT, RIGHT, UP};

    use super::*;
    use crate::map::Pos;
    use crate::world::testing::Sim;

    /// (seq, x, y, ok)
    type Ack = (u16, u8, u8, bool);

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
        let id = sim.join_at("가", 0, 255);
        sim.tick(id);
        sim.step(id, 1, LEFT);
        assert_eq!(acks(&mut sim, id), [(1, 0, 255, false)]);
        sim.step(id, 2, DOWN);
        assert_eq!(acks(&mut sim, id), [(2, 0, 255, false)]);
        assert_eq!(sim.world.save(id).unwrap().pos, Some(Pos::new(0, 255)));
    }

    #[test]
    fn an_unknown_direction_is_refused() {
        let mut sim = Sim::new();
        let id = sim.join_at("가", 100, 100);
        sim.tick(id);
        sim.step(id, 1, 9);
        assert_eq!(acks(&mut sim, id), [(1, 100, 100, false)]);
    }

    /// 0.3초마다 보낸 걸음이 네트워크에서 최대 `jitter`ms 늦게, 순서대로 도착한다.
    fn refused_with_jitter(jitter: usize, seed: u64) -> usize {
        let mut rng = crate::rng::Rng::new(seed);
        let mut sim = Sim::new();
        let id = sim.join_at("가", 20, 100);
        sim.tick(id);

        let steps = 2000;
        let mut arrivals = Vec::new();
        let mut last = 0;
        for i in 0..steps {
            last = last.max(i * 300 + 37 + rng.below(jitter + 1));
            arrivals.push(last);
        }
        let mut sent = 0;
        let mut refused = 0;
        for tick in 0..steps * 3 + 100 {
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
            for jitter in [0, 50, 150, 300, 600] {
                assert_eq!(refused_with_jitter(jitter, seed), 0, "jitter {jitter}ms");
            }
        }
    }

    #[test]
    fn flooding_does_not_make_anyone_faster() {
        let mut sim = Sim::new();
        let id = sim.join_at("가", 20, 100);
        sim.tick(id);
        let mut seq = 0u16;
        for _ in 0..300 {
            for _ in 0..5 {
                seq = seq.wrapping_add(1);
                sim.step(id, seq, RIGHT);
            }
            sim.tick(id);
        }
        let walked = sim.world.save(id).unwrap().pos.unwrap().x - 20;
        assert!((100..=101).contains(&walked), "{walked}칸");
    }
}
