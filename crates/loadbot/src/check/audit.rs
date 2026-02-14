//! 다른 봇들이 받은 것과 내 화면을 견준다. 온 메시지끼리는 앞뒤가 맞아도 와야 할 것이 오지 않았을 수 있다.

use super::seen::{Body, Seen};
use super::view::{MONSTER_CAP, PLAYER_CAP, View};
use super::{Findings, Violation};
use crate::map::Pos;
use crate::roster::{Peer, Sightings};
use crate::rules::distance;

/// 이만큼 가까운 사람은 반드시 보여야 한다. 서버가 보여 주는 범위(가로 32칸, 세로 16칸)에서
/// 서로 1초 넘게 반대로 걸을 만큼을 뺐다. 목록은 0.5초에 한 번만 다시 계산되기 때문이다.
const NEAR: Pos = (22, 6);
/// 보이는 자리가 실제보다 이만큼(약 2.4초 걸을 거리)까지 뒤처지는 것은 네트워크 탓일 수 있다.
const MAX_DRIFT: u8 = 8;
/// 마지막으로 바뀐 뒤 이만큼 지났으면 모두에게 똑같이 보여야 한다.
/// 데이터그램이 사라졌어도 멈춘 자리는 5틱 뒤에 스트림으로 다시 온다.
const SETTLED_TICKS: u32 = 20;
/// 다른 봇이 이 안에 보고 있던 몬스터는 아직 거기 있는 것으로 본다.
const WATCHED_TICKS: u32 = 10;

impl View<'_> {
    /// `others`는 다른 봇들이 받은 자기 상태, `sightings`는 봇들이 함께 본 몬스터.
    pub fn audit(
        &self,
        me: Pos,
        others: impl Iterator<Item = Peer>,
        sightings: &Sightings,
        out: &mut Findings,
    ) {
        let mut near = 0;
        for peer in others {
            // 부활한 것을 본인보다 내가 먼저 들었을 수 있다.
            let just_left = self
                .gone
                .get(&peer.id)
                .is_some_and(|&t| !self.is_settled(t));
            near += usize::from(is_near(me, peer.at) && !just_left);
            if let Some(seen) = self.seen.get(&peer.id) {
                self.audit_player(&peer, seen, out);
            }
        }
        out.check(
            self.players >= near.min(PLAYER_CAP),
            Violation::HiddenPlayer,
            || format!("가까이 {near}명, 보이는 사람 {}명", self.players),
        );
        for (&id, seen) in &self.seen {
            if !seen.body.is_player() {
                self.audit_monster(id, seen, sightings, out);
                if self.is_settled(seen.since) {
                    sightings.watch(id, self.tick);
                }
            }
        }
        if self.seen.len() - self.players < MONSTER_CAP {
            let hidden = sightings
                .watched(self.tick.saturating_sub(WATCHED_TICKS))
                .filter(|&(id, at)| is_near(me, at) && !self.seen.contains_key(&id));
            for (id, at) in hidden {
                out.add(
                    Violation::HiddenMonster,
                    format!("id {id}, {at:?}, 내 자리 {me:?}"),
                );
            }
        }
    }

    fn audit_player(&self, peer: &Peer, seen: &Seen<'_>, out: &mut Findings) {
        out.check(
            !self.is_settled(seen.since.max(seen.teleported))
                || distance(seen.at, peer.at) <= MAX_DRIFT,
            Violation::WrongPosition,
            || {
                format!(
                    "id {}, 보이는 자리 {:?}, 실제 {:?}",
                    peer.id, seen.at, peer.at
                )
            },
        );
        let Some(real) = peer.vitals.filter(|v| self.is_settled(v.since)) else {
            return;
        };
        let Body::Player(person) = &seen.body else {
            return;
        };
        let shown = (
            person.level,
            seen.hp_pct,
            person.item,
            seen.fallen.is_some(),
        );
        out.check(
            !self.is_settled(seen.changed)
                || shown == (real.level, real.hp_pct, real.weapon, real.dead),
            Violation::WrongVitals,
            || {
                format!(
                    "id {}, 보이는 (레벨, 체력%, 무기, 죽음)은 {shown:?}, 실제 {real:?}",
                    peer.id
                )
            },
        );
    }

    fn audit_monster(&self, id: u16, seen: &Seen<'_>, sightings: &Sightings, out: &mut Findings) {
        if let Some((tick, at)) = sightings.place(id) {
            out.check(
                !self.is_settled(tick) || at == seen.at,
                Violation::WrongPosition,
                || format!("몬스터 {id}, 보이는 자리 {:?}, 실제 {at:?}", seen.at),
            );
        }
        match sightings.hp_pct(id) {
            Some((tick, 0)) if self.is_settled(tick) => {
                out.add(
                    Violation::GhostMonster,
                    format!("id {id}, tick {tick}에 죽음"),
                );
            }
            Some((tick, hp_pct)) if self.is_settled(tick) => {
                out.check(hp_pct == seen.hp_pct, Violation::WrongVitals, || {
                    format!("몬스터 {id}, 보이는 체력 {}%, 실제 {hp_pct}%", seen.hp_pct)
                })
            }
            _ => {}
        }
    }

    fn is_settled(&self, changed: u32) -> bool {
        changed.saturating_add(SETTLED_TICKS) <= self.tick
    }

    /// `tick`에 바뀐 몬스터를 다른 봇들과 맞춰 보도록 적고, 처음으로 알린 죽음의 수를 돌려준다.
    pub fn publish(&self, tick: u32, sightings: &Sightings) -> u64 {
        for (&id, seen) in &self.seen {
            if !seen.body.is_player() {
                if seen.moved == tick {
                    sightings.stood(id, tick, seen.at);
                }
                if seen.changed == tick {
                    sightings.had(id, tick, seen.hp_pct);
                }
            }
        }
        let died = self.dead.iter().filter(|&(_, died)| *died == tick);
        died.filter(|&(&id, _)| sightings.had(id, tick, 0)).count() as u64
    }
}

fn is_near(me: Pos, at: Pos) -> bool {
    at.0.abs_diff(me.0) <= NEAR.0 && at.1.abs_diff(me.1) <= NEAR.1
}

#[cfg(test)]
mod tests;
