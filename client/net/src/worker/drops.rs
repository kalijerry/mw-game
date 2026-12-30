//! 轻量掉落物同步任务（`MWD2`）：独立于地形与背包通道运行。
//!
//! 活跃期或短时 `BURST` 探测窗内按 `NEAR`（20 Hz）拉取；静止且 `MWW1` `News` 健康时
//! 进入 0 Hz 真正休眠（零请求，仅等 `Notify` 或控制状态变更唤醒）；`News` 不可用时退回 `IDLE` 兜底。
//! 跨区块、切维或重连时置 `want_full = true` 拉取全集；旧服不支持 `MWD2` 时静默降级至块同步。

mod pace;

#[cfg(test)]
pub(super) use pace::{is_unsupported, Pace, BURST, IDLE, NEAR};
use pace::{Cursor, FAILED, NEAR as NEAR_GAP, RETRY};

use super::{Duration, Instant, SessionEvent, Worker};
use mw_network::RequestError;
use mw_world::ChunkPos;
use std::sync::Arc;
use tokio::sync::{watch, Notify};
use tokio::task::JoinHandle;

/// 工作线程向后台掉落物任务同步的最小控制快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Target {
    connected: bool,
    chunk: Option<ChunkPos>,
    epoch: u64,
    news_fresh: bool,
}

/// 供工作线程主循环持有的掉落物同步控制句柄。
pub(super) struct State {
    tx: watch::Sender<Target>,
    wake: Arc<Notify>,
}

impl Default for State {
    fn default() -> Self {
        let (tx, _) = watch::channel(Target::default());
        Self {
            tx,
            wake: Arc::new(Notify::new()),
        }
    }
}

impl State {
    /// 立即唤醒掉落物任务（限流与探测窗口在任务内部维护）。
    pub(super) fn poke(&self) {
        self.wake.notify_one();
    }

    /// 在重连、切维或场景清空时推进代次，清除旧游标与降级状态并强制全量拉取。
    pub(super) fn reset(&self) {
        self.tx.send_modify(|t| {
            t.epoch = t.epoch.wrapping_add(1);
            t.chunk = None;
        });
        self.poke();
    }

    /// 按需同步连接态、当前区块与 `MWW1` 健康状态；未变更时不唤醒任务。
    pub(super) fn sync(&self, connected: bool, chunk: Option<ChunkPos>, news_fresh: bool) {
        self.tx.send_if_modified(|t| {
            let next = Target {
                connected,
                chunk,
                epoch: t.epoch,
                news_fresh,
            };
            std::mem::replace(t, next) != next
        });
    }
}

/// 离开作用域时中止掉落物轮询任务。
pub(super) struct Watching(JoinHandle<()>);

impl Drop for Watching {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Worker {
    /// 将主循环当前的连接态、服务端已确认区块与通知健康状态同步给掉落物任务。
    pub(super) fn sync_drops(&self) {
        let chunk = if self.connected {
            self.server_chunk_center
        } else {
            None
        };
        let ready = self.connected && chunk.is_some();
        self.drops.sync(ready, chunk, self.polls.news.fresh());
    }

