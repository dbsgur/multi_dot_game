//! 서버가 프로토콜의 약속을 지키는지 봇마다 검사한다. 여기서 나온 위반은 모두 서버 버그다.

use std::collections::HashMap;

use protocol::{Move, ServerMsg, dir};
use serde::Serialize;

use crate::map::Pos;

pub const PLAYER_CAP: usize = 50;
/// 일반 몬스터 64마리와 항상 보이는 보스 1마리.
const MONSTER_CAP: usize = 65;
/// 서버가 데이터그램을 나누는 크기.
const MAX_DATAGRAM: usize = 1100;
/// 이보다 오래된 데이터그램은 근거가 남아 있지 않아 판정하지 않는다.
const JUDGE_TICKS: u32 = 100;
/// 이만큼 가까운 사람은 반드시 보여야 한다. 서버가 보여 주는 범위(가로 32칸, 세로 16칸)에서
/// 서로 1초 넘게 반대로 걸을 만큼을 뺐다. 목록은 0.5초에 한 번만 다시 계산되기 때문이다.
const NEAR: Pos = (22, 6);
/// 보이는 자리가 실제보다 이만큼(약 2.4초 걸을 거리)까지 뒤처지는 것은 네트워크 탓일 수 있다.
const MAX_DRIFT: u8 = 8;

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
    WelcomeOrder => "Welcome이 첫 메시지가 아니거나 두 번 옴",
    TickBackwards => "스트림의 tick이 거꾸로 감",
    UnknownMove => "보이지 않는 id의 이동",
    ImpossibleMove => "없는 방향이거나 걸어서 갈 수 없는 자리",
    HiddenPlayer => "가까이 있는 사람이 보이지 않음",
    WrongPosition => "보이는 자리가 실제 자리와 다름",
    SelfMove => "자기 자신의 이동",
    DuplicateEnter => "이미 보이는 id의 Enter",
    UnknownLeave => "보이지 않는 id의 Leave",
    PlayerCap => "보이는 플레이어가 50명을 넘음",
    MonsterCap => "보이는 몬스터가 65마리를 넘음",
    BadDatagram => "데이터그램이 Moves 하나가 아니거나 1,100바이트를 넘음",
    UnexpectedAck => "보낸 순서와 다른 StepAck",
    AckPosition => "받아들인 이동의 좌표가 예측과 다름",
    AckTimeout => "5초 안에 오지 않은 StepAck",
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

struct Seen {
    since: u32,
    player: bool,
    at: Pos,
    /// `at`을 알려 준 tick.
    moved: u32,
}

/// 봇 하나에게 보이는 목록.
#[derive(Default)]
pub struct View {
    self_id: Option<u16>,
    tick: u32,
    seen: HashMap<u16, Seen>,
    /// 나간 id와 그 tick. 늦게 온 데이터그램이 정당한지 가리려고 잠시 기억한다.
    gone: HashMap<u16, u32>,
    /// 스트림의 `Enter`보다 먼저 도착한 데이터그램의 이동. 스트림이 그 tick을 지나면 판정한다.
    early: Vec<(u32, u16)>,
    players: usize,
}

