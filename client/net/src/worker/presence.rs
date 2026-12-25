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
mod start_mover;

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
    flush: Option<crate::session_move::FlushRx>,
}

type TrailReply = (
    u64,
    Lease,
    Result<
        (
            Transport,
            mw_network::authority::Presence,
            Option<mw_network::authority::MoveMeta>,
        ),
        anyhow::Error,
    >,
);

impl Sender {
    fn handle_reply(
        &self,
        (n, lease, reply): TrailReply,
        newest: &mut u64,
        limit: &mut usize,
        cadence: &mut Cadence,
        digs: &mut super::presence_dig::DigReporter,
    ) -> bool {
        if lease != *self.lease.borrow() {
            return true;
        }
        let result = match reply {
            // 更晚发出的那份已经到了，这份没有新内容。
            Ok(_) if n < *newest => return true,
            Ok((transport, reply, out_meta)) => {
                *newest = n;
                digs.confirm(n);
                cadence.confirm(reply.sequence);
                self.stamps.observe(out_meta.as_ref());
                // TCP 上一条连接一次只走一个请求，多发只会排队变旧。
                *limit = if transport == Transport::Tcp {
                    1
                } else {
                    IN_FLIGHT
                };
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
            Err(e) if passing(&e) => return true,
            Err(e) => Err(e),
        };
        self.done.send(Outcome { lease, result }).is_ok()
    }

    async fn run(mut self) {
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
                Some(reply_tx) = async {
                    match self.flush.as_mut() {
                        Some(rx) => rx.recv().await,
                        None => std::future::pending().await,
                    }
                } => {
                    while let Some(finished) = flying.join_next().await {
                        let Ok(item) = finished else {
                            continue;
                        };
                        if !self.handle_reply(item, &mut newest, &mut limit, &mut cadence, &mut digs) {
                            return;
                        }
                    }
                    let lease = *self.lease.borrow();
                    let trail = self.trail.borrow().clone();
                    cadence.sync_lease(lease);
                    let ready = lease.id != 0 && lease.serial == trail.serial && !trail.steps.is_empty();
                    if ready {
                        let now = Instant::now();
                        let cur_dig = self.dig.as_ref().and_then(|rx| *rx.borrow());
                        let dig_update = digs.pending(lease, cur_dig, now).flatten();
                        let unconfirmed = trail
                            .steps
                            .last()
                            .is_some_and(|s| s.sequence > cadence.confirmed_seq());
                        if dig_update.is_some() || unconfirmed {
                            sent += 1;
                            digs.note_sent(sent, dig_update, now);
                            let reply = send_trail(
                                &self.client,
                                self.mode,
                                lease.id,
                                &trail,
                                &self.stamps,
                                dig_update,
                            )
                            .await;
                            if !self.handle_reply(
                                (sent, lease, reply),
                                &mut newest,
                                &mut limit,
                                &mut cadence,
                                &mut digs,
                            ) {
                                return;
                            }
                        }
                    }
                    let _ = reply_tx.send(());
                }
                Some(finished) = flying.join_next(), if !flying.is_empty() => {
                    let Ok(item) = finished else {
                        continue;
                    };
                    if !self.handle_reply(item, &mut newest, &mut limit, &mut cadence, &mut digs) {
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
