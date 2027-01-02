//! 订阅服务端 `MWV2` 主动推送流，实时把其他可见玩家的位姿变化交给主线程。
//!
//! 推送流建立后置 `push_live = true`，上报任务在静止时即可降频为心跳续租；
//! 若推送流断开或重连，立即置 `push_live = false` 退回原有轮询节奏，并退避重订。
use super::presence::Lease;
use super::{Duration, Instant, SessionEvent};
use crate::PlayerPose;
use mw_network::authority::{LiveClient, Presence};
use mw_network::Mode;
use std::sync::{mpsc, Arc};
use tokio::sync::watch;

const INITIAL_RETRY: Duration = Duration::from_millis(500);
const MAX_RETRY: Duration = Duration::from_secs(4);
/// 推送流正常且本机静止时，只按此间隔续租约（远小于服务端 3.5s 租期）。
const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(1000);

/// 控制静止时 `MWV1` 降频为心跳续租；一旦有未确认移动或推送流离线，立即恢复高频上报。
#[derive(Default)]
pub(super) struct Cadence {
    lease: Lease,
    confirmed_seq: u64,
    last_send: Option<Instant>,
}

impl Cadence {
    pub(super) fn should_send(
        &mut self,
        lease: Lease,
        push_live: bool,
        trail: &crate::trail::Unconfirmed,
    ) -> bool {
        if lease != self.lease {
            self.lease = lease;
            self.confirmed_seq = 0;
            self.last_send = None;
        }
        let stationary = push_live
            && !trail.unsettled
            && trail.steps.len() == 1
            && self.confirmed_seq != 0
            && trail.steps[0].sequence <= self.confirmed_seq;
        if stationary
            && self
                .last_send
                .is_some_and(|t| t.elapsed() < HEARTBEAT_INTERVAL)
        {
            return false;
        }
        self.last_send = Some(Instant::now());
        true
    }

    pub(super) fn sync_lease(&mut self, lease: Lease) {
        if lease != self.lease {
            self.lease = lease;
            self.confirmed_seq = 0;
            self.last_send = None;
        }
    }

    pub(super) fn confirmed_seq(&self) -> u64 {
        self.confirmed_seq
    }

    pub(super) fn confirm(&mut self, seq: u64) {
        self.confirmed_seq = self.confirmed_seq.max(seq);
    }
}

/// 后台上报任务与推送监听任务句柄；丢弃时一并停止。
pub(super) struct Mover {
    pub(super) lease: watch::Sender<Lease>,
    pub(super) done: tokio::sync::mpsc::UnboundedReceiver<super::presence::Outcome>,
    pub(super) task: tokio::task::JoinHandle<()>,
    pub(super) push_task: tokio::task::JoinHandle<()>,
    pub(super) keepalive_task: tokio::task::JoinHandle<()>,
}

impl Drop for Mover {
    fn drop(&mut self) {
        self.task.abort();
        self.push_task.abort();
        self.keepalive_task.abort();
    }
}

/// 最近一次从 `MWV1` 回复里确认到的本机位姿与校正进度；
/// 推送事件沿用该值，保证 `track_walk` 对重复确认完全幂等。
#[derive(Clone, Copy, Debug)]
pub(super) struct LastAck {
    pub(super) lease: Lease,
    pub(super) settled: (u64, u32),
    pub(super) own: PlayerPose,
}

pub(super) struct PushListener {
    pub(super) client: Arc<LiveClient>,
    pub(super) mode: Mode,
    pub(super) lease: watch::Receiver<Lease>,
    pub(super) last_ack: watch::Receiver<Option<LastAck>>,
    pub(super) live: watch::Sender<bool>,
    pub(super) events: mpsc::Sender<SessionEvent>,
}

impl PushListener {
    pub(super) async fn run(mut self) {
        let mut backoff = INITIAL_RETRY;
        loop {
            let lease = *self.lease.borrow_and_update();
            if lease.id == 0 {
                self.live.send_if_modified(|v| std::mem::replace(v, false));
                if self.lease.changed().await.is_err() {
                    return;
                }
                backoff = INITIAL_RETRY;
                continue;
            }
            let stream = tokio::select! {
                res = self.client.subscribe_players(self.mode) => res,
                changed = self.lease.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    backoff = INITIAL_RETRY;
                    continue;
                }
            };
            let mut stream = match stream {
                Ok(stream) => {
                    backoff = INITIAL_RETRY;
                    self.live.send_if_modified(|v| !std::mem::replace(v, true));
                    stream
                }
                Err(_) => {
                    self.live.send_if_modified(|v| std::mem::replace(v, false));
                    let wait = backoff;
                    backoff = (backoff * 2).min(MAX_RETRY);
                    tokio::select! {
                        _ = tokio::time::sleep(wait) => {}
                        changed = self.lease.changed() => {
                            if changed.is_err() {
                                return;
                            }
                            backoff = INITIAL_RETRY;
                        }
                    }
                    continue;
                }
            };
            let mut lease_changed = false;
            loop {
                tokio::select! {
                    next = stream.next_frame() => match next {
                        Ok(Some(bytes)) => {
                            if let Ok(pushed) = Presence::open(&bytes) {
                                self.emit(lease, pushed);
                            }
                        }
                        Ok(None) | Err(_) => break,
                    },
                    changed = self.lease.changed() => {
                        if changed.is_err() {
                            return;
                        }
                        lease_changed = true;
                        break;
                    }
                }
            }
            self.live.send_if_modified(|v| std::mem::replace(v, false));
            if lease_changed {
                backoff = INITIAL_RETRY;
                continue;
            }
            let wait = backoff;
            backoff = (backoff * 2).min(MAX_RETRY);
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                changed = self.lease.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    backoff = INITIAL_RETRY;
                }
            }
        }
    }

    fn emit(&self, lease: Lease, pushed: Presence) {
        let Some(ack) = *self.last_ack.borrow() else {
            return;
        };
        if ack.lease != lease {
            return;
        }
        if let Some(dig) = pushed.dig {
            let _ = self.events.send(SessionEvent::Dig(dig));
        }
        if let Some(locator) = pushed.locator {
            let _ = self.events.send(SessionEvent::Locator(locator));
        }
        let wardrobe = pushed.wardrobe;
        let _ = self.events.send(SessionEvent::Presence {
            settled: ack.settled,
            own: ack.own,
            correction: None,
            why: None,
            players: pushed.players,
            received: Instant::now(),
        });
        if let Some(wardrobe) = wardrobe {
            let _ = self.events.send(SessionEvent::Wardrobe(wardrobe));
        }
    }
}
