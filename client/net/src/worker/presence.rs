//! 位置上报：后台任务按固定节奏发出还没确认的整段路，不等上一次的回复，也不等挖放。
//!
//! 主循环负责领租约、离场和出错后的恢复；任务只管收发。同一段路会重复出现在几帧里，服务端按
//! 编号去重，所以回复乱序或丢失都不要紧。
use super::presence_meta::{send_point, send_trail, StampTracker};
use super::presence_publish::publish;
use super::presence_push::{Cadence, LastAck, Mover, PushListener};
use super::{Duration, Instant, SessionEvent, Worker};
use crate::trail::Unconfirmed;
use crate::PlayerPose;
use mw_network::authority::{LiveClient, PlayerMove};
use mw_network::{Mode, RequestError, Transport};
use std::sync::{mpsc, Arc};
use tokio::sync::{mpsc as tokio_mpsc, watch};
use tokio::task::JoinSet;

/// 多久报一次。
const INTERVAL: Duration = Duration::from_millis(70);
/// QUIC 上同时在途的上报。往返再长也差不多每个间隔都有一份到达。
const IN_FLIGHT: usize = 6;

/// 有效的租约和它对应的入场序号。租约为零时不上报。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Lease {
    pub(super) id: u64,
    pub(super) serial: u64,
}

pub(super) struct Outcome {
    pub(super) lease: Lease,
    pub(super) result: Result<[f64; 3], anyhow::Error>,
}

#[derive(Default)]
pub(super) struct Updates {
    pub(super) pose: Option<watch::Receiver<(u64, Option<PlayerPose>)>>,
    pub(super) dig: Option<watch::Receiver<Option<mw_network::authority::DigMark>>>,
    pub(super) trail: Option<watch::Receiver<Unconfirmed>>,
    pub(super) spawn_serial: u64,
    pub(super) lease: u64,
    pub(super) stamps: StampTracker,
    /// 租约被服务端收回了：没有位置可报也要重新入场，否则服务端不知道人在哪，地形也就要不到。
    pub(super) rejoin: bool,
    /// 主循环跑起来后才有；测试直接驱动时为空，在主循环里原地收发。
    mover: Option<Mover>,
}

impl Updates {
    /// 服务端已经给了在场租约。
    pub(super) fn joined(&self) -> bool {
        self.lease != 0
    }

    /// 租约、入场序号或连接状态变了，告诉后台任务。
    pub(super) fn tell_mover(&self, connected: bool) {
        if let Some(mover) = &self.mover {
            let id = if connected { self.lease } else { 0 };
            let serial = self.spawn_serial;
            mover.lease.send_if_modified(|now| {
                let next = Lease { id, serial };
                std::mem::replace(now, next) != next
            });
        }
    }

    fn unconfirmed(&self) -> Option<Unconfirmed> {
        let now = self.trail.as_ref()?.borrow().clone();
        (now.serial == self.spawn_serial && !now.steps.is_empty()).then_some(now)
    }
}

#[cfg(test)]
impl Updates {
    pub(super) fn lease(&self) -> u64 {
        self.lease
    }
}

struct Sender {
    client: Arc<LiveClient>,
    mode: Mode,
    trail: watch::Receiver<Unconfirmed>,
    dig: Option<watch::Receiver<Option<mw_network::authority::DigMark>>>,
    lease: watch::Receiver<Lease>,
    push_live: watch::Receiver<bool>,
    last_ack: watch::Sender<Option<LastAck>>,
    stamps: StampTracker,
    events: mpsc::Sender<SessionEvent>,
    done: tokio_mpsc::UnboundedSender<Outcome>,
}

impl Sender {
    async fn run(self) {
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut flying = JoinSet::new();
        let (mut sent, mut newest, mut limit) = (0u64, 0u64, IN_FLIGHT);
        let mut cadence = Cadence::default();
        let mut digs = super::presence_dig::DigReporter::default();
        loop {
            tokio::select! {
                _ = ticker.tick() => {
                    let lease = *self.lease.borrow();
                    let trail = self.trail.borrow().clone();
                    let ready = lease.id != 0 && lease.serial == trail.serial;
                    if !ready || trail.steps.is_empty() || flying.len() >= limit {
                        continue;
                    }
                    let now = Instant::now();
                    let cur_dig = self.dig.as_ref().and_then(|rx| *rx.borrow());
                    let dig_update = digs.pending(lease, cur_dig, now).flatten();
                    let want = dig_update.is_some();
                    if !want && !cadence.should_send(lease, *self.push_live.borrow(), &trail) {
                        continue;
                    }
                    sent += 1;
                    digs.note_sent(sent, dig_update, now);
                    let (client, mode, n) = (self.client.clone(), self.mode, sent);
                    let stamps = self.stamps.clone();
                    flying.spawn(async move {
                        let reply = send_trail(&client, mode, lease.id, &trail, &stamps, dig_update).await;
                        (n, lease, reply)
                    });
                }
                Some(finished) = flying.join_next(), if !flying.is_empty() => {
                    let Ok((n, lease, reply)) = finished else {
                        continue;
                    };
                    if lease != *self.lease.borrow() {
                        continue;
                    }
                    let result = match reply {
                        // 更晚发出的那份已经到了，这份没有新内容。
                        Ok(_) if n < newest => continue,
                        Ok((transport, reply, out_meta)) => {
                            newest = n;
                            digs.confirm(n);
                            cadence.confirm(reply.sequence);
                            self.stamps.observe(out_meta.as_ref());
                            // TCP 上一条连接一次只走一个请求，多发只会排队变旧。
                            limit = if transport == Transport::Tcp { 1 } else { IN_FLIGHT };
                            let ack = LastAck {
                                lease,
                                settled: (reply.sequence, reply.turn),
                                own: reply.pose,
                            };
                            let feet = publish(&self.events, reply);
                            self.last_ack.send_replace(Some(ack));
                            Ok(feet)
                        }
                        // 服务端忙或这一次超时：下一次照样带着整段路。
                        Err(e) if passing(&e) => continue,
                        Err(e) => Err(e),
                    };
                    if self.done.send(Outcome { lease, result }).is_err() {
                        return;
                    }
                }
            }
        }
    }
}

