//! 봇 하나에게 보이는 사람과 몬스터. 목록과 이동이 앞뒤가 맞는지 본다.

use std::collections::HashMap;

use protocol::{Move, ServerMsg, channel, dir, player_flag};

use super::audit::is_near;
use super::boss::Lair;
use super::effects::{Effects, Heard};
use super::fight::Fight;
use super::rhythm::Rhythm;
use super::seen::{Beast, Body, Person, Seen};
use super::strike::Cast;
use super::{Finding, Findings, Violation};
use crate::map::Pos;
use crate::rules::{MonsterKind, Rules, first_town, home_of, in_town, zones};

pub const PLAYER_CAP: usize = 50;
pub const MONSTER_CAP: usize = 64;
/// 서버가 데이터그램을 나누는 크기.
const MAX_DATAGRAM: usize = 1100;
/// 이보다 오래된 데이터그램은 근거가 남아 있지 않아 판정하지 않는다.
const JUDGE_TICKS: u32 = 100;
/// 운영자 공지의 이름. 보스 소식에는 이름이 없다.
const NOTICE_NAME: &str = "공지";
/// 죽은 몬스터의 번호가 이 안에 다시 쓰이면 안 된다. 번호는 6만 개쯤 남아 있고 가장 오래된 것부터 쓴다.
const DEAD_ID_TICKS: u32 = 600;

/// 사라진 사람과 나는 마지막으로 본 뒤에 이만큼(칸) 멀어졌을 수 있다.
const STRIDES: u8 = 2;

/// 스트림을 앞지른 데이터그램에서 본 이상한 이동. 스트림이 따라와 이유를 알려 줄 수 있다.
struct Doubt {
    id: u16,
    tick: u32,
    /// 그때까지 받은 스트림의 tick.
    heard: u32,
    finding: Finding,
}

/// 가까이 있다가 아무 소식 없이 보이지 않게 된 사람. 접속을 끊은 것이면 괜찮다.
pub(super) struct Vanished {
    pub id: u16,
    pub tick: u32,
    pub at: Pos,
}

/// 보이는 다른 사람.
#[derive(Debug, Clone, Copy)]
pub struct Neighbor<'v> {
    pub id: u16,
    pub at: Pos,
    pub hp_pct: u8,
    pub name: &'v str,
}

/// 봇 하나에게 보이는 목록.
pub struct View<'a> {
    pub(super) rules: &'a Rules,
    /// 이동이 데이터그램으로 와서 사라질 수 있는지.
    pub(super) lossy: bool,
    self_id: Option<u16>,
    /// 이 화면의 주인이 선 자리.
    me: Pos,
    pub(super) tick: u32,
    pub(super) seen: HashMap<u16, Seen<'a>>,
    /// 나간 id와 그 tick. 늦게 온 데이터그램이 정당한지 가리려고 잠시 기억한다.
    pub(super) gone: HashMap<u16, u32>,
    /// 보이던 사람이 나간 tick들.
    pub(super) vacated: Vec<u32>,
    pub(super) vanished: Vec<Vanished>,
    /// 죽은 몬스터의 id와 그 tick.
    pub(super) dead: HashMap<u16, u32>,
    /// 스트림의 `Enter`보다 먼저 도착한 데이터그램의 이동. 스트림이 그 tick을 지나면 판정한다.
    early: Vec<(u32, u16)>,
    doubts: Vec<Doubt>,
    pub(super) players: usize,
    pub(super) boss: Lair,
}

impl<'a> View<'a> {
    pub fn new(rules: &'a Rules, lossy: bool) -> Self {
        Self {
            rules,
            lossy,
            self_id: None,
            me: (0, 0),
            tick: 0,
            seen: HashMap::new(),
            gone: HashMap::new(),
            vacated: Vec::new(),
            vanished: Vec::new(),
            dead: HashMap::new(),
            early: Vec::new(),
            doubts: Vec::new(),
            players: 0,
            boss: Lair::default(),
        }
    }

