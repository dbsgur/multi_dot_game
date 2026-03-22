//! 진짜 서버를 띄우고 진짜 클라이언트로 접속하는 도구.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures_util::{SinkExt, StreamExt};
use protocol::{
    ClientMsg, PROTOCOL_VERSION, ServerMsg, decode_frame, encode_client, stream_header,
};
use serde_json::{Value, json};
use server::{Config, Server};
use sqlx::ConnectOptions as _;
use sqlx::postgres::PgConnectOptions;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};
use wtransport::endpoint::ConnectOptions;
use wtransport::quinn;
use wtransport::tls::Sha256Digest;
use wtransport::{ClientConfig, Connection, Endpoint, RecvStream, SendStream};

pub const PATIENCE: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    WebSocket,
    WebTransport,
}

pub const BOTH: [Via; 2] = [Via::WebSocket, Via::WebTransport];

/// 빈 포트에 뜨고 한도가 넉넉한 설정.
pub fn config() -> Config {
    config_storing_in("MEMORY_STORE", "1")
}

/// 이 데이터베이스에 저장하는 설정.
pub fn config_on(database: &PgConnectOptions) -> Config {
    config_storing_in("DATABASE_URL", database.to_url_lossy().as_str())
}

fn config_storing_in(name: &str, value: &str) -> Config {
    let mut config = Config::from_vars(|asked| (asked == name).then(|| value.to_owned())).unwrap();
    config.http_addr = "127.0.0.1:0".parse().unwrap();
    config.wt_addr = Some("127.0.0.1:0".parse().unwrap());
    config.guests_per_hour = 1000;
    config.guests_per_day = 1000;
    config.connections_per_ip = 1000;
    config
}

pub struct Response {
    pub status: u16,
    pub head: String,
    pub body: String,
}

impl Response {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("JSON이 아님: {}", self.body))
    }

    pub fn token(&self) -> String {
        assert_eq!(self.status, 200, "{}", self.body);
        self.json()["token"].as_str().unwrap().to_owned()
    }

    pub fn error(&self) -> (u16, String) {
        let json = self.json();
        assert!(!json["message"].as_str().unwrap().is_empty());
        (self.status, json["error"].as_str().unwrap().to_owned())
    }
}

pub async fn http(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &str,
    body: &str,
) -> Response {
    let stream = TcpStream::connect(addr).await.unwrap();
    http_over(stream, method, path, headers, body).await
}

pub async fn http_over(
    mut stream: impl AsyncRead + AsyncWrite + Unpin,
    method: &str,
    path: &str,
    headers: &str,
    body: &str,
) -> Response {
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\
         Content-Length: {}\r\n{headers}\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    // TLS에서는 상대가 인사 없이 닫으면 오류가 나지만 본문은 다 받았다.
    _ = stream.read_to_string(&mut response).await;
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    Response {
        status: head.split(' ').nth(1).unwrap().parse().unwrap(),
        head: head.to_lowercase(),
        body: body.to_owned(),
    }
}

pub async fn get(server: &Server, path: &str) -> Response {
    http(server.http_addr(), "GET", path, "", "").await
}

/// `token`이 비어 있지 않으면 `Authorization`에 넣는다.
pub async fn post(server: &Server, path: &str, token: &str, body: Value) -> Response {
    let mut headers = "Content-Type: application/json\r\n".to_owned();
    if !token.is_empty() {
        headers += &format!("Authorization: Bearer {token}\r\n");
    }
    let body = body.to_string();
    http(server.http_addr(), "POST", path, &headers, &body).await
}

pub async fn post_guest(server: &Server, body: Value) -> Response {
    post(server, "/api/guest", "", body).await
}

/// 이 컴퓨터에서 `/admin`에 보낸다. `body`가 없으면 읽기만 한다. `path`에 한글을 그대로 써도 된다.
pub async fn admin(server: &Server, path: &str, body: Option<Value>) -> Response {
    let encode = |b: u8| match b.is_ascii() {
        true => char::from(b).to_string(),
        false => format!("%{b:02X}"),
    };
    let path: String = path.bytes().map(encode).collect();
    match body {
        Some(body) => post(server, &path, "", body).await,
        None => get(server, &path).await,
    }
}

/// 새 캐릭터의 토큰.
pub async fn guest(server: &Server, nickname: &str) -> String {
    let response = post_guest(server, json!({ "nickname": nickname, "weapon": 2 })).await;
    response.token()
}

/// 가입한 새 캐릭터의 토큰. 비밀번호는 [`PASSWORD`].
pub async fn member(server: &Server, nickname: &str, id: &str) -> String {
    let body = json!({ "nickname": nickname, "weapon": 2, "id": id, "password": PASSWORD });
    post(server, "/api/register", "", body).await.token()
}

