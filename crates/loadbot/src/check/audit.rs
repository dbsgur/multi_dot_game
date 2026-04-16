//! 다른 봇들이 받은 것과 내 화면을 견준다. 온 메시지끼리는 앞뒤가 맞아도 와야 할 것이 오지 않았을 수 있다.

use super::seen::{Beast, Body, Seen};
use super::view::{MONSTER_CAP, PLAYER_CAP, Vanished, View};
use super::{Findings, Violation};
use crate::map::{Pos, square};
use crate::roster::{Peer, PeerVitals, Sightings};
use crate::rules::{apart, ceil, distance, is_quiet, zone_at};

/// 서버가 보여 주는 범위.
const SIGHT: (u8, u8) = (32, 16);
/// 목록은 0.5초에 한 번만 다시 계산되고 소식은 늦게 온다. 그사이 서로 반대로 이만큼(ms) 걸었을 수 있다.
const APART_MS: u16 = 1000;
/// 느린 사람끼리도 범위에서 이만큼(칸)은 뺀다.
const LEAST_MARGIN: u8 = 10;
/// 몬스터의 가장 빠른 걸음.
const MONSTER_STEP_MS: u16 = 300;
/// 나간 사람의 자리는 다음에 목록을 다시 셀 때 채워진다. 0.5초에 한 번이고, 넉넉히 두 배를 준다.
const REFILL_TICKS: u32 = 10;
/// 마지막으로 바뀐 뒤 이만큼 지났으면 모두에게 똑같이 보여야 한다.
/// 데이터그램이 사라졌어도 멈춘 자리는 5틱 뒤에 스트림으로 다시 온다.
const SETTLED_TICKS: u32 = 20;
/// 사라진 사람이 아직 접속해 있는지 이만큼은 기다려 본다. 갑자기 옮겨진 봇은 5초 동안 명단에 없다.
const MISSED_TICKS: u32 = 150;
/// 다른 봇이 이 안에 보고 있던 몬스터는 아직 거기 있는 것으로 본다.
const WATCHED_TICKS: u32 = 10;
/// 한가한 몬스터는 나온 자리에서 이만큼(칸) 안을 어슬렁거린다.
const WANDER: u8 = 3;
/// 한 자리에 이만큼 서 있고 이 안(칸)에 사람이 없으면 쫓거나 돌아가는 중이 아니다.
const IDLE_TICKS: u32 = 50;
const NOTICE: u8 = 8;

/// 다른 봇이 받은 것과 정말로 견준 횟수. 아무도 만나지 않으면 위반도 나올 수 없다.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Compared {
    /// 내게 보여야 할 만큼 가까운 사람.
    pub people: u64,
    /// 보이는 자리를 본인의 자리와 견준 사람.
    pub places: u64,
    /// 다른 봇이 보고 있고 내게도 보여야 할 만큼 가까운 몬스터.
    pub monsters: u64,
}

