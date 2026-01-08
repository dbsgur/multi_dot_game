//! WebTransport 접속.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::time::timeout;
use wtransport::endpoint::IncomingSession;
use wtransport::endpoint::endpoint_side::Server;
use wtransport::quinn::TransportConfig;
use wtransport::{Endpoint, ServerConfig};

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

pub fn open(addr: SocketAddr, certificate: &Certificate) -> Result<Endpoint<Server>> {
    let socket = bind(addr).with_context(|| format!("WebTransport 주소 {addr} 열기 실패"))?;
    let config = ServerConfig::builder()
        .with_bind_socket(socket)
        .with_custom_tls_and_transport(certificate.for_web_transport()?, transport())
        .build();
    Ok(Endpoint::server(config)?)
}

/// 새로 들어오는 접속부터 새 인증서를 쓴다.
pub fn reload(endpoint: &Endpoint<Server>, certificate: &Certificate) -> Result<()> {
    let config = ServerConfig::builder()
        .with_bind_default(0)
        .with_custom_tls_and_transport(certificate.for_web_transport()?, transport())
        .build();
    Ok(endpoint.reload_config(config, false)?)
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

pub async fn accept(app: Arc<App>, endpoint: Arc<Endpoint<Server>>) {
    loop {
        let incoming = endpoint.accept().await;
        let app = Arc::clone(&app);
        tokio::spawn(async move {
            if let Err(error) = open_session(app, incoming).await {
                tracing::debug!(%error, "WebTransport 접속 실패");
            }
        });
    }
}

async fn open_session(app: Arc<App>, incoming: IncomingSession) -> Result<()> {
    let request = timeout(HELLO_TIMEOUT, incoming).await??;
    if request.path() != PATH {
        request.not_found().await;
        return Ok(());
    }
    if !app.config.allows_origin(request.origin()) {
        request.forbidden().await;
        return Ok(());
    }
    // 주소를 속인 패킷이 남의 한도를 쓰지 못하게 연결이 맺어진 뒤에 센다.
    let client = ClientKey::from(request.remote_address().ip());
    let Some(permit) = app.connections.acquire(client) else {
        request.too_many_requests().await;
        return Ok(());
    };

    let connection = request.accept().await?;
    let gauge = app.metrics.count_connection(Transport::WebTransport);
    let (stream, source) = timeout(HELLO_TIMEOUT, connection.accept_bi()).await??;
    let sink = Sink::WebTransport { connection, stream };
    let tracker = app.sessions.clone();
    tracker
        .track_future(session::serve(app, Source::WebTransport(source), sink))
        .await;
    drop((gauge, permit));
    Ok(())
}