    /// 스트림(WebSocket 포함)으로 온 프레임 하나.
    pub fn reliable(&mut self, tick: u32, msgs: &[ServerMsg], out: &mut Findings) {
        out.check(tick >= self.tick, Violation::TickBackwards, || {
            format!("{} 다음에 {tick}", self.tick)
        });
        let mut fight = self.start_fight(tick, msgs);
        self.tick = self.tick.max(tick);

        for msg in msgs {
            fight.check_order(tick, msg, out);
            self.message(tick, msg, &mut fight, out);
        }
        self.settle_fight(tick, fight, out);

        out.check(self.players <= PLAYER_CAP, Violation::PlayerCap, || {
            format!("{}명", self.players)
        });
        let monsters = self.seen.len() - self.players;
        out.check(monsters <= MONSTER_CAP, Violation::MonsterCap, || {
            format!("{monsters}마리")
        });
        // 화면이 가득 차면 먼 사람부터 빠진다.
        if self.is_crowded() {
            self.vanished.retain(|who| who.tick < tick);
        }
        self.judge_early_datagrams(out);
        self.gone
            .retain(|_, left| left.saturating_add(JUDGE_TICKS) >= self.tick);
        // 다시 가득 찼으면 빈자리가 없다.
        let filled = self.players >= PLAYER_CAP;
        self.vacated
            .retain(|left| !filled && left.saturating_add(JUDGE_TICKS) >= self.tick);
        self.dead
            .retain(|_, died| died.saturating_add(DEAD_ID_TICKS) >= self.tick);
    }

    /// 같은 tick의 프레임이 더 올 수 있으니 지나간 tick만 판정한다.
    fn judge_early_datagrams(&mut self, out: &mut Findings) {
        let ready: Vec<_> = self.early.extract_if(.., |(t, _)| *t < self.tick).collect();
        for (tick, id) in ready {
            self.judge_datagram_move(tick, id, out);
        }
        for doubt in self.doubts.extract_if(.., |d| d.tick < self.tick) {
            let explained = self
                .seen
                .get(&doubt.id)
                .is_none_or(|s| s.teleported.max(s.since).max(s.reborn) > doubt.heard);
            if !explained {
                out.add(doubt.finding.kind, doubt.finding.detail);
            }
        }
    }

    /// 데이터그램 하나. 스트림과 순서가 섞이므로 `tick` 시점에 보이던 id인지로 판정한다.
    pub fn datagram(&mut self, size: usize, tick: u32, msgs: &[ServerMsg], out: &mut Findings) {
        let [ServerMsg::Moves { moves }] = msgs else {
            return out.add(Violation::BadDatagram, format!("메시지 {}개", msgs.len()));
        };
        out.check(size <= MAX_DATAGRAM, Violation::BadDatagram, || {
            format!("{size}바이트")
        });
        for m in moves {
            if self.is_self_move(m, tick, out) {
                continue;
            }
            if tick >= self.tick && !self.seen.contains_key(&m.id) {
                self.early.push((tick, m.id));
            } else {
                self.judge_datagram_move(tick, m.id, out);
                self.walk(tick, m, out);
            }
        }
    }

    /// 스트림이 마지막으로 알려 준 tick.
    pub fn tick(&self) -> u32 {
        self.tick
    }

    pub fn self_id(&self) -> Option<u16> {
        self.self_id
    }

    pub fn is_self(&self, id: u16) -> bool {
        self.self_id == Some(id)
    }

    /// 보이는 몬스터의 id, 종류, 자리.
    pub fn monsters(&self) -> impl Iterator<Item = (u16, &'a MonsterKind, Pos)> {
        self.seen.iter().filter_map(|(&id, seen)| match &seen.body {
            Body::Monster(beast) => Some((id, beast.kind?, seen.at)),
            Body::Player(_) => None,
        })
    }

    /// 보이는 몬스터의 자리.
    pub fn monster_at(&self, id: u16) -> Option<Pos> {
        let seen = self.seen.get(&id)?;
        (!seen.body.is_player()).then_some(seen.at)
    }

    /// 보이는 보스의 번호와 자리.
    pub fn boss(&self) -> Option<(u16, Pos)> {
        let mut bosses = self
            .monsters()
            .filter(|(_, kind, _)| self.rules.is_boss(kind));
        bosses.next().map(|(id, _, at)| (id, at))
    }