pub const PASSWORD: &str = "correct horse";

pub async fn login(server: &Server, id: &str, password: &str) -> Response {
    let body = json!({ "id": id, "password": password });
    post(server, "/api/login", "", body).await
}

type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

enum Link {
    WebSocket(Box<WsStream>),
    WebTransport {
        connection: Connection,
        send: SendStream,
        recv: RecvStream,
        buffer: Vec<u8>,
    },
}

/// 서버의 메시지를 받아 두는 클라이언트.
pub struct Client {
    link: Link,
    inbox: VecDeque<ServerMsg>,
    pub datagrams: usize,
    pub last_tick: u32,
}

pub async fn connect_websocket(server: &Server, origin: Option<&str>) -> Result<WsStream, WsError> {
    let url = format!("ws://{}/ws", server.http_addr());
    let mut request = url.into_client_request()?;
    if let Some(origin) = origin {
        request
            .headers_mut()
            .insert("Origin", origin.parse().unwrap());
    }
    Ok(connect_async(request).await?.0)
}

pub async fn connect_web_transport(
    url: &str,
    cert_hash: &str,
    origin: Option<&str>,
) -> anyhow::Result<Connection> {
    let config = trusting(cert_hash);
    let mut options = ConnectOptions::builder(url);
    if let Some(origin) = origin {
        options = options.add_header("origin", origin);
    }
    Ok(Endpoint::client(config)?.connect(options.build()).await?)
}

fn trusting(cert_hash: &str) -> ClientConfig {
    let hash: [u8; 32] = STANDARD.decode(cert_hash).unwrap().try_into().unwrap();
    ClientConfig::builder()
        .with_bind_default()
        .with_server_certificate_hashes([Sha256Digest::new(hash)])
        .build()
}

/// WebTransport 절차를 하나도 밟지 않은 QUIC 연결.
pub async fn connect_quic(server: &Server) -> quinn::Connection {
    let info = get(server, "/api/info").await.json();
    let config = trusting(info["wt"]["cert_hash"].as_str().unwrap());
    let url = info["wt"]["url"].as_str().unwrap();
    let addr = url.trim_start_matches("https://").trim_end_matches("/wt");
    quinn::Endpoint::client("127.0.0.1:0".parse().unwrap())
        .unwrap()
        .connect_with(
            config.quic_config().clone(),
            addr.parse().unwrap(),
            "localhost",
        )
        .unwrap()
        .await
        .unwrap()
}

impl Client {
    /// 연결만 맺고 아직 `Hello`는 보내지 않는다.
    pub async fn connect(server: &Server, via: Via) -> Self {
        match via {
            Via::WebSocket => Self::over_websocket(connect_websocket(server, None).await.unwrap()),
            Via::WebTransport => {
                let info = get(server, "/api/info").await.json();
                let url = info["wt"]["url"].as_str().unwrap();
                let hash = info["wt"]["cert_hash"].as_str().unwrap();
                let connection = connect_web_transport(url, hash, None).await.unwrap();
                Self::over_web_transport(connection).await
            }
        }
    }

    pub fn over_websocket(stream: WsStream) -> Self {
        Self::new(Link::WebSocket(Box::new(stream)))
    }

    pub async fn over_web_transport(connection: Connection) -> Self {
        let (send, recv) = connection.open_bi().await.unwrap().await.unwrap();
        Self::new(Link::WebTransport {
            connection,
            send,
            recv,
            buffer: Vec::new(),
        })
    }

    fn new(link: Link) -> Self {
        Self {
            link,
            inbox: VecDeque::new(),
            datagrams: 0,
            last_tick: 0,
        }
    }