impl View {
    /// 스트림(WebSocket 포함)으로 온 프레임 하나.
    pub fn reliable(&mut self, tick: u32, msgs: &[ServerMsg], out: &mut Vec<Finding>) {
        if tick < self.tick {
            out.push(Finding::new(
                Violation::TickBackwards,
                format!("{} 다음에 {tick}", self.tick),
            ));
        }
        self.tick = self.tick.max(tick);

        for msg in msgs {
            self.message(tick, msg, out);
        }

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
        self.gone
            .retain(|_, left| left.saturating_add(JUDGE_TICKS) >= self.tick);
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
    /// `others`는 다른 봇들의 id와 실제 자리.
    pub fn audit(&self, me: Pos, others: impl Iterator<Item = (u16, Pos)>, out: &mut Vec<Finding>) {
        let mut near = 0;
        for (id, at) in others {
            let (dx, dy) = (at.0.abs_diff(me.0), at.1.abs_diff(me.1));
            near += usize::from(dx <= NEAR.0 && dy <= NEAR.1);
            if let Some(seen) = self.seen.get(&id)
                && seen.at.0.abs_diff(at.0).max(seen.at.1.abs_diff(at.1)) > MAX_DRIFT
            {
                out.push(Finding::new(
                    Violation::WrongPosition,
                    format!("id {id}, 보이는 자리 {:?}, 실제 {at:?}", seen.at),
                ));
            }
        }
        if self.players < near.min(PLAYER_CAP) {
            out.push(Finding::new(
                Violation::HiddenPlayer,
                format!("가까이 {near}명, 보이는 사람 {}명", self.players),
            ));
        }
    }

    pub fn self_id(&self) -> Option<u16> {
        self.self_id
    }

    pub fn is_self(&self, id: u16) -> bool {
        self.self_id == Some(id)
    }

    fn message(&mut self, tick: u32, msg: &ServerMsg, out: &mut Vec<Finding>) {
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
            ServerMsg::EnterPlayer { id, x, y, dir, .. } => {
                check_dir(tick, *id, *dir, out);
                self.enter(tick, *id, true, (*x, *y), out);
            }
            ServerMsg::EnterMonster { id, x, y, dir, .. } => {
                check_dir(tick, *id, *dir, out);
                self.enter(tick, *id, false, (*x, *y), out);
            }
            ServerMsg::Teleport { id, x, y } => {
                if let Some(seen) = self.seen.get_mut(id) {
                    (seen.at, seen.moved) = ((*x, *y), tick);
                }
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
                        out.push(Finding::new(
                            Violation::UnknownMove,
                            format!("tick {tick}, id {}", m.id),
                        ));
                    }
                }
            }
            _ => {}
        }
    }

    /// 보이는 대상을 옮긴다. 이미 아는 것보다 오래된 이동은 브라우저처럼 버린다.
    fn walk(&mut self, tick: u32, m: &Move, out: &mut Vec<Finding>) {
        check_dir(tick, m.id, m.dir, out);
        let Some(seen) = self.seen.get_mut(&m.id).filter(|s| tick >= s.moved) else {
            return;
        };
        // 3틱에 한 칸이고, 늦게 온 요청은 앞당겨 처리될 수 있다. 몬스터는 종류마다 빠르기가 다르다.
        let reach = (tick - seen.moved) / 3 + 2;
        let steps = seen.at.0.abs_diff(m.x) as u32 + seen.at.1.abs_diff(m.y) as u32;
        if seen.player && steps > reach {
            out.push(Finding::new(
                Violation::ImpossibleMove,
                format!(
                    "id {}, tick {} {:?} 다음에 tick {tick} {:?}",
                    m.id,
                    seen.moved,
                    seen.at,
                    (m.x, m.y)
                ),
            ));
        }
        (seen.at, seen.moved) = ((m.x, m.y), tick);
    }

    fn enter(&mut self, tick: u32, id: u16, player: bool, at: Pos, out: &mut Vec<Finding>) {
        let previous = self.seen.insert(
            id,
            Seen {
                since: tick,
                player,
                at,
                moved: tick,
            },
        );
        self.players += usize::from(player);
        if let Some(previous) = previous {
            self.players -= usize::from(previous.player);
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
            self.players -= usize::from(seen.player);
            self.gone.insert(id, tick);
        } else {
            out.push(Finding::new(
                Violation::UnknownLeave,
                format!("tick {tick}, id {id}"),
            ));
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
        if self.gone.get(&id).is_some_and(|&left| tick <= left) {
            return;
        }
        out.push(Finding::new(
            Violation::UnknownMove,
            format!("데이터그램 tick {tick}, id {id}"),
        ));
    }
}

