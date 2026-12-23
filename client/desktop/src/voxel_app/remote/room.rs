//! 房间码查询、UDP 打洞直连与中继回退。
//!
//! 流程：向中继发 `Lookup`，收到 `Found { port, host, .. }` 后先在同一个 UDP 套接字上尝试
//! 直接与 `host` 互发 `MWRP` 探测包；收到匹配回显就起一个仅监听本机回环的 `DirectTunnel`
//! 复用该已打通的套接字；超时或被拒则退回到中继转发端口 `relay_ip:port`。

use mw_relay::{decode, decode_punch, encode, encode_punch, Message, PunchMessage, ROOM_CODE_LEN};
use std::{
    net::{SocketAddr, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

const LOOKUP_TRIES: usize = 3;
const LOOKUP_WAIT: Duration = Duration::from_millis(500);
const PUNCH_INTERVAL: Duration = Duration::from_millis(200);
const PUNCH_TIMEOUT: Duration = Duration::from_millis(1200);
const KEEPALIVE: Duration = Duration::from_secs(10);
const IO_TIMEOUT: Duration = Duration::from_millis(150);
const BUFFER: usize = 65_536;

/// 本次房间码解析最终走的路径。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::voxel_app) enum RoomRoute {
    /// 打洞成功，经本机隧道直连房主。
    Direct,
    /// 打洞失败或未开启，经中继转发端口连接。
    Relay,
}

/// 持有已打洞直连的 UDP 套接字，并在 `127.0.0.1` 临时端口上转发给 `mw-net`。
pub(crate) struct DirectTunnel {
    local_addr: SocketAddr,
    stop: Arc<AtomicBool>,
}

impl DirectTunnel {
    fn start(remote_sock: UdpSocket, peer: SocketAddr) -> Result<Self, String> {
        let local_sock = UdpSocket::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let local_addr = local_sock.local_addr().map_err(|e| e.to_string())?;
        local_sock
            .set_read_timeout(Some(IO_TIMEOUT))
            .map_err(|e| e.to_string())?;
        remote_sock
            .set_read_timeout(Some(IO_TIMEOUT))
            .map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let client_addr: Arc<Mutex<Option<SocketAddr>>> = Arc::new(Mutex::new(None));

        let (tx_remote, rx_local, stop_up, slot_up) = (
            remote_sock.try_clone().map_err(|e| e.to_string())?,
            local_sock.try_clone().map_err(|e| e.to_string())?,
            stop.clone(),
            client_addr.clone(),
        );
        thread::spawn(move || {
            let mut buf = vec![0u8; BUFFER];
            let mut last_keepalive = Instant::now();
            while !stop_up.load(Ordering::Relaxed) {
                if last_keepalive.elapsed() >= KEEPALIVE {
                    let nonce = last_keepalive.elapsed().as_nanos() as u64;
                    let _ = tx_remote.send_to(&encode_punch(PunchMessage::Ping(nonce)), peer);
                    last_keepalive = Instant::now();
                }
                let Ok((n, from)) = rx_local.recv_from(&mut buf) else {
                    continue;
                };
                if !from.ip().is_loopback() {
                    continue;
                }
                *slot_up.lock().unwrap_or_else(|e| e.into_inner()) = Some(from);
                let _ = tx_remote.send_to(&buf[..n], peer);
            }
        });

        let (rx_remote, tx_local, stop_down, slot_down) =
            (remote_sock, local_sock, stop.clone(), client_addr);
        thread::spawn(move || {
            let mut buf = vec![0u8; BUFFER];
            while !stop_down.load(Ordering::Relaxed) {
                let Ok((n, from)) = rx_remote.recv_from(&mut buf) else {
                    continue;
                };
                if from != peer {
                    continue;
                }
                match decode_punch(&buf[..n]) {
                    Some(PunchMessage::Ping(nonce)) => {
                        let _ = rx_remote.send_to(&encode_punch(PunchMessage::Pong(nonce)), peer);
                        continue;
                    }
                    Some(PunchMessage::Pong(_)) => continue,
                    None => {}
                }
                if let Some(dst) = *slot_down.lock().unwrap_or_else(|e| e.into_inner()) {
                    let _ = tx_local.send_to(&buf[..n], dst);
                }
            }
        });

        Ok(Self { local_addr, stop })
    }

    pub(in crate::voxel_app) fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }
}