fn passing(error: &anyhow::Error) -> bool {
    matches!(
        RequestError::of(error),
        Some(RequestError::Busy | RequestError::Timeout)
    )
}

impl Worker {
    /// 起后台上报任务与主动推送监听任务。
    pub(super) fn start_mover(&mut self, trail: watch::Receiver<Unconfirmed>) {
        self.presence.trail = Some(trail.clone());
        let (lease, leases) = watch::channel(Lease::default());
        let (push_live, push_live_rx) = watch::channel(false);
        let (last_ack, last_ack_rx) = watch::channel(None);
        let (done_tx, done) = tokio_mpsc::unbounded_channel();
        let keepalive_task = tokio::spawn(super::presence_keepalive::run(
            self.client.clone(),
            self.cfg.mode,
            leases.clone(),
            self.presence.stamps.clone(),
            done_tx.clone(),
        ));
        let sender = Sender {
            client: self.client.clone(),
            mode: self.cfg.mode,
            trail,
            dig: self.presence.dig.clone(),
            lease: leases.clone(),
            push_live: push_live_rx,
            last_ack,
            stamps: self.presence.stamps.clone(),
            events: self.event_tx.clone(),
            done: done_tx,
        };
        let listener = PushListener {
            client: self.client.clone(),
            mode: self.cfg.mode,
            lease: leases,
            last_ack: last_ack_rx,
            live: push_live,
            events: self.event_tx.clone(),
        };
        self.presence.mover = Some(Mover {
            lease,
            done,
            task: tokio::spawn(sender.run()),
            keepalive_task,
            push_task: tokio::spawn(listener.run()),
        });
    }

    pub(super) async fn leave_presence(&mut self) {
        self.presence.rejoin = false;
        let lease = std::mem::take(&mut self.presence.lease);
        self.presence.tell_mover(false);
        if lease != 0 {
            let leave = PlayerMove {
                lease,
                sequence: 1,
                pose: None,
            };
            let _ = send_point(&self.client, self.cfg.mode, leave, &self.presence.stamps).await;
        }
    }

    /// 需要时领租约，再处理后台任务的结果。
    pub(super) async fn poll_presence(&mut self) {
        // 传送清空了碰撞基线。主线程接收新位置前的旧路不能把玩家推回去，
        // 等待脚下区块时暂停上报并保留租约，真正断线或过期才离场。
        let Some(trail) = self.presence.unconfirmed().filter(|_| self.connected) else {
            if self.connected && self.presence.rejoin && self.join_presence().await {
                self.presence.tell_mover(self.connected);
            }
            self.finish_moves().await;
            return;
        };
        if self.presence.lease == 0 && !self.join_presence().await {
            return;
        }
        self.presence.tell_mover(self.connected);
        if self.presence.mover.is_none() {
            match send_trail(
                &self.client,
                self.cfg.mode,
                self.presence.lease,
                &trail,
                &self.presence.stamps,
                None,
            )
            .await
            {
                Ok((_, reply, out_meta)) => {
                    self.presence.stamps.observe(out_meta.as_ref());
                    let feet = publish(&self.event_tx, reply);
                    self.update_server_chunk_center(feet);
                }
                Err(e) if passing(&e) => {}
                Err(e) => self.move_failed(e).await,
            }
        }
        self.finish_moves().await;
    }

    async fn finish_moves(&mut self) {
        while let Some(Ok(done)) = self.presence.mover.as_mut().map(|m| m.done.try_recv()) {
            let now = Lease {
                id: self.presence.lease,
                serial: self.presence.spawn_serial,
            };
            if !self.connected || done.lease != now {
                continue;
            }
            match done.result {
                Ok(feet) => self.update_server_chunk_center(feet),
                Err(e) => self.move_failed(e).await,
            }
        }
    }

    async fn move_failed(&mut self, e: anyhow::Error) {
        // 玩家已换维度：位姿没有生效，回复也已丢弃。取回新作用域后按新落点重新上报。
        if self.recover_dimension(RequestError::of(&e)).await {
            return;
        }
        if RequestError::of(&e) == Some(RequestError::Rejected) {
            self.presence.rejoin = self.presence.lease != 0;
            self.presence.lease = 0;
        }
        self.enter_reconnect(e.to_string());
    }
}
