//! 닿았는데 맞지 않은 몬스터.

use protocol::{ServerMsg, status};

use super::Fight;
use crate::check::seen::Body;
use crate::check::{Findings, View, Violation};
use crate::map::Pos;
use crate::rules::is_surely_on_screen;

impl View<'_> {
    /// `hit`인 자리에 있어 반드시 맞는 몬스터. 쫓기를 그만두고 돌아가는 동안에는 맞지 않지만
    /// 그때는 체력이 모두 차 있으므로, 다친 몬스터만 센다. 자리를 정확히 알 때만 셀 수 있다.
    pub(in crate::check) fn sure_foes(
        &self,
        hit: impl Fn(Pos) -> bool,
    ) -> impl Iterator<Item = u16> {
        let exact = self.seen.iter().filter(|_| !self.lossy);
        let foes = exact.filter(move |(_, seen)| {
            let wounded = !seen.body.is_player() && seen.hp_pct < 100;
            wounded && hit(seen.at)
        });
        foes.map(|(&id, _)| id)
    }

    /// 프레임을 읽기 전에, 옮겨질 사람의 자리와 남이 부른 비가 때려야 할 몬스터를 적어 둔다.
    pub(in crate::check) fn start_fight(&self, tick: u32, msgs: &[ServerMsg]) -> Fight {
        let mut fight = Fight::new(msgs);
        fight.leapt.extend(msgs.iter().filter_map(|msg| match msg {
            ServerMsg::Teleport { id, .. } => Some((*id, self.seen.get(id)?.at)),
            _ => None,
        }));
        for (&id, seen) in &self.seen {
            if !matches!(seen.body, Body::Player(_)) {
                continue;
            }
            let [before, now] = seen.effects.rained(self.tick, tick);
            let foes =
                || self.sure_foes(|at| is_surely_on_screen(seen.at, at, seen.body.strides()));
            if before {
                fight.strikes.miss(id, foes());
            }
            // 이 틱에 풀렸으면 때리기 전에 그쳤을 수 있다.
            if now && !fight.touched.contains(&(id, status::RAIN)) {
                fight.strikes.expect(id, foes());
            }
        }
        fight
    }

    /// 틱 사이에 나간 사람의 비는 내리지 않는다.
    pub(super) fn settle_missed(&self, tick: u32, fight: &Fight, out: &mut Findings) {
        let missed = fight.strikes.missed().filter(|&(src, _)| self.sees(src));
        for (src, dst) in missed {
            let [from, at] = [src, dst].map(|id| self.seen.get(&id).map(|seen| seen.at));
            out.add(
                Violation::MissedHit,
                format!("tick {tick}, {src}({from:?})에게 {dst}({at:?})이 맞지 않음"),
            );
        }
        for (src, dst, landed, owed) in fight.strikes.short() {
            out.add(
                Violation::MissedHit,
                format!("tick {tick}, {src}가 {dst}를 {owed}번 때려야 하는데 {landed}번"),
            );
        }
    }
}

#[cfg(test)]
mod tests;
