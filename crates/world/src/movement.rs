use protocol::ServerMsg;

use crate::TICK_MS;
use crate::output::Trace;
use crate::world::World;
use crate::zone::zone_at;

/// 줄 세워 두는 요청의 수. 걸음이 빠른 사람은 늦게 온 걸음이 한꺼번에 더 많이 몰리므로 더 길다.
const QUEUE_LEN: usize = 3;
const LONGEST_QUEUE: usize = 5;
/// 요청이 네트워크 사정으로 늦게 왔을 때 다음 걸음을 이만큼까지 앞당겨 준다.
/// 이게 없으면 한 번 늦어진 만큼이 계속 쌓여, 정확히 걸음 시간마다 보내는
/// 정상 클라이언트도 결국 줄이 넘쳐 거절당한다. 평균 속도는 그대로다.
const STEP_SLACK_MS: u64 = 300;
/// 멈춘 뒤 마지막 위치를 확실한 통로로 다시 보내기까지의 틱 수.
pub(crate) const SETTLE_TICKS: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Step {
    pub seq: u16,
    pub dir: u8,
}

/// 한 틱에 걷는 칸 수의 끝. 한 칸이 한 틱보다 짧은 사람만 한 틱에 두 칸을 간다.
const MOST_STEPS: u64 = 2;

/// 한 사람의 걸음 요청 줄. 한 칸에 150ms가 걸리면 틱으로 떨어지지 않으므로 시각을 ms로 센다.
pub(crate) struct StepQueue {
    waiting: [Option<Step>; LONGEST_QUEUE],
    /// 이때부터 다음 칸으로 갈 수 있다.
    ready_at: u64,
    /// 다른 곳으로 옮겨져 걷지 못하는 때까지. `ready_at`을 미루면 늦게 온 걸음을 봐주는 여유가
    /// 사라져, 멈출 때까지 모든 걸음이 한 틱씩 늦는다.
    held_until: u64,
}

impl StepQueue {
    pub fn new(ready_at: u64) -> Self {
        Self {
            waiting: [None; LONGEST_QUEUE],
            ready_at,
            held_until: 0,
        }
    }

    pub fn ready_at(&self) -> u64 {
        self.ready_at
    }

    /// `tick`이 되기 전에는 걷지 못하게 한다.
    pub fn hold_until(&mut self, tick: u32) {
        self.held_until = u64::from(tick) * TICK_MS;
    }

    pub fn is_held(&self, tick: u32) -> bool {
        u64::from(tick) * TICK_MS < self.held_until
    }

    /// 자리가 없으면 `false`. 한 칸에 `step_ms`가 걸리는 사람은 봐주는 시간 동안 몰릴 수 있는 걸음에
    /// 하나를 더한 만큼까지 세워 둔다.
    fn push(&mut self, step: Step, step_ms: u16) -> bool {
        let late = STEP_SLACK_MS.div_ceil(u64::from(step_ms)) as usize + 1;
        let room = late.clamp(QUEUE_LEN, LONGEST_QUEUE);
        match self.waiting[..room].iter_mut().find(|slot| slot.is_none()) {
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

    fn pop_ready(&mut self, now: u64) -> Option<Step> {
        if now >= self.ready_at.max(self.held_until) {
            self.pop()
        } else {
            None
        }
    }

    /// 한 칸 걷는 데 `step_ms`가 걸리는 사람이 `now`에 한 칸 갔다.
    fn walked(&mut self, now: u64, step_ms: u16) {
        let from = self.ready_at.max(now.saturating_sub(STEP_SLACK_MS));
        self.ready_at = from + u64::from(step_ms);
    }
}

impl World {
    pub(crate) fn queue_step(&mut self, slot: u16, step: Step) {
        let player = self.player_mut(slot);
        let step_ms = player.boons.step_ms();
        if player.is_dead() || step.dir > protocol::dir::RIGHT || !player.steps.push(step, step_ms)
        {
            player.ack(step.seq, false);
        }
    }

    /// 걸을 때가 된 사람을 옮긴다. 한 칸이 한 틱보다 짧은 사람은 한 틱에 두 칸까지 간다.
    pub(crate) fn advance_steps(&mut self) {
        let now = self.tick;
        let now_ms = u64::from(now) * TICK_MS;
        for slot in 0..self.players.len() as u16 {
            let Some(player) = &mut self.players[usize::from(slot)] else {
                continue;
            };
            let step_ms = player.boons.step_ms();
            // 한 칸이 한 틱 이상이면 지금까지처럼 한 틱에 한 칸이다.
            let most = TICK_MS.div_ceil(u64::from(step_ms)).clamp(1, MOST_STEPS);
            let (mut moved, mut turned, mut tried) = (false, false, false);
            for _ in 0..most {
                let Some(step) = player.steps.pop_ready(now_ms) else {
                    break;
                };
                tried = true;
                turned |= player.dir != step.dir;
                player.dir = step.dir;
                let from = player.pos;
                let to = from.step(step.dir).filter(|&to| self.map.is_walkable(to));
                let Some(to) = to else {
                    player.ack(step.seq, false);
                    player.refuse_steps();
                    break;
                };
                player.pos = to;
                player.moved_at = Some(now);
                player.steps.walked(now_ms, step_ms);
                player.ack(step.seq, true);
                player.visit(zone_at(to));
                self.grid.relocate(slot, from, to);
                moved = true;
            }
            if !tried {
                if player.settle_at == Some(now) {
                    player.settle_at = None;
                    self.traces[usize::from(slot)] =
                        Trace::settled(player.id, player.pos, player.dir);
                }
                continue;
            }
            if moved || turned {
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
mod tests;