impl Drop for DirectTunnel {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// 房间码解析结果。
pub(in crate::voxel_app) struct ResolvedRoom {
    pub(in crate::voxel_app) addr: SocketAddr,
    pub(in crate::voxel_app) relay_fallback: SocketAddr,
    pub(in crate::voxel_app) route: RoomRoute,
    pub(in crate::voxel_app) tunnel: Option<DirectTunnel>,
}

fn random_nonce() -> u64 {
    let mut raw = [0u8; 16];
    let _ = mw_relay::random_room(&mut raw);
    u64::from_le_bytes(raw[..8].try_into().unwrap_or([1; 8]))
}

fn lookup_room(
    sock: &UdpSocket,
    relay: SocketAddr,
    code: [u8; ROOM_CODE_LEN],
) -> Result<(u16, SocketAddr), String> {
    sock.set_read_timeout(Some(LOOKUP_WAIT))
        .map_err(|e| e.to_string())?;
    let packet = encode(&Message::Lookup { code });
    let mut buf = [0u8; 256];
    for _ in 0..LOOKUP_TRIES {
        let _ = sock.send_to(&packet, relay);
        let deadline = Instant::now() + LOOKUP_WAIT;
        while Instant::now() < deadline {
            let Ok((n, from)) = sock.recv_from(&mut buf) else {
                break;
            };
            if from != relay {
                continue;
            }
            match decode(&buf[..n]) {
                Some(Message::Found { port, host, .. }) => return Ok((port, host)),
                Some(Message::NotFound) => return Err(mw_ui::i18n::tr("desk.net.room_not_found")),
                _ => continue,
            }
        }
    }
    Err(mw_ui::i18n::tr("desk.net.room_lookup_timeout"))
}

fn try_punch(sock: &UdpSocket, host: SocketAddr, timeout: Duration) -> bool {
    let nonce = random_nonce();
    let ping = encode_punch(PunchMessage::Ping(nonce));
    let _ = sock.set_read_timeout(Some(Duration::from_millis(80)));
    let deadline = Instant::now() + timeout;
    let mut last_send = None::<Instant>;
    let mut buf = [0u8; 128];
    while Instant::now() < deadline {
        if last_send.is_none_or(|at| at.elapsed() >= PUNCH_INTERVAL) {
            let _ = sock.send_to(&ping, host);
            last_send = Some(Instant::now());
        }
        let Ok((n, from)) = sock.recv_from(&mut buf) else {
            continue;
        };
        if from != host {
            continue;
        }
        match decode_punch(&buf[..n]) {
            Some(PunchMessage::Pong(got)) if got == nonce => return true,
            Some(PunchMessage::Ping(other)) => {
                let _ = sock.send_to(&encode_punch(PunchMessage::Pong(other)), host);
            }
            _ => {}
        }
    }
    false
}

/// 通过中继查询房间码，能打洞就直连，打不通就回退到中继转发端口。
pub(in crate::voxel_app) fn resolve_room(
    relay: SocketAddr,
    code: [u8; ROOM_CODE_LEN],
    allow_punch: bool,
) -> Result<ResolvedRoom, String> {
    let bind = if relay.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let sock = UdpSocket::bind(bind).map_err(|e| e.to_string())?;
    let (port, host) = lookup_room(&sock, relay, code)?;
    let relay_fallback = SocketAddr::new(relay.ip(), port);
    if allow_punch && try_punch(&sock, host, PUNCH_TIMEOUT) {
        if let Ok(tunnel) = DirectTunnel::start(sock, host) {
            return Ok(ResolvedRoom {
                addr: tunnel.local_addr(),
                relay_fallback,
                route: RoomRoute::Direct,
                tunnel: Some(tunnel),
            });
        }
    }
    Ok(ResolvedRoom {
        addr: relay_fallback,
        relay_fallback,
        route: RoomRoute::Relay,
        tunnel: None,
    })
}

#[cfg(test)]
mod tests;
