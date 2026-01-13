//! WebTransport 접속.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::time::timeout;
use wtransport::endpoint::IncomingSessionFuture;
use wtransport::quinn::crypto::rustls::QuicServerConfig;
use wtransport::quinn::{
    self, Endpoint, EndpointConfig, Incoming, ServerConfig, TokioRuntime, TransportConfig, VarInt,
};
use wtransport::{Connection, RecvStream, SendStream};

use crate::app::App;
use crate::limits::ClientKey;
use crate::link::{Sink, Source};
use crate::metrics::Transport;
use crate::session::{self, HELLO_TIMEOUT};
use crate::tls::Certificate;

const PATH: &str = "/wt";
const KEEP_ALIVE: Duration = Duration::from_secs(5);
const IDLE_TIMEOUT: Duration = Duration::from_secs(20);

/// 틱마다 접속자 전원에게 한꺼번에 보내고 답도 한꺼번에 오므로 커널 버퍼를 크게 잡는다.
/// 운영체제가 허용하는 만큼만 적용된다.
const SOCKET_BUFFER: usize = 4 * 1024 * 1024;
/// 받지 않는 상대에게 쌓아 둘 수 있는 양. 작아야 느린 접속을 제때 알아챈다.
const SEND_WINDOW: u64 = 256 * 1024;
/// 다 못 보낸 이동은 쌓아 두지 않고 오래된 것부터 버린다.
const DATAGRAM_SEND_BUFFER: usize = 16 * 1024;
/// 클라이언트는 작은 메시지만 보낸다.
const RECEIVE_WINDOW: u32 = 64 * 1024;
const STREAM_RECEIVE_WINDOW: u32 = 16 * 1024;
const DATAGRAM_RECEIVE_BUFFER: usize = 16 * 1024;
/// 세션용 하나와 게임용 하나, 그리고 HTTP/3가 쓰는 것들.
const MAX_STREAMS: u32 = 8;

pub fn open(addr: SocketAddr, certificate: &Certificate) -> Result<Endpoint> {
    let socket = bind(addr).with_context(|| format!("WebTransport 주소 {addr} 열기 실패"))?;
    Ok(Endpoint::new(
        EndpointConfig::default(),
        Some(server_config(certificate)?),
        socket,
        Arc::new(TokioRuntime),
    )?)
}

/// 새로 들어오는 접속부터 새 인증서를 쓴다.
pub fn reload(endpoint: &Endpoint, certificate: &Certificate) -> Result<()> {
    endpoint.set_server_config(Some(server_config(certificate)?));
    Ok(())
}

fn server_config(certificate: &Certificate) -> Result<ServerConfig> {
    let crypto = QuicServerConfig::try_from(certificate.for_web_transport()?)?;
    let mut config = ServerConfig::with_crypto(Arc::new(crypto));
    config.transport_config(Arc::new(transport()));
    Ok(config)
}

fn bind(addr: SocketAddr) -> std::io::Result<std::net::UdpSocket> {
    let socket = Socket::new(Domain::for_address(addr), Type::DGRAM, Some(Protocol::UDP))?;
    if addr.is_ipv6() {
        socket.set_only_v6(false)?;
    }
    _ = socket.set_recv_buffer_size(SOCKET_BUFFER);
    _ = socket.set_send_buffer_size(SOCKET_BUFFER);
    socket.bind(&addr.into())?;
    Ok(socket.into())
}

fn transport() -> TransportConfig {
    let mut config = TransportConfig::default();
    config
        .keep_alive_interval(Some(KEEP_ALIVE))
        .max_idle_timeout(Some(
            IDLE_TIMEOUT.try_into().expect("timeout fits in a varint"),
        ))
        .max_concurrent_bidi_streams(MAX_STREAMS.into())
        .max_concurrent_uni_streams(MAX_STREAMS.into())
        .send_window(SEND_WINDOW)
        .receive_window(RECEIVE_WINDOW.into())
        .stream_receive_window(STREAM_RECEIVE_WINDOW.into())
        .datagram_send_buffer_size(DATAGRAM_SEND_BUFFER)
        .datagram_receive_buffer_size(Some(DATAGRAM_RECEIVE_BUFFER));
    config
}

pub async fn accept(app: Arc<App>, endpoint: Endpoint) {
    while let Some(incoming) = endpoint.accept().await {
        let app = Arc::clone(&app);
        tokio::spawn(async move {
            if let Err(error) = open_session(app, incoming).await {
                tracing::debug!(%error, "WebTransport 접속 실패");
            }
        });
    }
}

/// 어디서 끝나든 연결을 닫는다. 상대가 스트림을 쓰다 말면 wtransport가 띄운 작업이
/// 연결을 계속 들고 있어서, 우리 쪽 핸들을 놓는 것만으로는 닫히지 않는다.
struct CloseOnDrop(quinn::Connection);

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        self.0.close(VarInt::from_u32(0), b"");
    }
}

async fn open_session(app: Arc<App>, incoming: Incoming) -> Result<()> {
    let quic = timeout(HELLO_TIMEOUT, incoming).await??;
    let _close = CloseOnDrop(quic.clone());
    // 주소를 속인 패킷이 남의 한도를 쓰지 못하게 연결이 맺어진 뒤에 센다.
    let client = ClientKey::from(quic.remote_address().ip());
    let Some(permit) = app.connections.acquire(client) else {
        quic.close(VarInt::from_u32(0), b"connection_limit");
        return Ok(());
    };
    let gauge = app.metrics.count_connection(Transport::WebTransport);

    let accepted = timeout(HELLO_TIMEOUT, accept_session(&app, quic)).await??;
    let Some((connection, stream, source)) = accepted else {
        return Ok(());
    };
    let sink = Sink::WebTransport { connection, stream };
    let tracker = app.sessions.clone();
    tracker
        .track_future(session::serve(app, Source::WebTransport(source), sink))
        .await;
    drop((gauge, permit));
    Ok(())
}

/// 세션을 맺고 브라우저가 게임용 스트림을 열 때까지 기다린다. 받을 수 없는 요청이면 `None`.
async fn accept_session(
    app: &App,
    quic: quinn::Connection,
) -> Result<Option<(Connection, SendStream, RecvStream)>> {
    let request = IncomingSessionFuture::with_quic_connection(quic).await?;
    if request.path() != PATH {
        request.not_found().await;
        return Ok(None);
    }
    if !app.config.allows_origin(request.origin()) {
        request.forbidden().await;
        return Ok(None);
    }
    let connection = request.accept().await?;
    let (stream, source) = connection.accept_bi().await?;
    Ok(Some((connection, stream, source)))
}
