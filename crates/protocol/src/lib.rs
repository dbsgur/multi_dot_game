//! 서버, 브라우저, 부하 봇이 함께 쓰는 바이너리 프로토콜.
//!
//! 브라우저 쪽 구현은 `client/src/net/protocol.ts`이고, 두 구현이 같은 바이트를
//! 만드는지는 `shared/protocol-vectors.json`으로 검사한다. 전송 방식은 `docs/architecture.md`.

mod messages;
pub mod wire;

pub use messages::*;
pub use wire::{DecodeError, Reader, Wire};

/// 메시지 형식이 바뀌면 올린다. 서버와 다르면 접속이 거절된다.
pub const PROTOCOL_VERSION: u8 = 8;

/// 클라이언트가 보낼 수 있는 메시지 하나의 최대 크기.
pub const MAX_CLIENT_FRAME: usize = 1024;

/// 채팅 한 줄의 최대 글자 수.
pub const MAX_CHAT_CHARS: usize = 100;

/// 서버가 한 틱 동안 모은 메시지를 이어 붙인 것: `u32 tick` + 메시지 0개 이상.
pub fn begin_frame(tick: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    tick.put(&mut out);
    out
}

/// `begin_frame`으로 시작한 묶음에 내용이 있는지.
pub fn frame_has_content(frame: &[u8]) -> bool {
    frame.len() > size_of::<u32>()
}

pub fn decode_frame(buf: &[u8]) -> Result<(u32, Vec<ServerMsg>), DecodeError> {
    let mut r = Reader::new(buf);
    let tick = u32::get(&mut r)?;
    let mut msgs = Vec::new();
    while !r.is_empty() {
        msgs.push(ServerMsg::get(&mut r)?);
    }
    Ok((tick, msgs))
}

pub fn encode_client(msg: &ClientMsg) -> Vec<u8> {
    let mut out = Vec::with_capacity(16);
    msg.put(&mut out);
    out
}

/// 클라이언트 프레임에는 메시지가 정확히 하나 들어 있다.
pub fn decode_client(buf: &[u8]) -> Result<ClientMsg, DecodeError> {
    let mut r = Reader::new(buf);
    let msg = ClientMsg::get(&mut r)?;
    if !r.is_empty() {
        return Err(DecodeError::TrailingBytes);
    }
    Ok(msg)
}

/// WebTransport 스트림은 경계가 없으므로 프레임 앞에 u32 길이를 붙인다.
/// WebSocket은 메시지 하나가 프레임 하나라서 붙이지 않는다.
pub fn stream_header(len: usize) -> [u8; 4] {
    (len as u32).to_le_bytes()
}