    pub async fn hello(&mut self, token: &str) {
        self.send(&ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            token: token.to_owned(),
        })
        .await;
    }

    /// 접속하고 `Welcome`까지 받는다. (id, x, y)
    pub async fn join(server: &Server, via: Via, token: &str) -> (Self, (u16, i16, i16)) {
        let mut client = Self::connect(server, via).await;
        client.hello(token).await;
        let me = client.welcome().await;
        (client, me)
    }

    pub async fn welcome(&mut self) -> (u16, i16, i16) {
        self.expect("Welcome", |msg| match msg {
            ServerMsg::Welcome { self_id, x, y, .. } => Some((*self_id, *x, *y)),
            _ => None,
        })
        .await
    }

    pub async fn send(&mut self, msg: &ClientMsg) {
        self.send_raw(encode_client(msg)).await;
    }

    pub async fn send_raw(&mut self, frame: Vec<u8>) {
        // 서버가 이미 끊었으면 실패할 수 있다. 끊긴 이유는 받는 쪽에서 확인한다.
        match &mut self.link {
            Link::WebSocket(ws) => _ = ws.send(Message::Binary(frame.into())).await,
            Link::WebTransport { send, .. } => {
                _ = send.write_all(&stream_header(frame.len())).await;
                _ = send.write_all(&frame).await;
            }
        }
    }

    /// WebSocket의 ping. 브라우저에서는 보낼 수 없다.
    pub async fn websocket_ping(&mut self) {
        if let Link::WebSocket(ws) = &mut self.link {
            _ = ws.send(Message::Ping(Default::default())).await;
        }
    }

    /// 받아들여질 때까지 기다리며 한 칸 걷고, 도착한 자리를 돌려준다.
    pub async fn walk(&mut self, seq: u16, dir: u8) -> (i16, i16) {
        self.step(seq, dir).await;
        self.expect("StepAck", |msg| match msg {
            ServerMsg::StepAck { seq: got, x, y, .. } => (*got == seq).then_some((*x, *y)),
            _ => None,
        })
        .await
    }

    pub async fn step(&mut self, seq: u16, dir: u8) {
        self.send(&ClientMsg::Step { seq, dir }).await;
    }

    /// `pick`이 고르는 메시지가 올 때까지 기다린다. 그 앞의 것은 버린다.
    pub async fn expect<T>(&mut self, what: &str, pick: impl Fn(&ServerMsg) -> Option<T>) -> T {
        let wait = async {
            loop {
                while let Some(msg) = self.inbox.pop_front() {
                    if let Some(found) = pick(&msg) {
                        return found;
                    }
                }
                assert!(self.receive().await, "{what}을 기다리다 끊김");
            }
        };
        timeout(PATIENCE, wait)
            .await
            .unwrap_or_else(|_| panic!("{what}이 오지 않음"))
    }

    pub async fn say(&mut self, text: &str) {
        let text = text.to_owned();
        self.send(&ClientMsg::Chat { text }).await;
    }

    /// `part`가 들어 있는 채팅을 기다려 (채널, 글)을 돌려준다.
    pub async fn hear(&mut self, part: &str) -> (u8, String) {
        self.expect(part, |msg| match msg {
            ServerMsg::Chat { channel, text, .. } => {
                text.contains(part).then(|| (*channel, text.clone()))
            }
            _ => None,
        })
        .await
    }

    /// 끊길 때까지 기다리고, 받았다면 `Kick`의 이유를 돌려준다.
    pub async fn kicked(&mut self) -> Option<u8> {
        self.farewell().await.map(|(reason, _)| reason)
    }

    /// 끊길 때까지 기다리고, 받았다면 `Kick`의 이유와 글을 돌려준다.
    pub async fn farewell(&mut self) -> Option<(u8, String)> {
        let wait = async { while self.receive().await {} };
        timeout(PATIENCE, wait).await.expect("끊기지 않음");
        let kicks: Vec<(u8, String)> = self
            .inbox
            .drain(..)
            .filter_map(|msg| match msg {
                ServerMsg::Kick { reason, text } => {
                    assert!(!text.is_empty());
                    Some((reason, text))
                }
                _ => None,
            })
            .collect();
        assert!(kicks.len() <= 1);
        kicks.into_iter().next()
    }

    /// `duration` 동안 받은 메시지 전부.
    pub async fn collect(&mut self, duration: Duration) -> Vec<ServerMsg> {
        _ = timeout(duration, async { while self.receive().await {} }).await;
        self.inbox.drain(..).collect()
    }

    /// 프레임 하나를 받는다. 끊겼으면 `false`.
    async fn receive(&mut self) -> bool {
        let frame = match &mut self.link {
            Link::WebSocket(ws) => loop {
                match ws.next().await {
                    Some(Ok(Message::Binary(frame))) => break frame.to_vec(),
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                    _ => return false,
                }
            },
            Link::WebTransport {
                connection,
                recv,
                buffer,
                ..
            } => loop {
                if let Some((len, rest)) = buffer.split_first_chunk()
                    && let Some(frame) = rest.get(..u32::from_le_bytes(*len) as usize)
                {
                    let frame = frame.to_vec();
                    buffer.drain(..4 + frame.len());
                    break frame;
                }
                let mut chunk = [0; 4096];
                tokio::select! {
                    read = recv.read(&mut chunk) => match read {
                        Ok(Some(len)) => buffer.extend_from_slice(&chunk[..len]),
                        _ => return false,
                    },
                    Ok(datagram) = connection.receive_datagram() => {
                        self.datagrams += 1;
                        let (_, msgs) = decode_frame(&datagram).unwrap();
                        self.inbox.extend(msgs);
                    }
                }
            },
        };
        let (tick, msgs) = decode_frame(&frame).unwrap();
        assert!(tick >= self.last_tick);
        self.last_tick = tick;
        self.inbox.extend(msgs);
        true
    }
}
