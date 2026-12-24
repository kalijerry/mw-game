//! 动态 UDP（QUIC）转发链路：每次发送都从 [`Control`] 无锁读取当前开关与参数。

use super::{control, Control, Dice};
use std::{collections::HashMap, net::SocketAddr, sync::Arc};
use tokio::{net::UdpSocket, sync::mpsc, task::JoinSet, time::Instant};

struct LiveLink {
    control: Control,
    server_up: bool,
    free_at: Instant,
    dice: Dice,
    out: mpsc::UnboundedSender<(Instant, Vec<u8>)>,
}

impl LiveLink {
    fn push(&mut self, data: &[u8]) {
        let now = Instant::now();
        let line = self.control.active_line();
        if !line.is_active() {
            self.free_at = now;
            let _ = self.out.send((now, data.to_vec()));
            return;
        }
        if self.dice.hit(line.loss) {
            self.control.note_dropped();
            return;
        }
        let mbps = if self.server_up {
            line.server_up_mbps
        } else {
            line.client_up_mbps
        };
        if let Some(wait) = control::schedule_delay(
            &self.control,
            line,
            mbps,
            data.len(),
            &mut self.free_at,
            now,
        ) {
            let _ = self.out.send((now + wait, data.to_vec()));
        }
    }
}

fn live_link(
    tasks: &mut JoinSet<()>,
    control: Control,
    server_up: bool,
    seed: u64,
    socket: Arc<UdpSocket>,
    to: Option<SocketAddr>,
) -> LiveLink {
    let (out, mut rx) = mpsc::unbounded_channel::<(Instant, Vec<u8>)>();
    let counted = server_up.then(|| control.clone());
    tasks.spawn(async move {
        while let Some((at, data)) = rx.recv().await {
            if at > Instant::now() {
                tokio::time::sleep_until(at).await;
            }
            let sent = match to {
                Some(to) => socket.send_to(&data, to).await,
                None => socket.send(&data).await,
            };
            if let (Ok(n), Some(ctrl)) = (sent, &counted) {
                ctrl.add_down(n as u64);
            }
        }
    });
    LiveLink {
        control,
        server_up,
        free_at: Instant::now(),
        dice: Dice(seed | 1),
        out,
    }
}

/// 在已绑定的 UDP 套接字上启动受 [`Control`] 实时控制的转发任务。
pub(super) fn udp_live(
    front: Arc<UdpSocket>,
    server: SocketAddr,
    control: Control,
    tasks: &mut JoinSet<()>,
) {
    tasks.spawn(async move {
        let mut inner = JoinSet::new();
        let mut peers = HashMap::<SocketAddr, mpsc::UnboundedSender<Vec<u8>>>::new();
        let (back_tx, mut back_rx) = mpsc::unbounded_channel::<(SocketAddr, Vec<u8>)>();
        let mut downs = HashMap::<SocketAddr, LiveLink>::new();
        let mut down_free = Instant::now();
        let mut buf = vec![0u8; 65536];
        loop {
            tokio::select! {
                got = front.recv_from(&mut buf) => {
                    let Ok((n, from)) = got else { continue };
                    if let std::collections::hash_map::Entry::Vacant(slot) = peers.entry(from) {
                        let Ok(upstream) = UdpSocket::bind("127.0.0.1:0").await else { continue };
                        if upstream.connect(server).await.is_err() { continue }
                        let upstream = Arc::new(upstream);
                        let seed = 0x9e37_79b9_7f4a_7c15u64 ^ u64::from(from.port());
                        downs.insert(from, live_link(&mut inner, control.clone(), true, seed,
                            front.clone(), Some(from)));
                        let mut up = live_link(&mut inner, control.clone(), false, seed.rotate_left(17),
                            upstream.clone(), None);
                        let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();
                        let back = back_tx.clone();
                        inner.spawn(async move {
                            let mut b = vec![0u8; 65536];
                            loop {
                                tokio::select! {
                                    Some(data) = rx.recv() => up.push(&data),
                                    Ok(n) = upstream.recv(&mut b) => {
                                        let _ = back.send((from, b[..n].to_vec()));
                                    }
                                    else => break,
                                }
                            }
                        });
                        slot.insert(tx);
                    }
                    if let Some(tx) = peers.get(&from) {
                        let _ = tx.send(buf[..n].to_vec());
                    }
                }
                Some((to, data)) = back_rx.recv() => {
                    if let Some(l) = downs.get_mut(&to) {
                        l.free_at = down_free;
                        l.push(&data);
                        down_free = l.free_at;
                    }
                }
            }
        }
    });
}
