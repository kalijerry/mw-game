//! 开服端的打洞直连对端表：只放行中继通知过的地址，直连包直接转给本机游戏服务端。
use mw_relay::{decode_punch, encode_punch, PunchMessage};
use std::{
    collections::HashMap,
    io,
    net::{SocketAddr, UdpSocket},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

/// 最多同时记住多少个打洞直连对端。
const MAX_DIRECT_PEERS: usize = 64;
/// 直连对端多久没有收发就回收。
const DIRECT_IDLE: Duration = Duration::from_secs(90);

struct PeerState {
    id: u32,
    seen: Instant,
    local: Option<Arc<UdpSocket>>,
}

/// 线程安全的直连对端表。
#[derive(Clone, Default)]
pub(crate) struct DirectPeers {
    inner: Arc<Mutex<DirectInner>>,
}

#[derive(Default)]
struct DirectInner {
    peers: HashMap<SocketAddr, PeerState>,
    next_id: u32,
}

impl DirectPeers {
    /// 登记中继刚通知过的候选直连玩家，并主动发一个探测包打开本机映射。
    pub(crate) fn allow(&self, socket: &UdpSocket, peer: SocketAddr) {
        let now = Instant::now();
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .peers
            .retain(|_, p| now.saturating_duration_since(p.seen) <= DIRECT_IDLE);
        if let Some(existing) = inner.peers.get_mut(&peer) {
            existing.seen = now;
        } else {
            if inner.peers.len() >= MAX_DIRECT_PEERS {
                return;
            }
            let id = inner.next_id;
            inner.next_id = inner.next_id.wrapping_add(1);
            inner.peers.insert(
                peer,
                PeerState {
                    id,
                    seen: now,
                    local: None,
                },
            );
        }
        drop(inner);
        let nonce = now.elapsed().as_nanos() as u64 ^ u64::from(peer.port());
        let _ = socket.send_to(&encode_punch(PunchMessage::Ping(nonce)), peer);
    }

    /// 处理来自非中继地址的数据报：只接受已放行对端的探测包或直连 QUIC 包。
    pub(crate) fn handle(
        &self,
        relay_sock: &UdpSocket,
        server: SocketAddr,
        from: SocketAddr,
        data: &[u8],
    ) {
        let now = Instant::now();
        let (id, existing) = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let Some(peer) = inner.peers.get_mut(&from) else {
                return;
            };
            peer.seen = now;
            (peer.id, peer.local.clone())
        };
        match decode_punch(data) {
            Some(PunchMessage::Ping(nonce)) => {
                let _ = relay_sock.send_to(&encode_punch(PunchMessage::Pong(nonce)), from);
                return;
            }
            Some(PunchMessage::Pong(_)) => return,
            None => {}
        }
        if let Some(local) = existing {
            let _ = local.send(data);
            return;
        }
        let Ok(local) = self.open_local(relay_sock, server, from, id) else {
            return;
        };
        let _ = local.send(data);
    }

    fn open_local(
        &self,
        relay_sock: &UdpSocket,
        server: SocketAddr,
        peer: SocketAddr,
        id: u32,
    ) -> io::Result<Arc<UdpSocket>> {
        let local = Arc::new(super::join::local_socket(server, id.wrapping_add(30_000))?);
        local.set_read_timeout(Some(DIRECT_IDLE))?;
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let Some(state) = inner.peers.get_mut(&peer) else {
                return Err(io::Error::other("对端已过期"));
            };
            state.local = Some(local.clone());
        }
        let (back, reader, peers) = (relay_sock.try_clone()?, local.clone(), self.clone());
        thread::spawn(move || {
            let mut buf = vec![0; crate::BUFFER];
            while let Ok(n) = reader.recv(&mut buf) {
                let _ = back.send_to(&buf[..n], peer);
                let mut inner = peers.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(state) = inner.peers.get_mut(&peer) {
                    state.seen = Instant::now();
                } else {
                    break;
                }
            }
            let mut inner = peers.inner.lock().unwrap_or_else(|e| e.into_inner());
            if inner
                .peers
                .get(&peer)
                .is_some_and(|s| s.local.as_ref().is_some_and(|l| Arc::ptr_eq(l, &reader)))
            {
                inner.peers.remove(&peer);
            }
        });
        Ok(local)
    }
}