    /// 보이는 보스의 체력(%).
    pub(super) fn boss_hp(&self) -> Option<u8> {
        let (id, _) = self.boss()?;
        self.seen.get(&id).map(|seen| seen.hp_pct)
    }

    /// 보이는, 살아 있는 사람들.
    pub fn neighbors(&self) -> impl Iterator<Item = Neighbor<'_>> {
        self.seen.iter().filter_map(|(&id, seen)| match &seen.body {
            Body::Player(person) if seen.fallen.is_none() => Some(Neighbor {
                id,
                at: seen.at,
                hp_pct: seen.hp_pct,
                name: &person.name,
            }),
            _ => None,
        })
    }

    /// 가까이 있어도 보이지 않는 사람이 있을 수 있는지. 목록은 0.5초에 한 번만 다시 계산되므로
    /// 몇 명이 막 나가 가득 차지 않았어도 그렇게 본다.
    pub(super) fn is_crowded(&self) -> bool {
        const JUST_LEFT: usize = 5;
        self.players + JUST_LEFT >= PLAYER_CAP
    }

    /// 보이는 몬스터의 종류와 걸려 있는 효과.
    pub(super) fn monster(&self, id: u16) -> Option<(&'a MonsterKind, &Effects)> {
        let seen = self.seen.get(&id)?;
        match &seen.body {
            Body::Monster(beast) => Some((beast.kind?, &seen.effects)),
            Body::Player(_) => None,
        }
    }

    pub(super) fn sees(&self, id: u16) -> bool {
        self.is_self(id) || self.seen.contains_key(&id)
    }

    /// 화면에 보이는 `id`의 자리가 실제와 다를 수 있는 칸. 스트림으로 오면 언제나 정확하다.
    pub(super) fn slack(&self, id: u16) -> u8 {
        match self.seen.get(&id) {
            Some(seen) if self.lossy => seen.body.drift(),
            _ => 0,
        }
    }

    fn message(&mut self, tick: u32, msg: &ServerMsg, fight: &mut Fight, out: &mut Findings) {
        match msg {
            &ServerMsg::Welcome { self_id, x, y, .. } => {
                (self.self_id, self.me) = (Some(self_id), (x, y));
                self.join(tick);
            }
            _ if self.self_id.is_none() => {}
            ServerMsg::EnterPlayer { id, .. } | ServerMsg::EnterMonster { id, .. } => {
                fight.entered.push(*id);
                fight.armed.push(*id);
                self.enter(tick, msg, out);
            }
            &ServerMsg::StepAck { x, y, .. } => self.me = (x, y),
            &ServerMsg::Teleport { id, x, y } if self.is_self(id) => self.me = (x, y),
            &ServerMsg::Teleport { id, x, y } => {
                let carries = |cast: &Cast| {
                    cast.leaps(id, self.rules) || cast.strides(id, (x, y), self.rules)
                };
                let leaps = fight.casts.iter().any(carries);
                self.teleport(tick, id, (x, y), leaps, out);
            }
            ServerMsg::Leave { ids } => {
                for &id in ids {
                    self.leave(tick, id, out);
                }
            }
            ServerMsg::Moves { moves } => {
                for m in moves {
                    if self.is_self_move(m, tick, out) {
                        continue;
                    }
                    if self.seen.contains_key(&m.id) {
                        self.walk(tick, m, out);
                    } else {
                        self.unknown_move(tick, m.id, out);
                    }
                }
            }
            &ServerMsg::SkillFx { src, skill, x, y } => {
                let on = (x, y);
                self.skill_fx(tick, Cast { src, skill, on }, fight, out);
            }
            ServerMsg::Hit { .. } => self.hit(tick, msg, fight, out),
            &ServerMsg::Status {
                id,
                status,
                value,
                ms,
                src,
            } => {
                let heard = Heard {
                    status,
                    value,
                    ms,
                    src,
                };
                self.status(tick, id, heard, fight, out);
            }
            &ServerMsg::Death { id } => self.death(tick, id, fight, out),
            &ServerMsg::LevelUp { id, level } => self.level_up(tick, id, level, out),
            &ServerMsg::Weapon { id, item, plus } => {
                self.weapon(tick, id, (item, plus), fight, out);
            }
            &ServerMsg::Look { id, look } => self.look(tick, id, look, out),
            &ServerMsg::Gear {
                id,
                armor,
                accessory,
            } => self.dress(tick, id, (armor, accessory), fight, out),
            ServerMsg::Reborn { .. } => self.reborn(tick, msg, fight, out),
            ServerMsg::Slam { .. } => self.mark_slam(tick, msg, out),
            ServerMsg::Boss { .. } => self.boss_state(tick, msg, fight, out),
            ServerMsg::Chat {
                channel: channel::NOTICE,
                name,
                ..
            } => {
                fight.boss.news += u32::from(name.is_empty());
                out.check(
                    name.is_empty() || name == NOTICE_NAME,
                    Violation::BadChat,
                    || format!("tick {tick}, 공지의 이름 {name}"),
                );
            }
            ServerMsg::Chat {
                channel: channel::SAY,
                id,
                name,
                ..
            } if !self.is_self(*id) => {
                let known = match self.seen.get(id).map(|seen| &seen.body) {
                    Some(Body::Player(person)) => person.name == *name,
                    _ => false,
                };
                out.check(known, Violation::BadChat, || {
                    format!("tick {tick}, id {id}, 이름 {name}")
                });
            }
            _ => {}
        }
    }

    fn enter(&mut self, tick: u32, msg: &ServerMsg, out: &mut Findings) {
        let (id, at, dir, hp_pct, body, dead) = match *msg {
            ServerMsg::EnterPlayer {
                id,
                x,
                y,
                dir,
                level,
                hp_pct,
                weapon,
                weapon_plus,
                armor,
                accessory,
                flags,
                rebirths,
                step_ms,
                look,
                ref name,
            } => {
                let person = Person {
                    level,
                    rebirths,
                    step_ms,
                    name: name.clone(),
                    item: weapon,
                    plus: weapon_plus,
                    dress: (armor, accessory),
                    look,
                    rhythm: Rhythm::default(),
                };
                self.check_entered(id, &person, out);
                let dead = flags & player_flag::DEAD != 0;
                (id, (x, y), dir, hp_pct, Body::Player(person), dead)
            }
            ServerMsg::EnterMonster {
                id,
                kind,
                x,
                y,
                dir,
                hp_pct,
            } => {
                check_town(tick, id, (x, y), out);
                let known = self.rules.monster(kind);
                out.check(known.is_some(), Violation::UnknownKind, || {
                    format!("id {id}, 몬스터 종류 {kind}")
                });
                let whole = known.filter(|kind| hp_pct == 100 && !self.rules.is_boss(kind));
                let beast = Beast {
                    kind: known,
                    hp: whole.map(|kind| kind.hp),
                    attack_from: 0,
                };
                (id, (x, y), dir, hp_pct, Body::Monster(beast), false)
            }
            _ => return,
        };
        check_dir(tick, id, dir, out);
        out.check(
            hp_pct <= 100 && (hp_pct == 0) == dead,
            Violation::BadHp,
            || format!("id {id}, 체력 {hp_pct}%, 죽음 {dead}"),
        );
        out.check(
            self.dead.remove(&id).is_none(),
            Violation::DeadIdReused,
            || format!("tick {tick}, id {id}"),
        );
        self.players += usize::from(body.is_player());
        let fallen = dead.then_some(tick);
        let previous = self
            .seen
            .insert(id, Seen::new(tick, at, hp_pct, fallen, body));
        if let Some(previous) = &previous {
            self.players -= usize::from(previous.body.is_player());
        }
        out.check(
            previous.is_none() && !self.is_self(id),
            Violation::DuplicateEnter,
            || format!("tick {tick}, id {id}"),
        );
    }

    fn leave(&mut self, tick: u32, id: u16, out: &mut Findings) {
        if let Some(seen) = self.seen.remove(&id) {
            if seen.body.is_player() {
                self.players -= 1;
                self.vacated.push(tick);
                if !self.lossy && is_near(self.me, seen.at, STRIDES) {
                    let at = seen.at;
                    self.vanished.push(Vanished { id, tick, at });
                }
            }
            self.gone.insert(id, tick);
            return;
        }
        let kind = match self.dead.contains_key(&id) {
            true => Violation::LeaveAfterDeath,
            false => Violation::UnknownLeave,
        };
        out.add(kind, format!("tick {tick}, id {id}"));
    }

    /// 부활했거나, 스킬로 뛰어들거나 옮겨 갔거나(`leaps`), 다른 안전지대로 건너갔거나,
    /// 이 틱에 환생해 처음 마을로 돌아갔다. 환생은 어디에 서 있었든 된다.
    fn teleport(&mut self, tick: u32, id: u16, at: Pos, leaps: bool, out: &mut Findings) {
        let Some(seen) = self.seen.get_mut(&id) else {
            return;
        };
        let (from, lossy) = (seen.at, self.lossy);
        let reborn = seen.reborn == tick && first_town().wakes(at);
        let revived = seen.appear(tick, at);
        let mut towns = zones().iter().filter(|zone| zone.safe);
        let ok = match revived {
            true => home_of(from).wakes(at),
            false => {
                leaps || reborn || (lossy || in_town(from)) && towns.any(|town| town.wakes(at))
            }
        };
        out.check(ok, Violation::BadLeap, || {
            format!("tick {tick}, id {id}, {from:?} → {at:?}, 부활 {revived}")
        });
    }

    /// 보이는 대상을 옮긴다. 이미 아는 것보다 오래된 이동은 브라우저처럼 버린다.
    fn walk(&mut self, tick: u32, m: &Move, out: &mut Findings) {
        check_dir(tick, m.id, m.dir, out);
        let Some(seen) = self.seen.get_mut(&m.id).filter(|s| tick >= s.moved) else {
            return;
        };
        let to = (m.x, m.y);
        if !seen.body.is_player() {
            check_town(tick, m.id, to, out);
        }
        let (moved, from) = (seen.moved, seen.at);
        let Some(kind) = seen.walk(tick, to, self.lossy) else {
            return;
        };
        let detail = format!(
            "id {}, tick {moved} {from:?} 다음에 tick {tick} {to:?}",
            m.id
        );
        if tick > self.tick {
            self.doubts.push(Doubt {
                id: m.id,
                tick,
                heard: self.tick,
                finding: Finding { kind, detail },
            });
        } else {
            out.add(kind, detail);
        }
    }

    fn is_self_move(&self, m: &Move, tick: u32, out: &mut Findings) -> bool {
        let is_self = self.is_self(m.id);
        out.check(!is_self, Violation::SelfMove, || format!("tick {tick}"));
        is_self
    }

    fn judge_datagram_move(&self, tick: u32, id: u16, out: &mut Findings) {
        if tick.saturating_add(JUDGE_TICKS) < self.tick {
            return;
        }
        if self.seen.get(&id).is_some_and(|s| s.since <= tick) {
            return;
        }
        // 마지막으로 보이던 때보다 더 앞이면 그 전에도 보였을 수 있어 위반이라고 할 수 없다.
        let last_seen = self.gone.get(&id).max(self.dead.get(&id));
        if last_seen.is_none_or(|&last| tick > last) {
            self.unknown_move(tick, id, out);
        }
    }

    fn unknown_move(&self, tick: u32, id: u16, out: &mut Findings) {
        let kind = match self.dead.contains_key(&id) {
            true => Violation::HeldMove,
            false => Violation::UnknownMove,
        };
        out.add(kind, format!("tick {tick}, id {id}"));
    }
}

fn check_dir(tick: u32, id: u16, dir: u8, out: &mut Findings) {
    out.check(dir <= dir::RIGHT, Violation::ImpossibleMove, || {
        format!("tick {tick}, id {id}, 방향 {dir}")
    });
}

fn check_town(tick: u32, id: u16, at: Pos, out: &mut Findings) {
    out.check(!in_town(at), Violation::MonsterInTown, || {
        format!("tick {tick}, id {id}, {at:?}")
    });
}

#[cfg(test)]
mod tests;
