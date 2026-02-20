//! 게임 루프와 주고받는 것들.

use std::borrow::Cow;

use bytes::Bytes;
use protocol::{ClientMsg, kick};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{mpsc, oneshot};
use world::{CharacterSave, Output};

use crate::store::{CharacterId, Penalty, TokenHash};

/// 접속 작업들이 루프로 보내는 명령이 쌓일 수 있는 수.
pub const COMMAND_QUEUE: usize = 16 * 1024;

/// 접속 하나. 번호(`id`)는 언젠가 다시 쓰이므로 `serial`로 같은 접속인지 확인한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionKey {
    pub(super) id: u16,
    pub(super) serial: u64,
}

pub enum Command {
    /// 이 캐릭터를 쓰던 접속이 있으면 끊는다. 아직 저장 중인 상태가 있으면 돌려주고,
    /// `None`이면 저장소에 있는 것이 최신이다.
    Evict {
        character: CharacterId,
        reply: oneshot::Sender<Option<CharacterSave>>,
    },
    /// 자리가 없으면 `None`.
    Join {
        login: Box<Login>,
        client: ClientLink,
        reply: oneshot::Sender<Option<SessionKey>>,
    },
    Message {
        session: SessionKey,
        msg: ClientMsg,
    },
    Leave {
        session: SessionKey,
    },
    /// 저장이 끝났다.
    Saved(Vec<(CharacterId, u64)>),
    /// 접속 중이거나 나갔지만 저장이 끝나지 않은 캐릭터들. 저장소에서 지우면 안 된다.
    Present {
        reply: oneshot::Sender<Vec<CharacterId>>,
    },
    /// 토큰이 `new`만 남았다. `old`로 들어온 접속은 이어지고, 다른 토큰으로 들어온 접속은 끊는다.
    Reissue {
        character: CharacterId,
        old: TokenHash,
        new: TokenHash,
    },
    /// 게스트가 가입했다.
    Registered {
        character: CharacterId,
    },
    SetAdmin {
        character: CharacterId,
        admin: bool,
    },
    /// 말을 막는다. `None`이면 푼다.
    Mute {
        character: CharacterId,
        mute: Option<Penalty>,
    },
    /// 저장하고 끊는다.
    Kick {
        character: CharacterId,
        goodbye: Goodbye,
    },
    /// 저장소에서 지워졌다. 저장하지 않고 끊고, 이 이름으로 한 말도 잊는다.
    Deleted {
        character: CharacterId,
        name: String,
    },
    /// 접속해 있는 사람을 이름으로 찾아 끊고, 그 이름의 원래 모양을 돌려준다.
    Expel {
        name: String,
        goodbye: Goodbye,
        reply: oneshot::Sender<Option<String>>,
    },
    IsOnline {
        character: CharacterId,
        reply: oneshot::Sender<bool>,
    },
    /// 맡았던 일의 결과를 본인에게만 알린다. 맡긴 것마다 하나씩 온다.
    Answer {
        session: SessionKey,
        lines: Vec<String>,
    },
    Notice(String),
    /// 접속해 있는 운영자 모두에게만 알린다.
    TellOperators(String),
    /// 모두 끊고 저장을 맡긴 뒤 루프를 끝낸다.
    Shutdown,
}

/// 접속하는 캐릭터.
pub struct Login {
    pub character: CharacterId,
    /// 들어올 때 쓴 토큰. 이 토큰이 무효가 되면 접속도 끊는다.
    pub token: TokenHash,
    pub save: CharacterSave,
    pub mute: Option<Penalty>,
}

/// 끊는 이유와 보여 줄 글.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Goodbye {
    /// `protocol::kick`의 값.
    pub reason: u8,
    pub text: Cow<'static, str>,
}

/// 서버가 꽉 찼거나 다시 시작하는 것처럼 저절로 풀리는 일이면 이유만 적는다.
/// 브라우저가 저절로 다시 접속하고 있다고 뒤에 붙인다.
impl From<u8> for Goodbye {
    fn from(reason: u8) -> Self {
        let text = match reason {
            kick::BAD_TOKEN => "로그인 정보가 올바르지 않습니다. 처음부터 다시 시작해 주세요.",
            kick::VERSION => "새 버전이 나왔습니다. 새로고침해 주세요.",
            kick::REPLACED => "다른 곳에서 접속해 이 접속을 끊었습니다.",
            kick::RATE_LIMIT => "요청을 너무 많이 보내 접속을 끊었습니다.",
            kick::SERVER_FULL => "서버가 가득 찼습니다.",
            kick::SHUTDOWN => "서버를 다시 시작합니다.",
            kick::SLOW => "네트워크가 느려 접속이 끊어졌습니다.",
            kick::DELETED => "탈퇴했습니다. 캐릭터와 계정을 모두 지웠습니다.",
            _ => "접속이 끊어졌습니다.",
        };
        Self {
            reason,
            text: text.into(),
        }
    }
}

pub enum Packet {
    /// 순서대로 반드시 도착해야 하는 프레임.
    Frame(Bytes),
    Datagram(Bytes),
}

/// 루프가 접속 작업에 말을 거는 통로.
pub struct ClientLink {
    /// 이동을 데이터그램으로 따로 보낼지.
    pub datagrams: bool,
    pub packets: mpsc::Sender<Packet>,
    /// `packets`가 가득 차도 전할 수 있게 따로 둔다.
    pub kick: mpsc::Sender<Goodbye>,
}

impl ClientLink {
    pub(super) fn deliver(&self, output: Output<'_>) -> Result<(), TrySendError<Packet>> {
        if self.datagrams {
            for datagram in output.datagrams() {
                self.packets.try_send(Packet::Datagram(datagram.into()))?;
            }
            if let Some(frame) = output.stream_frame() {
                self.packets.try_send(Packet::Frame(frame.into()))?;
            }
        } else if let Some(frame) = output.single_frame() {
            self.packets.try_send(Packet::Frame(frame.into()))?;
        }
        Ok(())
    }
}
