//! 내가 청한 이동. 서버와 같은 차례로 답을 셈해 온 답과 맞춘다. 가 본 안전지대도 따로 센다.

use protocol::reject;
use tokio::time::Instant;

use super::{Notes, Own};
use crate::check::{Findings, Violation};
use crate::map::Pos;
use crate::rules::{Traveller, Visited};

/// 답을 기다리는 이동 요청 하나.
#[derive(Debug, Clone, Copy)]
pub struct Trip {
    pub zone: u8,
    pub sent: Instant,
    /// 이 요청보다 먼저 보낸 마지막 걸음.
    after: u16,
}

impl Own<'_> {
    /// `zone`번 구역으로 보내 달라고 한다. 죽은 사람의 요청에는 답이 오지 않는다.
    pub(super) fn embark(&mut self, zone: u8) {
        if !self.dead {
            self.trips.push_back(Trip {
                zone,
                sent: Instant::now(),
                after: self.stepped,
            });
        }
    }

    /// `at`에 선 나.
    pub fn traveller(&self, at: Pos) -> Traveller {
        Traveller {
            at,
            visited: self.visited,
            last: self.travelled,
        }
    }

    /// 이 프레임의 답을 보낸 순서대로 요청과 짝짓는다.
    ///
    /// 요청은 틱이 시작되기 전에 처리되므로 `stood`, 곧 앞 프레임까지의 자리로 답이 정해진다.
    pub(super) fn answer_trips(
        &mut self,
        tick: u32,
        stood: Pos,
        notes: &mut Notes,
        out: &mut Findings,
    ) {
        let mut from = stood;
        while let Some(&Trip { zone, after, .. }) = self.trips.front() {
            let answer = self.traveller(from).reach(zone, tick);
            let refused = |code: &u8| answer.is_err_and(|expected| *code == expected);
            let at = notes.rejects.iter().position(refused);
            if let Some(at) = at {
                notes.rejects.remove(at);
            } else if let Some(at) = notes.landed.take() {
                // 줄 서 있던 걸음은 모두 거절하고, 이 틱에는 걷지 못한다.
                let left = after.wrapping_sub(self.acked) as i16;
                let ok = answer.is_ok_and(|to| to.wakes(at)) && left <= 0 && !notes.walked;
                out.check(ok, Violation::BadTravel, || {
                    let walked = notes.walked;
                    format!(
                        "tick {tick}, {from:?}에서 {zone}번으로 청해 {at:?}로 감, 답은 {answer:?}, \
                         답을 못 받은 걸음 {left}, 이 틱에 걸음 {walked}"
                    )
                });
                (from, self.travelled) = (at, Some(tick));
            } else if let Some(at) = notes.rejects.iter().position(only_for_travel) {
                let code = notes.rejects.remove(at);
                let wrong = format!(
                    "tick {tick}, {from:?}에서 {zone}번으로 청해 {code}번으로 거절, 답은 {answer:?}"
                );
                out.add(Violation::BadTravel, wrong);
            } else {
                break;
            }
            self.trips.pop_front();
        }
    }

    /// 안전지대에 처음 발을 들이면 그때만, 그것까지 켜서 한 번 알린다.
    pub(super) fn follow_visits(&mut self, tick: u32, notes: &Notes, out: &mut Findings) {
        let before = self.visited;
        let trod = notes.trod.iter();
        let now = trod.fold(before, |visited, &at| visited.with(at));
        let expected: &[Visited] = if now == before { &[] } else { &[now] };
        out.check(notes.visited == expected, Violation::BadVisited, || {
            let (told, trod) = (&notes.visited, &notes.trod);
            format!("tick {tick}, {before:?}에서 {trod:?}을 디디고 들은 것 {told:?}")
        });
        self.visited = notes.visited.last().copied().unwrap_or(now);
    }
}

/// 이동을 기다리는 동안에는 이동의 답일 수밖에 없는 거절. 그동안 거래와 환생은 하지 않고,
/// 안전지대에서는 싸우지 않는다.
fn only_for_travel(code: &u8) -> bool {
    matches!(
        *code,
        reject::OUT_OF_RANGE | reject::NOT_FOUND | reject::COOLDOWN
    )
}
