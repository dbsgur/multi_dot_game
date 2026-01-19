//! 서버가 프로토콜의 약속을 지키는지 봇마다 검사한다. 여기서 나온 위반은 모두 서버 버그다.

mod vitals;

use std::collections::HashMap;

use protocol::{Move, ServerMsg, dir, hit_kind, player_flag, status};
use serde::Serialize;

use crate::map::Pos;
use crate::roster::{Peer, Sightings};
use crate::rules::{MAX_LEVEL, MonsterKind, Rules, TICK_MS, distance, in_town};

pub use vitals::{OwnStats, Vitals};

pub const PLAYER_CAP: usize = 50;
const MONSTER_CAP: usize = 64;
/// 서버가 데이터그램을 나누는 크기.
const MAX_DATAGRAM: usize = 1100;
/// 이보다 오래된 데이터그램은 근거가 남아 있지 않아 판정하지 않는다.
const JUDGE_TICKS: u32 = 100;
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
/// 죽은 몬스터의 번호가 이 안에 다시 쓰이면 안 된다. 번호는 6만 개쯤 남아 있고 가장 오래된 것부터 쓴다.
const DEAD_ID_TICKS: u32 = 600;

macro_rules! violations {
    ($($name:ident => $label:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Violation { $($name),* }

        impl Violation {
            pub const ALL: &[Self] = &[$(Self::$name),*];

            pub fn label(self) -> &'static str {
                match self { $(Self::$name => $label),* }
            }
        }
    };
}

violations! {
    Decode => "해석할 수 없는 프레임",
    WelcomeOrder => "Welcome, Stats로 시작하지 않거나 Welcome이 두 번 옴",
    TickBackwards => "스트림의 tick이 거꾸로 감",
    UnknownMove => "보이지 않는 id의 이동",
    ImpossibleMove => "없는 방향이거나 걸어서 갈 수 없는 자리",
    HeldMove => "죽었거나 얼어붙은 캐릭터의 이동",
    HiddenPlayer => "가까이 있는 사람이 보이지 않음",
    HiddenMonster => "가까이 있는 몬스터가 보이지 않음",
    WrongPosition => "보이는 자리가 실제 자리와 다름",
    WrongVitals => "보이는 레벨, 체력, 생사가 실제와 다름",
    GhostMonster => "다른 봇이 죽은 것을 본 몬스터가 남아 있음",
    SelfMove => "자기 자신의 이동",
    DuplicateEnter => "이미 보이는 id의 Enter",
    UnknownLeave => "보이지 않는 id의 Leave",
    LeaveAfterDeath => "Death로 끝난 몬스터의 Leave",
    DeadIdReused => "죽은 몬스터의 번호로 다시 나타남",
    PlayerCap => "보이는 플레이어가 50명을 넘음",
    MonsterCap => "보이는 몬스터가 64마리를 넘음",
    MonsterInTown => "마을 안의 몬스터",
    NotYet => "이번 단계에 없는 보스, 장비, 골드, 물약",
    BadDatagram => "데이터그램이 Moves 하나가 아니거나 1,100바이트를 넘음",
    CombatOrder => "전투 메시지의 순서가 다름",
    UnseenCombat => "보이는 캐릭터와 상관없는 전투 메시지",
    BadHit => "있을 수 없는 Hit",
    BadHp => "체력 비율이 범위를 벗어나거나 피해량과 맞지 않음",
    UnknownDeath => "보이지 않거나 이미 죽은 캐릭터의 Death",
    DeathMismatch => "체력을 0으로 만든 Hit과 Death가 짝이 맞지 않음",
    MissingStats => "내 값이 바뀌었는데 Stats가 오지 않음",
    BadStats => "Stats가 규칙으로 계산한 능력치나 최대치와 다름",
    LostProgress => "레벨이나 경험치가 이유 없이 바뀜",
    UnexplainedVitals => "체력이나 마력이 이유 없이 바뀜",
    UnexpectedReject => "거절될 이유가 없는 요청의 거절",
    UnexpectedAck => "보낸 순서와 다른 StepAck",
    AckPosition => "받아들인 이동의 좌표가 예측과 다름",
    AckTimeout => "5초 안에 오지 않은 StepAck",
    ReviveTimeout => "죽고 5초 안에 부활하지 않음",
    UnexpectedPong => "보낸 적 없는 값의 Pong",
    PongTimeout => "5초 안에 오지 않은 Pong",
}

