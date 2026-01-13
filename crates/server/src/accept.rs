//! 주소마다 동시에 열 수 있는 HTTP 연결 수.

use std::future::{Ready, ready};
use std::io;
use std::sync::Arc;

use axum::Extension;
use axum::middleware::AddExtension;
use axum_server::accept::Accept;
use tokio::net::TcpStream;
use tower_layer::Layer;

use crate::app::App;
use crate::limits::{ClientKey, ConnectionPermit};

/// 한도를 넘은 연결은 요청을 읽지 않고 끊는다. 요청마다 시간 제한이 있어도,
/// 연결 수를 막지 않으면 한 곳에서 파일과 메모리를 다 쓸 수 있다.
#[derive(Clone)]
pub struct Acceptor {
    pub app: Arc<App>,
}

impl Acceptor {
    fn admit(&self, stream: &TcpStream) -> io::Result<ConnectionPermit> {
        stream.set_nodelay(true)?;
        let client = ClientKey::from(stream.peer_addr()?.ip());
        self.app
            .http_connections
            .acquire(client)
            .ok_or_else(|| io::Error::other("한 주소의 HTTP 연결이 너무 많습니다"))
    }
}

impl<S> Accept<TcpStream, S> for Acceptor {
    type Stream = TcpStream;
    /// 허가를 서비스에 붙여 둔다. 서비스는 연결이 끝나거나 WebSocket으로 바뀔 때 버려지고,
    /// 그때부터 WebSocket은 접속 한도로 센다.
    type Service = AddExtension<S, Arc<ConnectionPermit>>;
    type Future = Ready<io::Result<(TcpStream, Self::Service)>>;

    fn accept(&self, stream: TcpStream, service: S) -> Self::Future {
        ready(self.admit(&stream).map(|permit| {
            let service = Extension(Arc::new(permit)).layer(service);
            (stream, service)
        }))
    }
}
