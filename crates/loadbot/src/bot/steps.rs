//! 걸음을 보내고 답을 맞춰 본다.

use std::sync::atomic::Ordering::Relaxed;

use protocol::{ClientMsg, dir};
use tokio::time::Instant;

use super::{ANSWER_TIMEOUT, Bot, MAX_UNACKED};
use crate::check::Violation;
use crate::map::{Pos, step};

/// 답을 기다리는 걸음 하나.
pub(super) struct Pending {
    pub seq: u16,
    pub sent: Instant,
    pub to: Pos,
    pub overdue: bool,
}

impl Bot<'_> {
    pub(super) fn on_ack(&mut self, seq: u16, at: Pos, ok: bool) {
        self.stand(at);
        let Some(step) = self.pending.pop_front_if(|s| s.seq == seq) else {
            let expected = self.pending.front().map(|s| s.seq);
            self.violation(
                Violation::UnexpectedAck,
                format!("{seq}, 기다리던 것 {expected:?}"),
            );
            return;
        };
        let stats = &self.shared.stats;
        if stats.is_measuring() {
            stats.ack.record(step.sent.elapsed());
            // 죽거나 옮겨진 것을 알기 전에 보낸 걸음이 거절되는 것은 맞다.
            let excused = self.was_dead || self.leapt;
            stats
                .step_rejected
                .fetch_add(u64::from(!ok && !excused), Relaxed);
        }
        self.leapt &= !self.pending.is_empty();
        if ok && !self.resync && at != step.to {
            self.violation(
                Violation::AckPosition,
                format!("seq {seq}, 예측 {:?}, 서버 {at:?}", step.to),
            );
            self.resync = true;
        }
        if !ok || self.resync {
            self.move_to(at);
        }
    }

    pub(super) fn move_to(&mut self, at: Pos) {
        self.at = at;
        self.resync = true;
        self.brain.forget_path();
    }

    fn check_overdue(&mut self) {
        if let Some(oldest) = self.pending.front_mut()
            && !oldest.overdue
            && oldest.sent.elapsed() > ANSWER_TIMEOUT
        {
            oldest.overdue = true;
            let detail = format!("seq {}", oldest.seq);
            self.violation(Violation::AckTimeout, detail);
        }
        if let Some(ping) = &mut self.ping
            && !ping.overdue
            && ping.sent.elapsed() > ANSWER_TIMEOUT
        {
            ping.overdue = true;
            let detail = format!("t {}", ping.t);
            self.violation(Violation::PongTimeout, detail);
        }
        if self
            .died_at
            .take_if(|died| died.elapsed() > ANSWER_TIMEOUT)
            .is_some()
        {
            self.violation(Violation::ReviveTimeout, format!("{:?}", self.at));
        }
        if let Some(since) = Instant::now().checked_sub(ANSWER_TIMEOUT)
            && let Some(request) = self.own.give_up_waiting(since)
        {
            self.violation(Violation::DealTimeout, request);
        }
    }

    pub(super) fn next_step(&mut self) -> Option<ClientMsg> {
        self.check_overdue();
        if self.pending.len() >= MAX_UNACKED || (self.resync && !self.pending.is_empty()) {
            return None;
        }
        if self.own.is_dead() {
            return self.step_while_dead();
        }
        self.resync = false;
        let (brain, scene) = self.mind();
        let dir = brain.next_dir(scene)?;
        self.at = step(self.at, dir)?;
        self.count(&self.shared.stats.steps, 1);
        Some(self.send_step(dir))
    }

    /// 죽을 때마다 한 번, 갈 수 있는 쪽으로 걸어 본다. 서버가 받아 주면 위반이다.
    fn step_while_dead(&mut self) -> Option<ClientMsg> {
        if !std::mem::take(&mut self.unproven) {
            return None;
        }
        let is_open =
            |&dir: &u8| step(self.confirmed, dir).is_some_and(|to| self.shared.map.is_walkable(to));
        let dir = (dir::DOWN..=dir::RIGHT).find(is_open)?;
        Some(self.send_step(dir))
    }

    fn send_step(&mut self, dir: u8) -> ClientMsg {
        let seq = self.next_seq;
        self.next_seq = seq.wrapping_add(1);
        self.pending.push_back(Pending {
            seq,
            sent: Instant::now(),
            to: self.at,
            overdue: false,
        });
        let step = ClientMsg::Step { seq, dir };
        self.own.asked(&step);
        step
    }
}
