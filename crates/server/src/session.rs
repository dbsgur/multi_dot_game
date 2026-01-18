//! 접속 하나의 처음부터 끝까지.

use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use anyhow::Result;
use bytes::Bytes;
use protocol::{ClientMsg, PROTOCOL_VERSION, ServerMsg, Wire, begin_frame, decode_client, kick};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{self, MissedTickBehavior, timeout};

use crate::app::App;
use crate::game::{ClientLink, Command, Packet, SessionKey};
use crate::limits::TokenBucket;
use crate::link::{PING_EVERY, Received, Sink, Source};
use crate::metrics::Metrics;
use crate::store::TokenHash;

/// 접속한 뒤 `Hello`를 보내기까지 기다리는 시간.
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(10);
/// 끊기로 한 뒤 마지막 메시지를 보내려고 기다리는 시간.
const FAREWELL_TIMEOUT: Duration = Duration::from_secs(2);
const DRAIN_TIMEOUT: Duration = Duration::from_secs(1);

/// 보내지 못하고 쌓일 수 있는 양. 넘으면 `SLOW`로 끊는다. WebSocket에서 약 12초치다.
const SEND_QUEUE: usize = 128;
const PONG_QUEUE: usize = 8;
const HELLO_OP: u8 = 0x01;

pub async fn serve(app: Arc<App>, mut source: Source, sink: Sink) {
    let Ok(Some(hello)) = timeout(HELLO_TIMEOUT, source.next_frame()).await else {
        return;
    };
    let (packet_tx, packets) = mpsc::channel(SEND_QUEUE);
    let (kick_tx, kicks) = mpsc::channel(1);
    let client = ClientLink {
        datagrams: sink.has_datagrams(),
        packets: packet_tx,
        kick: kick_tx.clone(),
    };
    let mut writer = Writer {
        sink,
        metrics: Arc::clone(&app.metrics),
        tick: 0,
    };

    match timeout(LOGIN_TIMEOUT, login(&app, &hello, client)).await {
        Ok(Ok(session)) => {
            let (pong_tx, pongs) = mpsc::channel(PONG_QUEUE);
            let mut write = std::pin::pin!(writer.run(packets, kicks, pongs));
            tokio::select! {
                violation = read_loop(&app, &mut source, session, pong_tx) => {
                    if let Some(reason) = violation {
                        _ = kick_tx.try_send(reason);
                        write.await;
                    }
                }
                () = &mut write => {}
            }
            _ = app.game.send(Command::Leave { session }).await;
        }
        Ok(Err(Refusal::Kick(reason))) => writer.farewell(reason).await,
        Ok(Err(Refusal::Failed(error))) => {
            tracing::error!(%error, "로그인 처리 실패");
            writer.login_failed().await;
        }
        Err(_) => {
            tracing::error!("로그인 처리가 너무 오래 걸려 끊었습니다");
            writer.login_failed().await;
        }
    }
    _ = timeout(DRAIN_TIMEOUT, source.drain()).await;
}

enum Refusal {
    Kick(u8),
    Failed(anyhow::Error),
}

impl From<anyhow::Error> for Refusal {
    fn from(error: anyhow::Error) -> Self {
        Self::Failed(error)
    }
}

async fn login(app: &App, hello: &[u8], client: ClientLink) -> Result<SessionKey, Refusal> {
    // 버전이 다르면 나머지 형식도 다를 수 있으므로 버전부터 본다.
    if let &[HELLO_OP, version, ..] = hello
        && version != PROTOCOL_VERSION
    {
        return Err(Refusal::Kick(kick::VERSION));
    }
    let Ok(ClientMsg::Hello { token, .. }) = decode_client(hello) else {
        return Err(Refusal::Kick(kick::BAD_TOKEN));
    };
    let character = app
        .store
        .find(&TokenHash::of(&token))
        .await?
        .ok_or(Refusal::Kick(kick::BAD_TOKEN))?;

    // 같은 캐릭터의 로그인이 겹치면, 한쪽이 저장소에서 읽는 사이에 다른 쪽이
    // 들어갔다 나와서 옛 상태로 들어가게 될 수 있다. 한 번에 하나씩 처리한다.
    let _turn = app.login_turn(character).lock().await;

    let closed = || Refusal::Kick(kick::SHUTDOWN);
    let (reply, unsaved) = oneshot::channel();
    let evict = Command::Evict { character, reply };
    app.game.send(evict).await.map_err(|_| closed())?;
    let save = match unsaved.await.map_err(|_| closed())? {
        Some(save) => save,
        // 오래 들어오지 않아 방금 지워졌으면 토큰도 함께 사라졌다.
        None => app
            .store
            .load(character)
            .await?
            .ok_or(Refusal::Kick(kick::BAD_TOKEN))?,
    };

    let (reply, joined) = oneshot::channel();
    let join = Command::Join {
        character,
        save,
        client,
        reply,
    };
    app.game.send(join).await.map_err(|_| closed())?;
    joined
        .await
        .map_err(|_| closed())?
        .ok_or(Refusal::Kick(kick::SERVER_FULL))
}