    /// 启动后台 `MWD2` 轻量掉落物轮询任务。
    pub(super) fn watch_drops(&self) -> Watching {
        let client = self.client.clone();
        let mut ask = self.drops.tx.subscribe();
        let wake = self.drops.wake.clone();
        let (mode, events) = (self.cfg.mode, self.event_tx.clone());
        Watching(tokio::spawn(async move {
            let mut cur = Cursor::new(u64::MAX, None);
            loop {
                let target = *ask.borrow_and_update();
                if !target.connected {
                    if ask.changed().await.is_err() {
                        return;
                    }
                    continue;
                }
                if target.epoch != cur.epoch {
                    cur = Cursor::new(target.epoch, target.chunk);
                } else if target.chunk != cur.chunk {
                    cur.chunk = target.chunk;
                    cur.want_full = true;
                    cur.need_fetch = true;
                }
                if cur.unsupported {
                    if ask.changed().await.is_err() {
                        return;
                    }
                    continue;
                }
                if cur.need_fetch {
                    match fetch_once(&client, mode, &mut ask, &events, target, &mut cur).await {
                        Step::Stop => return,
                        Step::Continue => continue,
                        Step::Pause => {}
                    }
                }
                if !wait_next(&mut ask, &wake, target.news_fresh, &mut cur).await {
                    return;
                }
            }
        }))
    }
}

enum Step {
    Stop,
    Continue,
    Pause,
}

async fn fetch_once(
    client: &mw_network::authority::LiveClient,
    mode: mw_network::Mode,
    ask: &mut watch::Receiver<Target>,
    events: &std::sync::mpsc::Sender<SessionEvent>,
    target: Target,
    cur: &mut Cursor,
) -> Step {
    cur.pace.record_fetch(Instant::now());
    cur.need_fetch = false;
    let reply = client
        .fetch_drops(mode, cur.last_rev, cur.last_event_seq, cur.want_full)
        .await;
    let latest = *ask.borrow();
    if !latest.connected || latest.epoch != target.epoch {
        return Step::Continue;
    }
    match reply {
        Ok((_, frame)) => {
            cur.retry = RETRY;
            cur.rejected_streak = 0;
            cur.active_moving = frame.active_moving;
            cur.last_rev = frame.rev;
            cur.last_event_seq = frame.event_seq;
            if latest.chunk == target.chunk {
                cur.want_full = false;
            } else {
                cur.want_full = true;
                cur.need_fetch = true;
            }
            if !frame.unchanged || frame.full || !cur.emitted_once {
                cur.emitted_once = true;
                if events.send(SessionEvent::Drops(frame)).is_err() {
                    return Step::Stop;
                }
            }
            if cur.need_fetch {
                Step::Continue
            } else {
                Step::Pause
            }
        }
        Err(err) if RequestError::of(&err) == Some(RequestError::StaleDimension) => {
            cur.last_rev = 0;
            cur.last_event_seq = 0;
            cur.want_full = true;
            cur.need_fetch = true;
            tokio::time::sleep(NEAR_GAP).await;
            Step::Continue
        }
        Err(err) if pace::is_unsupported(&err, &mut cur.rejected_streak) => {
            cur.unsupported = true;
            Step::Continue
        }
        Err(_) => {
            let pause = cur.retry;
            cur.retry = (cur.retry * 2).min(FAILED);
            cur.need_fetch = true;
            tokio::select! {
                _ = tokio::time::sleep(pause) => {}
                changed = ask.changed() => {
                    if changed.is_err() {
                        return Step::Stop;
                    }
                }
            }
            Step::Continue
        }
    }
}

async fn wait_next(
    ask: &mut watch::Receiver<Target>,
    wake: &Notify,
    news_fresh: bool,
    cur: &mut Cursor,
) -> bool {
    match cur
        .pace
        .next_pause(Instant::now(), cur.active_moving, news_fresh)
    {
        None => tokio::select! {
            changed = ask.changed() => {
                if changed.is_err() {
                    return false;
                }
                if news_fresh && !ask.borrow().news_fresh {
                    cur.need_fetch = true;
                }
            }
            _ = wake.notified() => {
                let wait = cur.pace.on_wake(Instant::now());
                if !wait.is_zero() {
                    tokio::time::sleep(wait).await;
                }
                cur.need_fetch = true;
            }
        },
        Some(pause) if pause > NEAR_GAP => tokio::select! {
            _ = tokio::time::sleep(pause) => cur.need_fetch = true,
            changed = ask.changed() => {
                if changed.is_err() {
                    return false;
                }
            }
            _ = wake.notified() => {
                let wait = cur.pace.on_wake(Instant::now());
                if !wait.is_zero() {
                    tokio::time::sleep(wait).await;
                }
                cur.need_fetch = true;
            }
        },
        Some(pause) => tokio::select! {
            _ = tokio::time::sleep(pause) => cur.need_fetch = true,
            changed = ask.changed() => {
                if changed.is_err() {
                    return false;
                }
                let next = *ask.borrow();
                if !next.connected || next.epoch != cur.epoch || next.chunk != cur.chunk {
                    cur.need_fetch = true;
                }
            }
        },
    }
    true
}
