//! WebSocket과 WebTransport를 같은 모양으로 감싼다.

use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use bytes::{Buf, Bytes, BytesMut};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::{Message, protocol::WebSocketConfig};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};
use wtransport::endpoint::endpoint_side::Client;
use wtransport::tls::Sha256Digest;
use wtransport::{ClientConfig, Endpoint, RecvStream, SendStream, VarInt};

use crate::api::WtInfo;

/// 서버가 이보다 긴 프레임을 보내면 길이가 깨진 것으로 본다.
const MAX_FRAME: usize = 1 << 20;
const READ_CHUNK: usize = 4096;
/// UDP 소켓 하나를 나눠 쓰는 봇 수. 소켓 하나에 몰면 받는 쪽에서 패킷을 놓친다.
const BOTS_PER_SOCKET: usize = 50;

pub struct Inbound {
    pub payload: Bytes,
    pub datagram: bool,
}

/// 봇들이 나눠 쓰는 WebTransport 소켓.
pub struct WtEndpoints {
    url: String,
    endpoints: Vec<Endpoint<Client>>,
}

impl WtEndpoints {
    pub fn new(info: &WtInfo, bots: usize) -> Result<Self> {
        let digest = info
            .cert_hash
            .as_deref()
            .map(|hash| -> Result<_> {
                let bytes = BASE64_STANDARD
                    .decode(hash)
                    .context("cert_hash가 base64가 아니다")?;
                let bytes: [u8; 32] = bytes
                    .try_into()
                    .map_err(|_| anyhow!("cert_hash가 SHA-256 길이가 아니다"))?;
                Ok(Sha256Digest::new(bytes))
            })
            .transpose()?;
        let endpoints = (0..bots.div_ceil(BOTS_PER_SOCKET))
            .map(|_| {
                let builder = ClientConfig::builder().with_bind_default();
                let config = match &digest {
                    Some(digest) => builder.with_server_certificate_hashes([digest.clone()]),
                    None => builder.with_native_certs(),
                };
                Endpoint::client(config.build())
            })
            .collect::<std::io::Result<_>>()
            .context("UDP 소켓을 열 수 없다")?;
        Ok(Self {
            url: info.url.clone(),
            endpoints,
        })
    }

    /// 닫는다는 패킷이 실제로 나갈 때까지 기다린다.
    pub async fn wait_idle(&self) {
        for endpoint in &self.endpoints {
            endpoint.wait_idle().await;
        }
    }
}

pub enum Conn {
    Ws(Box<WebSocketStream<MaybeTlsStream<TcpStream>>>),
    Wt(Box<WtConn>),
}

pub struct WtConn {
    session: wtransport::Connection,
    send: SendStream,
    recv: RecvStream,
    chunk: [u8; READ_CHUNK],
    buffered: BytesMut,
}

impl Conn {
    pub async fn websocket(url: &str) -> Result<Self> {
        let config = WebSocketConfig::default()
            .read_buffer_size(READ_CHUNK)
            .max_message_size(Some(MAX_FRAME));
        let (ws, _) = tokio_tungstenite::connect_async_with_config(url, Some(config), true).await?;
        Ok(Self::Ws(Box::new(ws)))
    }

    pub async fn webtransport(endpoints: &WtEndpoints, bot: usize) -> Result<Self> {
        let endpoint = &endpoints.endpoints[bot % endpoints.endpoints.len()];
        let session = endpoint.connect(&endpoints.url).await?;
        let (send, recv) = session.open_bi().await?.await?;
        Ok(Self::Wt(Box::new(WtConn {
            session,
            send,
            recv,
            chunk: [0; READ_CHUNK],
            buffered: BytesMut::new(),
        })))
    }