/// 접속이 끝날 때까지 읽는다. 규칙을 어겨서 끊어야 하면 그 이유를 돌려준다.
async fn read_loop(
    app: &App,
    source: &mut Source,
    session: SessionKey,
    pongs: mpsc::Sender<u32>,
) -> Option<u8> {
    let config = &app.config;
    let mut bucket = TokenBucket::new(
        config.messages_per_sec,
        config.messages_burst,
        Instant::now(),
    );
    while let Some(received) = source.next().await {
        if !bucket.take(Instant::now()) {
            return Some(kick::RATE_LIMIT);
        }
        let Received::Frame(frame) = received else {
            continue;
        };
        match decode_client(&frame) {
            // 게임 루프를 거치지 않아야 네트워크 왕복 시간만 잴 수 있다.
            Ok(ClientMsg::Ping { t }) => _ = pongs.try_send(t),
            Ok(msg) => {
                let message = Command::Message { session, msg };
                if app.game.send(message).await.is_err() {
                    return Some(kick::SHUTDOWN);
                }
            }
            Err(error) => {
                tracing::debug!(%error, "잘못된 메시지");
                return None;
            }
        }
    }
    None
}

struct Writer {
    sink: Sink,
    metrics: Arc<Metrics>,
    /// 마지막으로 보낸 프레임의 틱.
    tick: u32,
}

enum Job {
    Packet(Packet),
    Pong(u32),
    Ping,
}

impl Writer {
    /// 접속이 끊기거나 `kicks`에 이유가 올 때까지 보낸다.
    async fn run(
        &mut self,
        mut packets: mpsc::Receiver<Packet>,
        mut kicks: mpsc::Receiver<u8>,
        mut pongs: mpsc::Receiver<u32>,
    ) {
        let mut ping = time::interval_at(time::Instant::now() + PING_EVERY, PING_EVERY);
        ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let job = tokio::select! {
                biased;
                Some(reason) = kicks.recv() => return self.farewell(reason).await,
                packet = packets.recv() => match packet {
                    Some(packet) => Job::Packet(packet),
                    None => return,
                },
                Some(t) = pongs.recv() => Job::Pong(t),
                _ = ping.tick() => Job::Ping,
            };

            let kicked = {
                let mut write = std::pin::pin!(self.write(job));
                tokio::select! {
                    result = &mut write => {
                        if result.is_err() {
                            return;
                        }
                        None
                    }
                    // 쓰다 만 프레임 뒤에는 아무것도 보낼 수 없으므로 마저 쓸 시간을 준다.
                    Some(reason) = kicks.recv() => {
                        let Ok(Ok(())) = timeout(FAREWELL_TIMEOUT, write).await else {
                            return;
                        };
                        Some(reason)
                    }
                }
            };
            if let Some(reason) = kicked {
                return self.farewell(reason).await;
            }
        }
    }

    async fn write(&mut self, job: Job) -> Result<()> {
        match job {
            Job::Packet(Packet::Frame(frame)) => self.frame(frame).await,
            Job::Packet(Packet::Datagram(datagram)) => {
                self.sink.send_datagram(&datagram);
                self.metrics
                    .datagram_bytes
                    .fetch_add(datagram.len() as u64, Relaxed);
                Ok(())
            }
            Job::Pong(t) => self.message(&ServerMsg::Pong { t }).await,
            Job::Ping => self.sink.ping().await,
        }
    }

    async fn frame(&mut self, frame: Bytes) -> Result<()> {
        if let Some(tick) = frame.first_chunk() {
            self.tick = u32::from_le_bytes(*tick);
        }
        let sent = self.sink.send_frame(frame).await?;
        self.metrics.reliable_bytes.fetch_add(sent as u64, Relaxed);
        Ok(())
    }

    /// 게임 루프 밖에서 만든 메시지 하나.
    async fn message(&mut self, msg: &ServerMsg) -> Result<()> {
        let mut frame = begin_frame(self.tick);
        msg.put(&mut frame);
        self.frame(frame.into()).await
    }

    async fn farewell(&mut self, reason: u8) {
        self.goodbye(reason, kick_text(reason)).await;
    }

    /// 우리 쪽 문제로 들여보내지 못했다. 따로 정해진 이유가 없어, 잠시 뒤 다시 접속하라는
    /// 뜻이 같은 `SHUTDOWN`에 문구만 바꿔 보낸다.
    async fn login_failed(&mut self) {
        let text = "지금은 캐릭터를 불러올 수 없습니다. 잠시 뒤 다시 접속해 주세요.";
        self.goodbye(kick::SHUTDOWN, text).await;
    }

    async fn goodbye(&mut self, reason: u8, text: &str) {
        let goodbye = async {
            let text = text.to_owned();
            self.message(&ServerMsg::Kick { reason, text }).await?;
            self.sink.finish().await
        };
        _ = timeout(FAREWELL_TIMEOUT, goodbye).await;
    }
}

fn kick_text(reason: u8) -> &'static str {
    match reason {
        kick::BAD_TOKEN => "로그인 정보가 올바르지 않습니다. 처음부터 다시 시작해 주세요.",
        kick::VERSION => "새 버전이 나왔습니다. 새로고침해 주세요.",
        kick::REPLACED => "다른 곳에서 접속해 이 접속을 끊었습니다.",
        kick::RATE_LIMIT => "요청을 너무 많이 보내 접속을 끊었습니다.",
        kick::SERVER_FULL => "서버가 가득 찼습니다. 잠시 뒤 다시 시도해 주세요.",
        kick::SHUTDOWN => "서버를 다시 시작합니다. 잠시 뒤 다시 접속해 주세요.",
        kick::SLOW => "네트워크가 느려 접속이 끊어졌습니다.",
        _ => "접속이 끊어졌습니다.",
    }
}
