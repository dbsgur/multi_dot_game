//! 화면 검사의 테스트가 함께 쓰는 메시지와 봇 하나의 화면.

use protocol::{Move, PROTOCOL_VERSION, ServerMsg};

use super::{Findings, View, Violation};
use crate::map::{Coord, Pos};
use crate::roster::{Peer, Sightings};
use crate::rules::tests::RULES;

pub const ME: u16 = 1;
/// 체력 67, 공격력 6, 방어력 2, 6틱에 한 칸.
pub const INK_DROP: u8 = 1;
/// 나무 언월도.
pub const GLAIVE: u8 = 1;
/// 이동 은혜가 없을 때 한 칸 가는 시간.
pub const STEP_MS: u16 = 300;

pub fn enter(id: u16) -> ServerMsg {
    at_level(id, 1)
}

pub fn enter_at(id: u16, at: Pos) -> ServerMsg {
    let mut msg = enter(id);
    if let ServerMsg::EnterPlayer { x, y, .. } = &mut msg {
        (*x, *y) = at;
    }
    msg
}

pub fn at_level(id: u16, level: u8) -> ServerMsg {
    with_past(id, level, 0, STEP_MS)
}

/// `rebirths`번 환생해 한 칸에 `step_ms`가 걸리는 사람.
pub fn with_past(id: u16, level: u8, rebirths: u16, step_ms: u16) -> ServerMsg {
    ServerMsg::EnterPlayer {
        id,
        x: 1,
        y: 1,
        dir: 0,
        level,
        hp_pct: 100,
        weapon: GLAIVE,
        weapon_plus: 0,
        armor: 0,
        accessory: 0,
        flags: 0,
        rebirths,
        step_ms,
        look: 0,
        name: "봇".into(),
    }
}

pub fn monster_at(id: u16, (x, y): Pos, hp_pct: u8) -> ServerMsg {
    ServerMsg::EnterMonster {
        id,
        kind: INK_DROP,
        x,
        y,
        dir: 0,
        hp_pct,
    }
}

pub fn monster(id: u16) -> ServerMsg {
    monster_at(id, (1, 1), 100)
}

pub fn leave(ids: &[u16]) -> ServerMsg {
    ServerMsg::Leave { ids: ids.to_vec() }
}

pub fn move_to(id: u16, x: Coord, y: Coord, dir: u8) -> ServerMsg {
    ServerMsg::Moves {
        moves: vec![Move { id, x, y, dir }],
    }
}

pub fn moves(ids: &[u16]) -> ServerMsg {
    let step = |&id| Move {
        id,
        x: 2,
        y: 1,
        dir: 3,
    };
    ServerMsg::Moves {
        moves: ids.iter().map(step).collect(),
    }
}

/// 내가 `(x, y)`로 걸었다.
pub fn walked((x, y): Pos) -> ServerMsg {
    ServerMsg::StepAck {
        seq: 1,
        x,
        y,
        ok: true,
    }
}

pub fn teleport(id: u16, (x, y): Pos) -> ServerMsg {
    ServerMsg::Teleport { id, x, y }
}

pub fn welcome((x, y): Pos) -> ServerMsg {
    ServerMsg::Welcome {
        version: PROTOCOL_VERSION,
        self_id: ME,
        map_hash: 0,
        x,
        y,
        dir: 0,
        guest: true,
        admin: false,
        look: 0,
        name: "나".into(),
    }
}

pub fn hit(src: u16, dst: u16, amount: u32, kind: u8, hp_pct: u8) -> ServerMsg {
    ServerMsg::Hit {
        src,
        dst,
        amount,
        kind,
        hp_pct,
    }
}

pub fn death(id: u16) -> ServerMsg {
    ServerMsg::Death { id }
}

pub fn skill_fx(src: u16, skill: u8) -> ServerMsg {
    ServerMsg::SkillFx {
        src,
        skill,
        x: 1,
        y: 1,
    }
}

pub fn put(src: u16, id: u16, status: u8, value: u8, ms: u16) -> ServerMsg {
    ServerMsg::Status {
        id,
        status,
        value,
        ms,
        src,
    }
}

pub fn peer(id: u16, at: Pos) -> Peer {
    Peer {
        id,
        at,
        step_ms: STEP_MS,
        vitals: None,
        look: None,
        dress: None,
    }
}

pub struct Session {
    pub view: View<'static>,
    pub sightings: Sightings,
    pub found: Findings,
}

impl Session {
    /// WebSocket
    pub fn new() -> Self {
        Self::open(false)
    }

    /// WebTransport
    pub fn lossy() -> Self {
        Self::open(true)
    }

    fn open(lossy: bool) -> Self {
        let mut s = Self {
            view: View::new(&RULES, lossy),
            sightings: Sightings::new(),
            found: Findings::default(),
        };
        s.stream(1, &[welcome((1, 1))]);
        s
    }

    pub fn stream(&mut self, tick: u32, msgs: &[ServerMsg]) {
        self.view.reliable(tick, msgs, &mut self.found);
    }

    pub fn datagram(&mut self, tick: u32, msg: ServerMsg) {
        self.view.datagram(100, tick, &[msg], &mut self.found);
    }

    pub fn audit(&mut self, others: &[Peer]) {
        self.audit_at((1, 1), others);
    }

    pub fn audit_at(&mut self, me: Pos, others: &[Peer]) {
        let others = others.iter().copied();
        let me = (me, STEP_MS);
        self.view
            .audit(me, others, &self.sightings, &mut self.found);
    }

    pub fn kinds(&self) -> Vec<Violation> {
        self.found.kinds()
    }
}