impl View<'_> {
    /// 한 칸에 `step_ms`가 걸리는 내가 `me`에 있다. `others`는 다른 봇들이 받은 자기 상태,
    /// `sightings`는 봇들이 함께 본 몬스터.
    pub fn audit(
        &mut self,
        (me, step_ms): (Pos, u16),
        others: impl Iterator<Item = Peer>,
        sightings: &Sightings,
        out: &mut Findings,
    ) -> Compared {
        // 내가 본 것을 적기 전에 꺼내야 다른 봇이 본 것만 남는다.
        let watched: Vec<_> = sightings
            .watched(self.tick.saturating_sub(WATCHED_TICKS))
            .collect();
        let mut compared = Compared::default();
        let mut near = 0;
        let mut vanished = std::mem::take(&mut self.vanished);
        let mut bots = Vec::new();
        for peer in others {
            bots.push(peer.at);
            for Vanished { id, tick, at } in vanished.extract_if(.., |who| who.id == peer.id) {
                let wrong = format!(
                    "tick {tick}, id {id}, {at:?}에 있던 사람이 지금은 {:?}에",
                    peer.at
                );
                out.add(Violation::Vanished, wrong);
            }
            // 부활한 것을 본인보다 내가 먼저 들었을 수 있다.
            let just_left = self
                .gone
                .get(&peer.id)
                .is_some_and(|&t| !self.is_settled(t));
            let must_see = is_near(me, peer.at, margin(step_ms, peer.step_ms));
            near += usize::from(must_see && !just_left);
            if let Some(seen) = self.seen.get(&peer.id) {
                compared.places += u64::from(self.is_steady(seen));
                self.audit_player(&peer, seen, out);
            }
        }
        vanished.retain(|who| who.tick.saturating_add(MISSED_TICKS) >= self.tick);
        self.vanished = vanished;
        compared.people = near as u64;
        // 가득 찼을 때 나간 사람의 자리는 잠시 비어 있다.
        let refills = |&&left: &&u32| left.saturating_add(REFILL_TICKS) > self.tick;
        let vacant = self.vacated.iter().filter(refills).count();
        let shown = PLAYER_CAP.saturating_sub(vacant);
        out.check(
            self.players >= near.min(shown),
            Violation::HiddenPlayer,
            || {
                let seen = self.players;
                format!("가까이 {near}명, 보이는 사람 {seen}명, 방금 나간 사람 {vacant}명")
            },
        );
        for (&id, seen) in &self.seen {
            if !seen.body.is_player() {
                self.audit_monster(id, seen, sightings, out);
                self.audit_home(me, &bots, id, seen, out);
                if self.is_settled(seen.since) {
                    sightings.watch(id, self.tick);
                }
            }
        }
        if self.seen.len() - self.players < MONSTER_CAP {
            let margin = margin(step_ms, MONSTER_STEP_MS);
            for (id, at) in watched {
                if is_near(me, at, margin) {
                    compared.monsters += 1;
                    out.check(
                        self.seen.contains_key(&id),
                        Violation::HiddenMonster,
                        || format!("id {id}, {at:?}, 내 자리 {me:?}"),
                    );
                }
            }
        }
        compared
    }

    fn audit_player(&self, peer: &Peer, seen: &Seen<'_>, out: &mut Findings) {
        out.check(
            !self.is_steady(seen) || distance(seen.at, peer.at) <= seen.body.drift(),
            Violation::WrongPosition,
            || {
                format!(
                    "id {}, 보이는 자리 {:?}, 실제 {:?}",
                    peer.id, seen.at, peer.at
                )
            },
        );
        let Body::Player(person) = &seen.body else {
            return;
        };
        if let Some(real) = peer.look.filter(|real| self.is_settled(real.since)) {
            out.check(
                !self.is_settled(seen.changed) || person.look == real.look,
                Violation::BadLook,
                || {
                    let (shown, real) = (person.look, real.look);
                    format!("id {}, 보이는 겉모습 {shown:#x}, 실제 {real:#x}", peer.id)
                },
            );
        }
        if let Some(real) = peer.dress.filter(|real| self.is_settled(real.since)) {
            out.check(
                !self.is_settled(seen.changed) || person.dress == real.worn,
                Violation::WrongDress,
                || {
                    let (shown, real) = (person.dress, real.worn);
                    format!("id {}, 보이는 장비 {shown:?}, 실제 {real:?}", peer.id)
                },
            );
        }
        let Some(real) = peer.vitals.filter(|v| self.is_settled(v.since)) else {
            return;
        };
        let shown = PeerVitals {
            level: person.level,
            rebirths: person.rebirths,
            speed: self
                .rules
                .speed_of(person.step_ms)
                .map_or(0, |speed| speed as u8),
            hp_pct: seen.hp_pct,
            weapon: person.item,
            dead: seen.fallen.is_some(),
            since: real.since,
        };
        out.check(
            !self.is_settled(seen.changed) || shown.packed() == real.packed(),
            Violation::WrongVitals,
            || format!("id {}, 보이는 것 {shown:?}, 실제 {real:?}", peer.id),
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

    /// 한가한 몬스터는 제 구역에서, 몬스터를 놓지 않는 곳을 피해 지낸다. 사람을 쫓을 때만 벗어난다.
    /// 몬스터는 보여도 그 옆에서 맞고 있는 사람은 내 화면 밖일 수 있어 `bots`의 자리도 본다.
    fn audit_home(&self, me: Pos, bots: &[Pos], id: u16, seen: &Seen<'_>, out: &mut Findings) {
        let Body::Monster(Beast {
            kind: Some(kind), ..
        }) = &seen.body
        else {
            return;
        };
        let is_idle = seen.hp_pct == 100
            && seen.moved.saturating_add(IDLE_TICKS) <= self.tick
            && !seen.effects.is_rooted(self.tick);
        let people = self.seen.values().filter(|other| other.body.is_player());
        let mut people = people.map(|other| other.at).chain(bots.iter().copied());
        let is_alone = distance(me, seen.at) > NOTICE
            && !self.is_crowded()
            && people.all(|at| distance(at, seen.at) > NOTICE);
        if self.rules.is_boss(kind) || !is_idle || !is_alone {
            return;
        }
        let lives = |at| zone_at(at).is_some_and(|zone| zone.id == kind.zone) && !is_quiet(at);
        out.check(
            square(seen.at, WANDER).flatten().any(lives),
            Violation::StrayMonster,
            || {
                let (kind, zone) = (kind.id, kind.zone);
                format!(
                    "id {id}, {zone}번 구역에 사는 {kind}번 몬스터가 {:?}에",
                    seen.at
                )
            },
        );
    }

    /// 나타난 지 오래되어 자리를 견줄 수 있는지.
    fn is_steady(&self, seen: &Seen<'_>) -> bool {
        self.is_settled(seen.since.max(seen.teleported))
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

/// 이만큼(칸)은 서로 멀어졌을 수 있다.
fn margin(mine: u16, theirs: u16) -> u8 {
    let walked = |step_ms: u16| f64::from(APART_MS) / f64::from(step_ms.max(1));
    ceil(walked(mine) + walked(theirs)).clamp(LEAST_MARGIN.into(), SIGHT.0.into()) as u8
}

/// 반드시 보여야 할 만큼 가까운지.
pub(super) fn is_near(me: Pos, at: Pos, margin: u8) -> bool {
    let within = |off: u8, sight: u8| sight.checked_sub(margin).is_some_and(|near| off <= near);
    let (dx, dy) = apart(me, at);
    within(dx, SIGHT.0) && within(dy, SIGHT.1)
}

#[cfg(test)]
mod tests;