    pub async fn send(&mut self, frame: Vec<u8>) -> Result<()> {
        match self {
            Self::Ws(ws) => ws.send(Message::Binary(frame.into())).await?,
            Self::Wt(wt) => {
                let mut packet = Vec::with_capacity(4 + frame.len());
                packet.extend_from_slice(&protocol::stream_header(frame.len()));
                packet.extend_from_slice(&frame);
                wt.send.write_all(&packet).await?;
            }
        }
        Ok(())
    }

    /// 중간에 취소해도 받은 것을 잃지 않는다. 끊기면 이유를 오류로 돌려준다.
    pub async fn recv(&mut self) -> Result<Inbound> {
        match self {
            Self::Ws(ws) => loop {
                match ws.next().await {
                    Some(Ok(Message::Binary(payload))) => {
                        return Ok(Inbound {
                            payload,
                            datagram: false,
                        });
                    }
                    Some(Ok(Message::Close(Some(close)))) => {
                        bail!("서버가 닫음: {} {}", close.code, close.reason)
                    }
                    Some(Ok(Message::Close(None))) | None => bail!("서버가 닫음"),
                    Some(Ok(Message::Text(_))) => bail!("서버가 텍스트 메시지를 보냄"),
                    Some(Ok(_)) => {}
                    Some(Err(e)) => return Err(e.into()),
                }
            },
            Self::Wt(wt) => wt.recv().await,
        }
    }

    pub async fn close(self) {
        match self {
            Self::Ws(mut ws) => {
                // 상대가 이미 끊었으면 실패하지만 어차피 닫는 중이다.
                // `ws.close`는 함께 빌드하는 크레이트에 따라 `SinkExt`의 것으로 풀릴 수 있다.
                let close = WebSocketStream::close(&mut ws, None);
                let _ = tokio::time::timeout(Duration::from_secs(2), close).await;
            }
            Self::Wt(wt) => wt.session.close(VarInt::from_u32(0), b""),
        }
    }
}

impl WtConn {
    async fn recv(&mut self) -> Result<Inbound> {
        loop {
            if let Some(payload) = take_frame(&mut self.buffered)? {
                return Ok(Inbound {
                    payload,
                    datagram: false,
                });
            }
            tokio::select! {
                read = self.recv.read(&mut self.chunk) => match read? {
                    Some(n) => self.buffered.extend_from_slice(&self.chunk[..n]),
                    None => bail!("서버가 스트림을 닫음"),
                },
                datagram = self.session.receive_datagram() => {
                    return Ok(Inbound { payload: datagram?.payload(), datagram: true });
                }
            }
        }
    }
}

/// 스트림에는 프레임마다 `u32` 길이가 앞에 붙는다.
fn take_frame(buffered: &mut BytesMut) -> Result<Option<Bytes>> {
    let Some(header) = buffered.first_chunk::<4>() else {
        return Ok(None);
    };
    let len = u32::from_le_bytes(*header) as usize;
    if len > MAX_FRAME {
        bail!("프레임 길이가 {len}바이트로 왔다");
    }
    if buffered.len() < 4 + len {
        return Ok(None);
    }
    buffered.advance(4);
    Ok(Some(buffered.split_to(len).freeze()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_cut_out_of_a_stream_split_anywhere() {
        let mut wire = Vec::new();
        for frame in [&b"abc"[..], b"", b"defgh"] {
            wire.extend_from_slice(&protocol::stream_header(frame.len()));
            wire.extend_from_slice(frame);
        }
        let mut buffered = BytesMut::new();
        let mut frames = Vec::new();
        for byte in wire {
            buffered.extend_from_slice(&[byte]);
            while let Some(frame) = take_frame(&mut buffered).unwrap() {
                frames.push(frame);
            }
        }
        assert_eq!(frames, [&b"abc"[..], b"", b"defgh"]);
    }

    #[test]
    fn absurd_length_is_an_error() {
        let mut buffered = BytesMut::from(&u32::MAX.to_le_bytes()[..]);
        assert!(take_frame(&mut buffered).is_err());
    }
}