#[derive(Debug)]
pub struct Finding {
    pub kind: Violation,
    pub detail: String,
}

impl Finding {
    pub fn new(kind: Violation, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }
}

enum Body<'a> {
    Player {
        level: u8,
        dead: bool,
    },
    Monster {
        kind: Option<&'a MonsterKind>,
        /// 피해량을 빼 가며 센 체력. 다친 채로 나타났으면 모른다.
        hp: Option<u32>,
    },
}

impl Body<'_> {
    /// 한 칸을 걷는 데 걸리는 틱과, 늦게 온 요청이라 앞당겨 걸을 수 있는 틱.
    fn pace(&self) -> (i64, i64) {
        match self {
            Self::Player { .. } => (3, 3),
            Self::Monster { kind, .. } => (kind.map_or(0, |k| i64::from(k.move_ticks)), 0),
        }
    }
}

struct Seen<'a> {
    since: u32,
    at: Pos,
    /// `at`을 알려 준 tick.
    moved: u32,
    /// 마지막 걸음을 아무리 빨라도 이때부터 디딜 수 있었다.
    earliest: i64,
    /// 걷지 않고 자리가 바뀐 마지막 tick.
    teleported: u32,
    hp_pct: u8,
    /// 레벨, 체력, 생사가 마지막으로 바뀐 tick.
    changed: u32,
    /// 두 tick 사이(양 끝 제외)에는 자리가 바뀌면 안 된다.
    held: Option<(u32, u32)>,
    body: Body<'a>,
}

/// 스트림을 앞지른 데이터그램에서 본 이상한 이동. 스트림이 따라와 이유를 알려 줄 수 있다.
struct Doubt {
    id: u16,
    tick: u32,
    /// 그때까지 받은 스트림의 tick.
    heard: u32,
    finding: Finding,
}

/// 프레임 하나 안의 전투 메시지를 서로 맞춰 본다.
#[derive(Default)]
struct Fight {
    order: u8,
    /// 체력이 0이 된 `Hit`을 받았고 아직 `Death`가 오지 않은 대상.
    fallen: Vec<u16>,
    /// 보이지 않는 곳에서 스킬을 쓴 사람.
    unseen_casters: Vec<u16>,
    /// 보이는 대상을 때리거나 회복시킨 쪽.
    sources: Vec<u16>,
}

/// 봇 하나에게 보이는 목록.
pub struct View<'a> {
    rules: &'a Rules,
    /// 이동이 데이터그램으로 와서 사라질 수 있는지.
    lossy: bool,
    self_id: Option<u16>,
    tick: u32,
    seen: HashMap<u16, Seen<'a>>,
    /// 나간 id와 그 tick. 늦게 온 데이터그램이 정당한지 가리려고 잠시 기억한다.
    gone: HashMap<u16, u32>,
    /// 죽은 몬스터의 id와 그 tick.
    dead: HashMap<u16, u32>,
    /// 스트림의 `Enter`보다 먼저 도착한 데이터그램의 이동. 스트림이 그 tick을 지나면 판정한다.
    early: Vec<(u32, u16)>,
    doubts: Vec<Doubt>,
    players: usize,
}

impl<'a> View<'a> {
    pub fn new(rules: &'a Rules, lossy: bool) -> Self {
        Self {
            rules,
            lossy,
            self_id: None,
            tick: 0,
            seen: HashMap::new(),
            gone: HashMap::new(),
            dead: HashMap::new(),
            early: Vec::new(),
            doubts: Vec::new(),
            players: 0,
        }
    }

