//! 서버가 프로토콜의 약속을 지키는지 봇마다 검사한다. 여기서 나온 위반은 모두 서버 버그다.

use std::collections::HashMap;

use protocol::{Move, ServerMsg};
use serde::Serialize;

pub const PLAYER_CAP: usize = 50;
/// 일반 몬스터 64마리와 항상 보이는 보스 1마리.
const MONSTER_CAP: usize = 65;
/// 서버가 데이터그램을 나누는 크기.
const MAX_DATAGRAM: usize = 1100;
/// 이보다 오래된 데이터그램은 근거가 남아 있지 않아 판정하지 않는다.
const JUDGE_TICKS: u32 = 100;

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
            }
        }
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
            ServerMsg::EnterPlayer { id, .. } => self.enter(tick, *id, true, out),
            ServerMsg::EnterMonster { id, .. } => self.enter(tick, *id, false, out),
            ServerMsg::Leave { ids } => {
                for &id in ids {
                    self.leave(tick, id, out);
                }
            }
            ServerMsg::Moves { moves } => {
                for m in moves {
                    if !self.is_self_move(m, tick, out) && !self.seen.contains_key(&m.id) {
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

    fn enter(&mut self, tick: u32, id: u16, player: bool, out: &mut Vec<Finding>) {
        let previous = self.seen.insert(
            id,
            Seen {
                since: tick,
                player,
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
