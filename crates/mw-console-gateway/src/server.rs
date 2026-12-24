use crate::assets::{self, asset, CAMERA_ATLAS};
use crate::camera::CameraHub;
use crate::command::CommandSink;
use crate::command_http::command;
use crate::gateway::{Gateway, GatewayError};
use crate::http::{read_request, reply, reply_bytes, reply_png, reply_wasm, Request};
use crate::map::MapService;
use crate::map_http;
use crate::orders::OrderBoard;
use crate::source::ViewSource;
use crate::subscribe::subscribe;
use mw_console_auth::AuthError;
use serde_json::{json, Value};
use std::io;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
mod handle_ops;
pub(crate) use handle_ops::auth;
use handle_ops::handle;

/// Tunables for [`serve`].
#[derive(Debug, Clone, Copy)]
pub struct ServeConfig {
    /// Open connections above this are refused with 503.
    pub max_connections: usize,
    /// How often a subscription checks for a new view version.
    pub poll_ms: u64,
}

impl Default for ServeConfig {
    fn default() -> Self {
        Self {
            max_connections: 64,
            poll_ms: 500,
        }
    }
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// What a gateway serves besides pairing.
pub struct Services {
    /// Overview views.
    pub view: Arc<dyn ViewSource>,
    /// Optional world map.
    pub map: Option<Arc<MapService>>,
    /// Optional command channel. Without it `POST /api/command` answers 404.
    pub commands: Option<Arc<dyn CommandSink>>,
    /// Optional cameras. Without them `GET /api/cameras` answers 404.
    pub cameras: Option<Arc<CameraHub>>,
    /// Optional storage-network order page. Without it `GET /api/orders`
    /// answers 404.
    pub orders: Option<Arc<OrderBoard>>,
}

/// Accepts connections until the listener fails. Each connection gets a
/// thread. The gateway speaks plain HTTP: bind loopback, or put a TLS proxy in
/// front (see `docs/design/web/security.md`).
pub fn serve(
    listener: TcpListener,
    gateway: Arc<Gateway>,
    source: Arc<dyn ViewSource>,
    cfg: ServeConfig,
) -> io::Result<()> {
    serve_with(
        listener,
        gateway,
        Arc::new(Services {
            view: source,
            map: None,
            commands: None,
            cameras: None,
            orders: None,
        }),
        cfg,
    )
}

/// Like [`serve`], with the optional map. A map gets a background thread
/// that releases dirty tiles every 250 ms. Never returns unless accepting fails.
pub fn serve_with(
    listener: TcpListener,
    gateway: Arc<Gateway>,
    services: Arc<Services>,
    cfg: ServeConfig,
) -> io::Result<()> {
    serve_until(
        listener,
        gateway,
        services,
        cfg,
        Arc::new(AtomicBool::new(false)),
    )
}

/// Like [`serve_with`], but returns `Ok(())` soon after `stop` becomes true,
/// closing the listener. Open WebSocket sessions end when their browser closes.
/// Hosts that start and stop a gateway with each game use this.
pub fn serve_until(
    listener: TcpListener,
    gateway: Arc<Gateway>,
    services: Arc<Services>,
    cfg: ServeConfig,
    stop: Arc<AtomicBool>,
) -> io::Result<()> {
    if let Some(m) = &services.map {
        let (m, stop) = (m.clone(), stop.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(250));
                m.refresh(now_ms());
            }
        });
    }
    listener.set_nonblocking(true)?;
    let open = Arc::new(AtomicUsize::new(0));
    while !stop.load(Ordering::Relaxed) {
        let mut socket = match listener.accept() {
            Ok((socket, _)) => socket,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(25));
                continue;
            }
            Err(e) => return Err(e),
        };
        socket.set_nonblocking(false)?;
        if open.fetch_add(1, Ordering::SeqCst) >= cfg.max_connections {
            open.fetch_sub(1, Ordering::SeqCst);
            let _ = reply(&mut socket, "503 Service Unavailable", "text/plain", "忙");
            continue;
        }
        let (g, s, o) = (gateway.clone(), services.clone(), open.clone());
        std::thread::spawn(move || {
            let _ = socket.set_write_timeout(Some(Duration::from_secs(3)));
            let _ = socket.set_read_timeout(Some(Duration::from_secs(3)));
            if handle(&mut socket, (&g, &s), cfg).is_err() {
                let _ = reply(&mut socket, "400 Bad Request", "text/plain", "请求无效");
            }
            o.fetch_sub(1, Ordering::SeqCst);
        });
    }
    Ok(())
}

pub(crate) fn fail(socket: &mut TcpStream, e: GatewayError) -> io::Result<()> {
    let (status, text) = match e {
        GatewayError::Auth(AuthError::Unknown | AuthError::CodeUsed | AuthError::CodeExpired) => {
            ("401 Unauthorized", "配对码或令牌无效")
        }
        GatewayError::Auth(AuthError::TooManyDevices) => ("409 Conflict", "设备数已达上限"),
        GatewayError::Auth(_) => ("401 Unauthorized", "令牌已失效，请重新配对"),
        GatewayError::RateLimited(_) => ("429 Too Many Requests", "请求过于频繁"),
        GatewayError::Storage | GatewayError::Random => {
            ("500 Internal Server Error", "服务暂不可用")
        }
    };
    reply(socket, status, "text/plain", text)
}