    /// 스트림(WebSocket 포함)으로 온 프레임 하나.
    pub fn reliable(&mut self, tick: u32, msgs: &[ServerMsg], out: &mut Vec<Finding>) {
        if tick < self.tick {
            out.push(Finding::new(
                Violation::TickBackwards,
                format!("{} 다음에 {tick}", self.tick),
            ));
        }
        self.tick = self.tick.max(tick);

        let mut fight = Fight::default();
        let mut after_welcome = false;
        for msg in msgs {
            let is_stats = matches!(msg, ServerMsg::Stats { .. });
            if after_welcome && !is_stats {
                out.push(Finding::new(
                    Violation::WelcomeOrder,
                    format!("Welcome 다음에 {msg:?}"),
                ));
            }
            // 들어오자마자 받는 Stats는 전투와 상관이 없다.
            if !(after_welcome && is_stats) {
                fight.check_order(tick, msg, out);
            }
            after_welcome = matches!(msg, ServerMsg::Welcome { .. });
            self.message(tick, msg, &mut fight, out);
        }
        if after_welcome {
            out.push(Finding::new(
                Violation::WelcomeOrder,
                "Welcome 다음에 Stats가 없음",
            ));
        }
        self.settle_fight(tick, fight, out);

        if self.players > PLAYER_CAP {
            out.push(Finding::new(
                Violation::PlayerCap,
                format!("{}명", self.players),
            ));
        }
        let monsters = self.seen.len() - self.players;
        if monsters > MONSTER_CAP {
            out.push(Finding::new(
                Violation::MonsterCap,
                format!("{monsters}마리"),
            ));
        }

        // 같은 tick의 프레임이 더 올 수 있으니 지나간 tick만 판정한다.
        let ready: Vec<_> = self.early.extract_if(.., |(t, _)| *t < self.tick).collect();
        for (tick, id) in ready {
            self.judge_datagram_move(tick, id, out);
        }
        for doubt in self.doubts.extract_if(.., |d| d.tick < self.tick) {
            let explained = self
                .seen
                .get(&doubt.id)
                .is_none_or(|s| s.teleported.max(s.since) > doubt.heard);
            if !explained {
                out.push(doubt.finding);
            }
        }
        self.gone
            .retain(|_, left| left.saturating_add(JUDGE_TICKS) >= self.tick);
        self.dead
            .retain(|_, died| died.saturating_add(DEAD_ID_TICKS) >= self.tick);
    }

