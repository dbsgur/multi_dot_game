//! WebSocket과 WebTransport의 차이를 감추는 층. 위에서는 프레임만 주고받는다.

use std::time::Duration;

use anyhow::Result;
use axum::extract::ws::{Message, WebSocket};
use bytes::Bytes;
use futures_util::SinkExt;
use futures_util::stream::{SplitSink, SplitStream, StreamExt};
use protocol::{MAX_CLIENT_FRAME, stream_header};
use tokio::time::timeout;
use wtransport::{Connection, RecvStream, SendStream};

/// 이 간격으로 WebSocket ping을 보낸다. 브라우저는 알아서 답한다.
pub const PING_EVERY: Duration = Duration::from_secs(15);
/// 이만큼 아무것도 오지 않으면 끊긴 것으로 본다.
/// WebTransport는 QUIC이 같은 일을 하므로 `wt.rs`에서 설정한다.
const IDLE_TIMEOUT: Duration = Duration::from_secs(40);

pub enum Source {
    WebSocket(SplitStream<WebSocket>),
    WebTransport(RecvStream),
}

pub enum Received {
    Frame(Bytes),
    /// WebSocket ping이나 pong. 할 일은 없지만 받는 데 드는 비용이 있어 개수는 세야 한다.
    KeepAlive,
}

impl Source {
    /// 다음에 온 것. 접속이 끝났거나 형식이 잘못됐으면 `None`.
    pub async fn next(&mut self) -> Option<Received> {
        match self {
            Self::WebSocket(stream) => {
                match timeout(IDLE_TIMEOUT, stream.next()).await.ok()??.ok()? {
                    Message::Binary(frame) => Some(Received::Frame(frame)),
                    Message::Ping(_) | Message::Pong(_) => Some(Received::KeepAlive),
                    Message::Text(_) | Message::Close(_) => None,
                }
            }
            Self::WebTransport(stream) => {
                let mut len = [0; 4];
                stream.read_exact(&mut len).await.ok()?;
                let len = u32::from_le_bytes(len) as usize;
                if len > MAX_CLIENT_FRAME {
                    return None;
                }
                let mut frame = vec![0; len];
                stream.read_exact(&mut frame).await.ok()?;
                Some(Received::Frame(frame.into()))
            }
        }
    }

    pub async fn next_frame(&mut self) -> Option<Bytes> {
        loop {
            if let Received::Frame(frame) = self.next().await? {
                return Some(frame);
            }
        }
    }

    /// 상대가 닫을 때까지 읽어서 버린다. 읽지 않은 것이 남은 채로 닫으면
    /// 운영체제가 연결을 강제로 끊어, 마지막에 보낸 `Kick`이 사라질 수 있다.
    pub async fn drain(&mut self) {
        match self {
            Self::WebSocket(stream) => while let Some(Ok(_)) = stream.next().await {},
            Self::WebTransport(stream) => {
                let mut trash = [0; 1024];
                while let Ok(Some(_)) = stream.read(&mut trash).await {}
            }
        }
    }
}

pub enum Sink {
    WebSocket(SplitSink<WebSocket, Message>),
    WebTransport {
        connection: Connection,
        stream: SendStream,
    },
}

impl Sink {
    pub fn has_datagrams(&self) -> bool {
        matches!(self, Self::WebTransport { .. })
    }

    /// 보낸 바이트 수를 돌려준다.
    pub async fn send_frame(&mut self, frame: Bytes) -> Result<usize> {
        match self {
            Self::WebSocket(socket) => {
                let len = frame.len();
                socket.send(Message::Binary(frame)).await?;
                Ok(len)
            }
            Self::WebTransport { stream, .. } => {
                let header = stream_header(frame.len());
                stream.write_all(&header).await?;
                stream.write_all(&frame).await?;
                Ok(header.len() + frame.len())
            }
        }
    }

    /// 보내지 못해도 그냥 둔다. 마지막 위치는 스트림으로 다시 간다.
    pub fn send_datagram(&self, datagram: &[u8]) {
        if let Self::WebTransport { connection, .. } = self {
            _ = connection.send_datagram(datagram);
        }
    }

    pub async fn ping(&mut self) -> Result<()> {
        if let Self::WebSocket(socket) = self {
            socket.send(Message::Ping(Bytes::new())).await?;
        }
        Ok(())
    }

    /// 지금까지 보낸 것이 다 나간 뒤에 보내는 쪽을 닫는다.
    pub async fn finish(&mut self) -> Result<()> {
        match self {
            Self::WebSocket(socket) => socket.send(Message::Close(None)).await?,
            Self::WebTransport { stream, .. } => stream.finish().await?,
        }
        Ok(())
    }
}