fn check_dir(tick: u32, id: u16, dir: u8, out: &mut Vec<Finding>) {
    if dir > dir::RIGHT {
        out.push(Finding::new(
            Violation::ImpossibleMove,
            format!("tick {tick}, id {id}, 방향 {dir}"),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: u16 = 1;

    fn enter(id: u16) -> ServerMsg {
        ServerMsg::EnterPlayer {
            id,
            x: 1,
            y: 1,
            dir: 0,
            job: 0,
            level: 1,
            hp_pct: 100,
            weapon: 0,
            flags: 0,
            name: "봇".into(),
        }
    }

    fn monster(id: u16) -> ServerMsg {
        ServerMsg::EnterMonster {
            id,
            kind: 1,
            x: 1,
            y: 1,
            dir: 0,
            hp_pct: 100,
        }
    }

    fn leave(ids: &[u16]) -> ServerMsg {
        ServerMsg::Leave { ids: ids.to_vec() }
    }

    fn moves(ids: &[u16]) -> ServerMsg {
        ServerMsg::Moves {
            moves: ids
                .iter()
                .map(|&id| Move {
                    id,
                    x: 2,
                    y: 1,
                    dir: 3,
                })
                .collect(),
        }
    }

    fn welcome() -> ServerMsg {
        ServerMsg::Welcome {
            version: 1,
            self_id: ME,
            map_hash: 0,
            x: 1,
            y: 1,
            dir: 0,
            job: 0,
            guest: true,
            admin: false,
            name: "나".into(),
        }
    }

    struct Session {
        view: View,
        found: Vec<Finding>,
    }

    impl Session {
        fn new() -> Self {
            let mut s = Self {
                view: View::default(),
                found: Vec::new(),
            };
            s.stream(1, &[welcome()]);
            s
        }

        fn stream(&mut self, tick: u32, msgs: &[ServerMsg]) {
            self.view.reliable(tick, msgs, &mut self.found);
        }

        fn datagram(&mut self, tick: u32, ids: &[u16]) {
            self.view
                .datagram(100, tick, &[moves(ids)], &mut self.found);
        }

        fn kinds(&self) -> Vec<Violation> {
            self.found.iter().map(|f| f.kind).collect()
        }
    }

    #[test]
    fn a_normal_session_has_no_findings() {
        let mut s = Session::new();
        s.stream(2, &[enter(2), enter(3), monster(9)]);
        s.stream(3, &[moves(&[2, 9])]);
        s.stream(3, &[ServerMsg::Pong { t: 1 }]);
        s.stream(4, &[leave(&[2, 9]), enter(4)]);
        s.stream(9, &[enter(2)]);
        assert_eq!(s.kinds(), []);
    }

    fn move_to(id: u16, x: u8, y: u8, dir: u8) -> ServerMsg {
        ServerMsg::Moves {
            moves: vec![Move { id, x, y, dir }],
        }
    }

    #[test]
    fn walking_is_step_by_step() {
        let mut s = Session::new();
        s.stream(10, &[enter(2), enter(3)]);
        // 데이터그램 몇 개를 잃어버려 여러 칸을 건너뛴 것은 괜찮다.
        s.stream(11, &[move_to(2, 2, 1, 3)]);
        s.stream(41, &[move_to(2, 12, 1, 3)]);
        // 늦게 온 옛 이동은 자리를 바꾸지 않는다.
        s.view
            .datagram(20, 12, &[move_to(2, 2, 2, 0)], &mut s.found);
        s.stream(42, &[move_to(2, 12, 2, 0)]);
        assert_eq!(s.kinds(), []);

        s.stream(43, &[move_to(2, 0, 0, 0)]);
        s.stream(44, &[move_to(3, 1, 1, 9)]);
        assert_eq!(s.kinds(), [Violation::ImpossibleMove; 2]);
    }

    #[test]
    fn missing_people_and_stale_positions_are_found() {
        let mut s = Session::new();
        s.stream(2, &[enter(2)]);
        let audit = |s: &mut Session, others: &[(u16, Pos)]| {
            s.view.audit((1, 1), others.iter().copied(), &mut s.found);
        };
        // 멀리 있는 사람은 보이지 않아도 된다.
        audit(&mut s, &[(2, (5, 1)), (3, (60, 1)), (4, (1, 20))]);
        assert_eq!(s.kinds(), []);
        audit(&mut s, &[(2, (5, 1)), (3, (4, 4))]);
        assert_eq!(s.kinds(), [Violation::HiddenPlayer]);
        audit(&mut s, &[(2, (1, 40))]);
        assert_eq!(
            s.kinds(),
            [Violation::HiddenPlayer, Violation::WrongPosition]
        );

        // 50명이 보이면 나머지는 보이지 않는 것이 맞다.
        let mut s = Session::new();
        let fifty: Vec<_> = (100..150).map(enter).collect();
        s.stream(2, &fifty);
        let crowd: Vec<_> = (100..200).map(|id| (id, (1, 1))).collect();
        audit(&mut s, &crowd);
        assert_eq!(s.kinds(), []);
    }

    #[test]
    fn stream_rules_are_checked_in_message_order() {
        let mut s = Session::new();
        s.stream(
            5,
            &[
                moves(&[2]),
                enter(2),
                enter(2),
                leave(&[2, 2]),
                moves(&[ME]),
            ],
        );
        s.stream(4, &[]);
        assert_eq!(
            s.kinds(),
            [
                Violation::UnknownMove,
                Violation::DuplicateEnter,
                Violation::UnknownLeave,
                Violation::SelfMove,
                Violation::TickBackwards,
            ]
        );
    }

    #[test]
    fn welcome_must_come_first_and_once() {
        let mut view = View::default();
        let mut found = Vec::new();
        view.reliable(1, &[enter(2), welcome(), welcome()], &mut found);
        let kinds: Vec<_> = found.iter().map(|f| f.kind).collect();
        assert_eq!(kinds, [Violation::WelcomeOrder, Violation::WelcomeOrder]);
    }

    #[test]
    fn caps_are_checked_after_the_whole_frame() {
        let mut s = Session::new();
        let fifty: Vec<_> = (100..150).map(enter).collect();
        s.stream(2, &fifty);
        s.stream(3, &[enter(200), leave(&[100])]);
        assert_eq!(s.kinds(), []);
        s.stream(4, &[enter(201)]);
        assert_eq!(s.kinds(), [Violation::PlayerCap]);
    }

    #[test]
    fn monsters_have_their_own_cap() {
        let mut s = Session::new();
        let monsters: Vec<_> = (100..165).map(monster).collect();
        s.stream(2, &monsters);
        assert_eq!(s.kinds(), []);
        s.stream(3, &[monster(300)]);
        assert_eq!(s.kinds(), [Violation::MonsterCap]);
    }

    #[test]
    fn a_datagram_may_overtake_the_enter_it_depends_on() {
        let mut s = Session::new();
        s.datagram(5, &[2]);
        s.stream(5, &[enter(2)]);
        s.stream(6, &[]);
        assert_eq!(s.kinds(), []);
    }

    #[test]
    fn a_datagram_may_arrive_after_the_leave() {
        let mut s = Session::new();
        s.stream(2, &[enter(2)]);
        s.stream(6, &[leave(&[2])]);
        s.datagram(5, &[2]);
        // 그 사이 다시 들어와도 마찬가지다.
        s.stream(8, &[enter(2)]);
        s.datagram(5, &[2]);
        assert_eq!(s.kinds(), []);
    }

    #[test]
    fn a_datagram_for_a_never_visible_id_is_found_once_the_stream_catches_up() {
        let mut s = Session::new();
        s.datagram(5, &[2]);
        s.stream(5, &[]);
        assert_eq!(s.kinds(), []);
        s.stream(6, &[enter(2)]);
        assert_eq!(s.kinds(), [Violation::UnknownMove]);
    }

    #[test]
    fn a_datagram_between_leave_and_enter_is_a_violation() {
        let mut s = Session::new();
        s.stream(2, &[enter(2)]);
        s.stream(5, &[leave(&[2])]);
        s.stream(9, &[enter(2)]);
        s.datagram(7, &[2]);
        assert_eq!(s.kinds(), [Violation::UnknownMove]);
    }

    #[test]
    fn a_datagram_holds_exactly_one_moves_within_the_size_limit() {
        let mut s = Session::new();
        s.stream(2, &[enter(2)]);
        s.view.datagram(100, 3, &[], &mut s.found);
        s.view
            .datagram(100, 3, &[ServerMsg::Pong { t: 0 }], &mut s.found);
        s.view.datagram(1101, 3, &[moves(&[2])], &mut s.found);
        assert_eq!(s.kinds(), [Violation::BadDatagram; 3]);
    }
}