    /// 데이터그램 하나. 스트림과 순서가 섞이므로 `tick` 시점에 보이던 id인지로 판정한다.
    pub fn datagram(&mut self, size: usize, tick: u32, msgs: &[ServerMsg], out: &mut Vec<Finding>) {
        let [ServerMsg::Moves { moves }] = msgs else {
            out.push(Finding::new(
                Violation::BadDatagram,
                format!("메시지 {}개", msgs.len()),
            ));
            return;
        };
        if size > MAX_DATAGRAM {
            out.push(Finding::new(
                Violation::BadDatagram,
                format!("{size}바이트"),
            ));
        }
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

    /// 온 메시지끼리는 앞뒤가 맞아도 와야 할 것이 오지 않았을 수 있다.
    /// `others`는 다른 봇들이 받은 자기 상태, `sightings`는 봇들이 함께 본 몬스터.
    pub fn audit(
        &self,
        me: Pos,
        others: impl Iterator<Item = Peer>,
        sightings: &Sightings,
        out: &mut Vec<Finding>,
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
        if self.players < near.min(PLAYER_CAP) {
            out.push(Finding::new(
                Violation::HiddenPlayer,
                format!("가까이 {near}명, 보이는 사람 {}명", self.players),
            ));
        }
        for (&id, seen) in &self.seen {
            if matches!(seen.body, Body::Monster { .. }) {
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
                out.push(Finding::new(
                    Violation::HiddenMonster,
                    format!("id {id}, {at:?}, 내 자리 {me:?}"),
                ));
            }
        }
    }

    fn audit_player(&self, peer: &Peer, seen: &Seen<'_>, out: &mut Vec<Finding>) {
        if self.is_settled(seen.since.max(seen.teleported))
            && distance(seen.at, peer.at) > MAX_DRIFT
        {
            out.push(Finding::new(
                Violation::WrongPosition,
                format!(
                    "id {}, 보이는 자리 {:?}, 실제 {:?}",
                    peer.id, seen.at, peer.at
                ),
            ));
        }
        let Some(real) = peer.vitals.filter(|v| self.is_settled(v.since)) else {
            return;
        };
        let Body::Player { level, dead } = seen.body else {
            return;
        };
        if self.is_settled(seen.changed)
            && (level, seen.hp_pct, dead) != (real.level, real.hp_pct, real.dead)
        {
            out.push(Finding::new(
                Violation::WrongVitals,
                format!(
                    "id {}, 보이는 것은 레벨 {level}, 체력 {}%, 죽음 {dead}, 실제 {real:?}",
                    peer.id, seen.hp_pct
                ),
            ));
        }
    }

    fn audit_monster(
        &self,
        id: u16,
        seen: &Seen<'_>,
        sightings: &Sightings,
        out: &mut Vec<Finding>,
    ) {
        if let Some((tick, at)) = sightings.place(id)
            && self.is_settled(tick)
            && at != seen.at
        {
            out.push(Finding::new(
                Violation::WrongPosition,
                format!("몬스터 {id}, 보이는 자리 {:?}, 실제 {at:?}", seen.at),
            ));
        }
        match sightings.hp_pct(id) {
            Some((tick, hp_pct)) if self.is_settled(tick) => {
                if hp_pct == 0 {
                    out.push(Finding::new(
                        Violation::GhostMonster,
                        format!("id {id}, tick {tick}에 죽음"),
                    ));
                } else if hp_pct != seen.hp_pct {
                    out.push(Finding::new(
                        Violation::WrongVitals,
                        format!("몬스터 {id}, 보이는 체력 {}%, 실제 {hp_pct}%", seen.hp_pct),
                    ));
                }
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
            if matches!(seen.body, Body::Monster { .. }) {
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

    pub fn self_id(&self) -> Option<u16> {
        self.self_id
    }

    pub fn is_self(&self, id: u16) -> bool {
        self.self_id == Some(id)
    }

    /// 보이는 몬스터의 id, 종류, 자리.
    pub fn monsters(&self) -> impl Iterator<Item = (u16, &'a MonsterKind, Pos)> {
        self.seen.iter().filter_map(|(&id, seen)| match seen.body {
            Body::Monster { kind, .. } => Some((id, kind?, seen.at)),
            Body::Player { .. } => None,
        })
    }

    /// 보이는 몬스터의 자리.
    pub fn monster_at(&self, id: u16) -> Option<Pos> {
        let seen = self.seen.get(&id)?;
        matches!(seen.body, Body::Monster { .. }).then_some(seen.at)
    }

    fn sees(&self, id: u16) -> bool {
        self.is_self(id) || self.seen.contains_key(&id)
    }

    fn is_player(&self, id: u16) -> bool {
        let is_player = |seen: &Seen<'_>| matches!(seen.body, Body::Player { .. });
        self.is_self(id) || self.seen.get(&id).is_some_and(is_player)
    }

    fn message(&mut self, tick: u32, msg: &ServerMsg, fight: &mut Fight, out: &mut Vec<Finding>) {
        match msg {
            ServerMsg::Kick { .. } => return,
            ServerMsg::Welcome { self_id, .. } => {
                if self.self_id.replace(*self_id).is_some() {
                    out.push(Finding::new(Violation::WelcomeOrder, "두 번째 Welcome"));
                }
                return;
            }
            _ if self.self_id.is_none() => {
                out.push(Finding::new(Violation::WelcomeOrder, format!("{msg:?}")));
                return;
            }
            _ => {}
        }
        match msg {
            &ServerMsg::EnterPlayer {
                id,
                x,
                y,
                dir,
                level,
                hp_pct,
                weapon,
                flags,
                ..
            } => {
                check_dir(tick, id, dir, out);
                if weapon != 0 {
                    out.push(Finding::new(
                        Violation::NotYet,
                        format!("id {id}, 무기 {weapon}"),
                    ));
                }
                if !(1..=MAX_LEVEL).contains(&level) {
                    out.push(Finding::new(
                        Violation::LostProgress,
                        format!("id {id}, 레벨 {level}"),
                    ));
                }
                let dead = flags & player_flag::DEAD != 0;
                if hp_pct > 100 || (hp_pct == 0) != dead {
                    out.push(Finding::new(
                        Violation::BadHp,
                        format!("id {id}, 체력 {hp_pct}%, 죽음 {dead}"),
                    ));
                }
                let body = Body::Player { level, dead };
                self.enter(tick, id, (x, y), hp_pct, body, out);
            }
            &ServerMsg::EnterMonster {
                id,
                kind,
                x,
                y,
                dir,
                hp_pct,
            } => {
                check_dir(tick, id, dir, out);
                if !(1..=100).contains(&hp_pct) {
                    out.push(Finding::new(
                        Violation::BadHp,
                        format!("몬스터 {id}, 체력 {hp_pct}%"),
                    ));
                }
                check_town(tick, id, (x, y), out);
                let known = self.rules.monster(kind);
                if known.is_none() {
                    out.push(Finding::new(
                        Violation::NotYet,
                        format!("id {id}, 몬스터 종류 {kind}"),
                    ));
                }
                let body = Body::Monster {
                    kind: known,
                    hp: known.filter(|_| hp_pct == 100).map(|k| k.hp),
                };
                self.enter(tick, id, (x, y), hp_pct, body, out);
            }
            &ServerMsg::Teleport { id, x, y } => self.teleport(tick, id, (x, y)),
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
                        out.push(self.unknown_move(tick, m.id));
                    }
                }
            }
            &ServerMsg::SkillFx { src, .. } => {
                if !self.sees(src) {
                    fight.unseen_casters.push(src);
                }
            }
            ServerMsg::Hit { .. } => self.hit(tick, msg, fight, out),
            &ServerMsg::Status { id, status, ms } => {
                if !self.sees(id) {
                    out.push(Finding::new(
                        Violation::UnseenCombat,
                        format!("tick {tick}, {msg:?}"),
                    ));
                }
                if status == status::FROZEN
                    && let Some(seen) = self.seen.get_mut(&id)
                {
                    seen.held = Some((tick, tick + u32::from(ms) / TICK_MS));
                }
            }
            &ServerMsg::Death { id } => self.death(tick, id, fight, out),
            &ServerMsg::LevelUp { id, level } => self.level_up(tick, id, level, out),
            ServerMsg::Boss { .. }
            | ServerMsg::Inventory { .. }
            | ServerMsg::Loot { .. }
            | ServerMsg::Enhanced { .. } => {
                out.push(Finding::new(Violation::NotYet, format!("{msg:?}")));
            }
            _ => {}
        }
    }

    fn hit(&mut self, tick: u32, msg: &ServerMsg, fight: &mut Fight, out: &mut Vec<Finding>) {
        let &ServerMsg::Hit {
            src,
            dst,
            amount,
            kind,
            hp_pct,
        } = msg
        else {
            return;
        };
        if self.sees(dst) {
            fight.sources.push(src);
            if hp_pct == 0 {
                fight.fallen.push(dst);
            }
        } else if !self.sees(src) {
            out.push(Finding::new(
                Violation::UnseenCombat,
                format!("tick {tick}, {msg:?}"),
            ));
        }

        let heal = kind == hit_kind::HEAL;
        let from_the_dead = match self.seen.get(&src) {
            Some(seen) => {
                matches!(seen.body, Body::Player { dead: true, .. }) && tick > seen.changed
            }
            None => self.dead.get(&src).is_some_and(|&died| tick > died),
        };
        let duel = !heal && self.is_player(src) && self.is_player(dst);
        if kind > hit_kind::HEAL || (amount == 0 && !heal) || duel || from_the_dead {
            out.push(Finding::new(
                Violation::BadHit,
                format!("tick {tick}, {msg:?}"),
            ));
        }
        if hp_pct > 100 || (heal && hp_pct == 0) {
            out.push(Finding::new(
                Violation::BadHp,
                format!("tick {tick}, {msg:?}"),
            ));
        }

        let Some(seen) = self.seen.get_mut(&dst) else {
            return;
        };
        match &mut seen.body {
            Body::Player { dead: true, .. } => out.push(Finding::new(
                Violation::BadHit,
                format!("tick {tick}, 이미 죽은 대상, {msg:?}"),
            )),
            Body::Player { .. } => {}
            Body::Monster { kind, hp } => {
                let rises = hp_pct > seen.hp_pct;
                let expected = kind.zip(*hp).map(|(kind, left)| {
                    let left = if heal {
                        (left + u32::from(amount)).min(kind.hp)
                    } else {
                        left.saturating_sub(u32::from(amount))
                    };
                    (left, (left * 100 / kind.hp) as u8)
                });
                // 퍼센트로 줄이며 버린 만큼은 다를 수 있다.
                let differs = expected.is_some_and(|(_, pct)| pct.abs_diff(hp_pct) > 2);
                if differs || (hp_pct != seen.hp_pct && rises != heal) {
                    out.push(Finding::new(
                        Violation::BadHp,
                        format!("tick {tick}, 몬스터 체력 {}% 다음에 {msg:?}", seen.hp_pct),
                    ));
                }
                *hp = if hp_pct == 100 {
                    kind.map(|k| k.hp)
                } else {
                    expected.filter(|_| !differs).map(|(left, _)| left)
                };
            }
        }
        (seen.hp_pct, seen.changed) = (hp_pct, tick);
    }

    fn death(&mut self, tick: u32, id: u16, fight: &mut Fight, out: &mut Vec<Finding>) {
        let mut known = true;
        match self.seen.get_mut(&id) {
            Some(seen) => match &mut seen.body {
                Body::Player { dead, .. } => {
                    known = !std::mem::replace(dead, true);
                    (seen.hp_pct, seen.changed) = (0, tick);
                    seen.held = Some((tick, u32::MAX));
                }
                Body::Monster { .. } => {
                    self.seen.remove(&id);
                    self.dead.insert(id, tick);
                }
            },
            None => known = self.is_self(id),
        }
        if !known {
            out.push(Finding::new(
                Violation::UnknownDeath,
                format!("tick {tick}, id {id}"),
            ));
        }
        match fight.fallen.iter().position(|&fallen| fallen == id) {
            Some(at) => _ = fight.fallen.swap_remove(at),
            None if known => out.push(Finding::new(
                Violation::DeathMismatch,
                format!("tick {tick}, id {id}, 체력이 0이 된 적 없음"),
            )),
            None => {}
        }
    }

    fn level_up(&mut self, tick: u32, id: u16, level: u8, out: &mut Vec<Finding>) {
        if self.is_self(id) {
            return;
        }
        let Some(Seen {
            body: Body::Player { level: shown, .. },
            changed,
            ..
        }) = self.seen.get_mut(&id)
        else {
            out.push(Finding::new(
                Violation::UnseenCombat,
                format!("tick {tick}, id {id}, 레벨 {level}"),
            ));
            return;
        };
        *changed = tick;
        let before = std::mem::replace(shown, level);
        if level <= before || level > MAX_LEVEL {
            out.push(Finding::new(
                Violation::LostProgress,
                format!("tick {tick}, id {id}, 레벨 {before} → {level}"),
            ));
        }
    }

    fn teleport(&mut self, tick: u32, id: u16, at: Pos) {
        let Some(seen) = self.seen.get_mut(&id) else {
            return;
        };
        seen.teleported = tick;
        // 부활한 뒤의 걸음이 데이터그램으로 먼저 와 있을 수 있다.
        if tick >= seen.moved {
            (seen.at, seen.moved) = (at, tick);
            seen.earliest = i64::from(tick) - seen.body.pace().0;
        }
        if let Body::Player { dead, .. } = &mut seen.body
            && std::mem::take(dead)
        {
            (seen.hp_pct, seen.changed) = (100, tick);
            seen.held = None;
        }
    }

    /// 보이는 대상을 옮긴다. 이미 아는 것보다 오래된 이동은 브라우저처럼 버린다.
    fn walk(&mut self, tick: u32, m: &Move, out: &mut Vec<Finding>) {
        check_dir(tick, m.id, m.dir, out);
        let Some(seen) = self.seen.get_mut(&m.id).filter(|s| tick >= s.moved) else {
            return;
        };
        if matches!(seen.body, Body::Monster { .. }) {
            check_town(tick, m.id, (m.x, m.y), out);
        }
        let steps = i64::from(seen.at.0.abs_diff(m.x)) + i64::from(seen.at.1.abs_diff(m.y));
        let too_fast = steps > 0 && {
            let (pace, slack) = seen.body.pace();
            // 앞선 걸음 뒤로 한 칸마다 `pace`틱이 지나야 하고, 첫 칸은 `moved`보다 나중이다.
            let after_last = seen.earliest + steps * pace;
            let after_seen = i64::from(seen.moved) + 1 + (steps - 1) * pace;
            seen.earliest = after_last.max(after_seen);
            seen.earliest > i64::from(tick) + slack
        };
        let is_held = seen.held.is_some_and(|(from, until)| {
            // 데이터그램이 사라졌으면 멈춘 자리를 처음 알게 되는 것일 수 있다.
            from < tick && tick < until && (!self.lossy || seen.moved > from)
        });
        let kind = if steps > 0 && is_held {
            Some(Violation::HeldMove)
        } else if too_fast {
            seen.earliest = i64::from(tick);
            Some(Violation::ImpossibleMove)
        } else {
            None
        };
        if let Some(kind) = kind {
            let finding = Finding::new(
                kind,
                format!(
                    "id {}, tick {} {:?} 다음에 tick {tick} {:?}",
                    m.id,
                    seen.moved,
                    seen.at,
                    (m.x, m.y)
                ),
            );
            if tick > self.tick {
                self.doubts.push(Doubt {
                    id: m.id,
                    tick,
                    heard: self.tick,
                    finding,
                });
            } else {
                out.push(finding);
            }
        }
        (seen.at, seen.moved) = ((m.x, m.y), tick);
    }

    fn enter(
        &mut self,
        tick: u32,
        id: u16,
        at: Pos,
        hp_pct: u8,
        body: Body<'a>,
        out: &mut Vec<Finding>,
    ) {
        if self.dead.remove(&id).is_some() {
            out.push(Finding::new(
                Violation::DeadIdReused,
                format!("tick {tick}, id {id}"),
            ));
        }
        let is_player = |body: &Body<'_>| usize::from(matches!(body, Body::Player { .. }));
        self.players += is_player(&body);
        let held = matches!(body, Body::Player { dead: true, .. }).then_some((tick, u32::MAX));
        let previous = self.seen.insert(
            id,
            Seen {
                since: tick,
                at,
                moved: tick,
                earliest: i64::from(tick) - body.pace().0,
                teleported: 0,
                hp_pct,
                changed: tick,
                held,
                body,
            },
        );
        if let Some(previous) = previous {
            self.players -= is_player(&previous.body);
            out.push(Finding::new(
                Violation::DuplicateEnter,
                format!("tick {tick}, id {id}"),
            ));
        } else if self.is_self(id) {
            out.push(Finding::new(
                Violation::DuplicateEnter,
                format!("tick {tick}, 자기 자신 {id}"),
            ));
        }
    }

    fn leave(&mut self, tick: u32, id: u16, out: &mut Vec<Finding>) {
        if let Some(seen) = self.seen.remove(&id) {
            self.players -= usize::from(matches!(seen.body, Body::Player { .. }));
            self.gone.insert(id, tick);
            return;
        }
        let kind = if self.dead.contains_key(&id) {
            Violation::LeaveAfterDeath
        } else {
            Violation::UnknownLeave
        };
        out.push(Finding::new(kind, format!("tick {tick}, id {id}")));
    }

    /// 프레임이 끝난 뒤에도 짝을 찾지 못한 것을 알린다.
    fn settle_fight(&self, tick: u32, fight: Fight, out: &mut Vec<Finding>) {
        for id in fight.fallen {
            out.push(Finding::new(
                Violation::DeathMismatch,
                format!("tick {tick}, id {id}, 체력이 0인데 Death가 없음"),
            ));
        }
        for src in fight.unseen_casters {
            if !fight.sources.contains(&src) {
                out.push(Finding::new(
                    Violation::UnseenCombat,
                    format!("tick {tick}, 보이지 않는 {src}의 SkillFx"),
                ));
            }
        }
    }

    fn is_self_move(&self, m: &Move, tick: u32, out: &mut Vec<Finding>) -> bool {
        let is_self = self.is_self(m.id);
        if is_self {
            out.push(Finding::new(Violation::SelfMove, format!("tick {tick}")));
        }
        is_self
    }

    fn judge_datagram_move(&self, tick: u32, id: u16, out: &mut Vec<Finding>) {
        if tick.saturating_add(JUDGE_TICKS) < self.tick {
            return;
        }
        if self.seen.get(&id).is_some_and(|s| s.since <= tick) {
            return;
        }
        // 마지막으로 보이던 때보다 더 앞이면 그 전에도 보였을 수 있어 위반이라고 할 수 없다.
        let last_seen = self.gone.get(&id).max(self.dead.get(&id));
        if last_seen.is_some_and(|&last| tick <= last) {
            return;
        }
        out.push(self.unknown_move(tick, id));
    }

    fn unknown_move(&self, tick: u32, id: u16) -> Finding {
        let kind = if self.dead.contains_key(&id) {
            Violation::HeldMove
        } else {
            Violation::UnknownMove
        };
        Finding::new(kind, format!("tick {tick}, id {id}"))
    }
}

impl Fight {
    /// 같은 틱의 전투 메시지는 정해진 순서로만 온다.
    fn check_order(&mut self, tick: u32, msg: &ServerMsg, out: &mut Vec<Finding>) {
        let order = match msg {
            ServerMsg::SkillFx { .. } => 1,
            ServerMsg::Hit { .. } => 2,
            ServerMsg::Status { .. } => 3,
            ServerMsg::Death { .. } => 4,
            ServerMsg::Reward { .. } => 5,
            ServerMsg::LevelUp { .. } => 6,
            ServerMsg::Stats { .. } => 7,
            _ => return,
        };
        let second_stats = order == 7 && self.order == 7;
        if order < self.order || second_stats {
            out.push(Finding::new(
                Violation::CombatOrder,
                format!("tick {tick}, {msg:?}"),
            ));
        }
        self.order = self.order.max(order);
    }
}

fn is_near(me: Pos, at: Pos) -> bool {
    at.0.abs_diff(me.0) <= NEAR.0 && at.1.abs_diff(me.1) <= NEAR.1
}

fn check_dir(tick: u32, id: u16, dir: u8, out: &mut Vec<Finding>) {
    if dir > dir::RIGHT {
        out.push(Finding::new(
            Violation::ImpossibleMove,
            format!("tick {tick}, id {id}, 방향 {dir}"),
        ));
    }
}

fn check_town(tick: u32, id: u16, at: Pos, out: &mut Vec<Finding>) {
    if in_town(at) {
        out.push(Finding::new(
            Violation::MonsterInTown,
            format!("tick {tick}, id {id}, {at:?}"),
        ));
    }
}

#[cfg(test)]
mod tests;
