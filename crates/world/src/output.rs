use protocol::{begin_frame, frame_has_content};

use crate::map::Pos;

/// `Moves` 메시지 번호. 이동은 메시지 객체를 거치지 않고 바이트를 바로 이어 붙인다.
const MOVES_OP: u8 = 0x05;
const MOVE_BYTES: usize = 7;
const TICK_BYTES: usize = 4;
/// 데이터그램 하나의 최대 크기. 어느 네트워크에서나 쪼개지지 않고 지나가는 크기다.
const DATAGRAM_BYTES: usize = 1100;
const MOVES_PER_MESSAGE: usize = (DATAGRAM_BYTES - TICK_BYTES - 2) / MOVE_BYTES;

/// 이번 틱에 한 캐릭터의 위치에 생긴 일.
#[derive(Clone, Copy)]
pub(crate) enum Trace {
    Still,
    Moved([u8; MOVE_BYTES]),
    /// 멈춘 뒤 시간이 지나 마지막 위치를 다시 알릴 때.
    Settled([u8; MOVE_BYTES]),
}

impl Trace {
    pub fn moved(id: u16, pos: Pos, dir: u8) -> Self {
        Self::Moved(record(id, pos, dir))
    }

    pub fn settled(id: u16, pos: Pos, dir: u8) -> Self {
        Self::Settled(record(id, pos, dir))
    }
}

fn record(id: u16, pos: Pos, dir: u8) -> [u8; MOVE_BYTES] {
    let ([a, b], [c, d], [e, f]) = (id.to_le_bytes(), pos.x.to_le_bytes(), pos.y.to_le_bytes());
    [a, b, c, d, e, f, dir]
}

/// 한 사람에게 이번 틱에 보낼 것. 전송 방식에 맞는 함수로 꺼내 쓴다.
#[derive(Clone, Copy)]
pub struct Output<'a> {
    /// 틱 번호 + 이동을 뺀 메시지들.
    pub(crate) reliable: &'a [u8],
    /// 보이는 사람들의 이동 기록을 이어 붙인 것.
    pub(crate) moves: &'a [u8],
    pub(crate) settled: &'a [u8],
}

impl<'a> Output<'a> {
    /// 이동까지 전부 담은 프레임(WebSocket). 보낼 것이 없으면 `None`.
    pub fn single_frame(&self) -> Option<Vec<u8>> {
        self.frame_with(self.moves)
    }

    /// 이동은 데이터그램으로 보낼 때 스트림에 쓸 프레임(WebTransport).
    pub fn stream_frame(&self) -> Option<Vec<u8>> {
        self.frame_with(self.settled)
    }

    /// 이동만 담은 데이터그램들(WebTransport).
    pub fn datagrams(&self) -> impl Iterator<Item = Vec<u8>> + use<'a> {
        let tick = &self.reliable[..TICK_BYTES];
        messages(self.moves).map(move |records| {
            let mut out = Vec::with_capacity(TICK_BYTES + 2 + records.len());
            out.extend_from_slice(tick);
            put_moves(&mut out, records);
            out
        })
    }

    fn frame_with(&self, records: &[u8]) -> Option<Vec<u8>> {
        if records.is_empty() && !frame_has_content(self.reliable) {
            return None;
        }
        let overhead = 2 * messages(records).len();
        let mut out = Vec::with_capacity(self.reliable.len() + overhead + records.len());
        out.extend_from_slice(self.reliable);
        for records in messages(records) {
            put_moves(&mut out, records);
        }
        Some(out)
    }
}

fn messages(records: &[u8]) -> std::slice::Chunks<'_, u8> {
    records.chunks(MOVES_PER_MESSAGE * MOVE_BYTES)
}

fn put_moves(out: &mut Vec<u8>, records: &[u8]) {
    out.push(MOVES_OP);
    out.push((records.len() / MOVE_BYTES) as u8);
    out.extend_from_slice(records);
}

/// 새 프레임. 틱 번호는 보낼 때 [`stamp`]로 적는다.
pub(crate) fn new_frame() -> Vec<u8> {
    begin_frame(0)
}

pub(crate) fn stamp(frame: &mut [u8], tick: u32) {
    frame[..TICK_BYTES].copy_from_slice(&tick.to_le_bytes());
}

pub(crate) fn reset(frame: &mut Vec<u8>) {
    frame.truncate(TICK_BYTES);
}

#[cfg(test)]
mod tests {
    use protocol::{Move, ServerMsg, Wire, decode_frame};

    use super::*;

    fn records(n: u16) -> (Vec<u8>, Vec<Move>) {
        let moves: Vec<Move> = (0..n)
            .map(|i| Move {
                id: i + 1,
                x: 200 - i as i16,
                y: -7,
                dir: (i % 4) as u8,
            })
            .collect();
        let mut bytes = Vec::new();
        moves.iter().for_each(|m| m.put(&mut bytes));
        (bytes, moves)
    }

    #[test]
    fn hand_written_moves_match_the_protocol_crate() {
        let (bytes, moves) = records(3);
        let mut expected = begin_frame(9);
        ServerMsg::Moves { moves }.put(&mut expected);
        let output = Output {
            reliable: &begin_frame(9),
            moves: &bytes,
            settled: &[],
        };
        assert_eq!(output.single_frame(), Some(expected.clone()));
        assert_eq!(output.datagrams().collect::<Vec<_>>(), [expected]);
        assert_eq!(output.stream_frame(), None);
    }

    #[test]
    fn many_moves_are_split_into_small_datagrams() {
        let (bytes, moves) = records(500);
        let output = Output {
            reliable: &begin_frame(1),
            moves: &bytes,
            settled: &bytes,
        };
        let mut received = Vec::new();
        for datagram in output.datagrams() {
            assert!(datagram.len() <= DATAGRAM_BYTES);
            let (tick, msgs) = decode_frame(&datagram).unwrap();
            assert_eq!((tick, msgs.len()), (1, 1));
            received.extend(moves_in(msgs));
        }
        assert_eq!(received, moves);

        let frame = output.stream_frame().unwrap();
        assert_eq!(frame.capacity(), frame.len());
        assert_eq!(moves_in(decode_frame(&frame).unwrap().1), moves);
    }

    fn moves_in(msgs: Vec<ServerMsg>) -> Vec<Move> {
        msgs.into_iter()
            .flat_map(|msg| match msg {
                ServerMsg::Moves { moves } => moves,
                other => panic!("{other:?}"),
            })
            .collect()
    }
}
