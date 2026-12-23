//! 载具与无核心下落体的位置查询。单独一个任务来回问，不排在区块和背包后面，车才开得顺手。
//!
//! 附近无载具时按 `IDLE` 低频轮询；当附近发生方块编辑、载具操作或已加载区块变动时，
//! 立即打断空闲休眠并进入短时 `BURST` 探测窗口（以 `NEAR` 节拍限流，不超 20 Hz），
//! 让短距重力方块下落能够及时被客户端采到连续姿态。

use super::{Duration, Instant, SessionEvent, Worker};
use crate::VehicleAsk;
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::sync::Arc;
use tokio::sync::{watch, Notify};
use tokio::task::JoinHandle;

/// 附近有载具或无核心下落体时多久问一次（20 Hz）。
const NEAR: Duration = Duration::from_millis(50);
/// 附近发生方块/区块变动后的短时高频探测窗口，覆盖物理 60 ms 触发与首段下落。
const BURST: Duration = Duration::from_millis(400);
/// 附近没有载具且无近期变动时多久问一次。
const IDLE: Duration = Duration::from_millis(250);
/// 头一次出错后隔多久再问，接连出错每次加倍，最多到 `FAILED`。
/// 刚进场时服务端可能还没认下位置，很快就好，人又停着等这份回话。
const RETRY: Duration = Duration::from_millis(100);
/// 接连出错时隔多久再问。掉线由别的请求发现，这里不管重连。
const FAILED: Duration = Duration::from_secs(1);

/// 供工作线程主循环持有的载具查询辅助状态（加急区块与空闲唤醒信号）。
#[derive(Default)]
pub(super) struct State {
    urgent: BTreeSet<ChunkPos>,
    wake: Arc<Notify>,
}

impl State {
    /// 提醒后台载具查询任务尽早拉取一次（限流保护在任务内部执行）。
    pub(super) fn poke(&self) {
        self.wake.notify_one();
    }

    /// 登记需要立刻重取的区块，并同步唤醒载具查询以衔接刚出现或刚落地的下落体。
    pub(super) fn refresh(&mut self, chunks: Vec<ChunkPos>) {
        if !chunks.is_empty() {
            self.urgent.extend(chunks);
            self.poke();
        }
    }
}

/// 离开作用域时停掉任务。
pub(super) struct Watching(JoinHandle<()>);

impl Watching {
    pub(super) fn new(task: JoinHandle<()>) -> Self {
        Self(task)
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// 载具轮询节拍器：空闲低频、事件瞬时唤醒、窗口内限流到 `NEAR`。
struct Pace {
    burst_until: Option<Instant>,
    last_fetch: Option<Instant>,
}

impl Pace {
    fn new() -> Self {
        Self {
            burst_until: None,
            last_fetch: None,
        }
    }

    fn record_fetch(&mut self, now: Instant) {
        self.last_fetch = Some(now);
    }

    /// 收到唤醒信号时刷新短时探测窗口，返回为满足 `NEAR` 限流还需等待的时长。
    fn on_wake(&mut self, now: Instant) -> Duration {
        self.burst_until = Some(now + BURST);
        match self.last_fetch {
            Some(last) => NEAR.saturating_sub(now.saturating_duration_since(last)),
            None => Duration::ZERO,
        }
    }

    /// 决定下一次拉取前的休眠时长：活跃载具或探测窗口内用 `NEAR`，否则用 `IDLE`。
    fn next_pause(&mut self, now: Instant, near: bool) -> Duration {
        if near || self.burst_until.is_some_and(|until| now < until) {
            return NEAR;
        }
        self.burst_until = None;
        IDLE
    }
}

impl Worker {
    pub(super) fn watch_vehicles(&self, mut ask: watch::Receiver<Option<VehicleAsk>>) -> Watching {
        let client = self.client.vehicles();
        let wake = self.vehicles.wake.clone();
        let (mode, events) = (self.cfg.mode, self.event_tx.clone());
        Watching(tokio::spawn(async move {
            let mut pace = Pace::new();
            let mut retry = RETRY;
            loop {
                let now = ask.borrow_and_update().clone();
                let Some(now) = now else {
                    if ask.changed().await.is_err() {
                        return;
                    }
                    continue;
                };
                pace.record_fetch(Instant::now());
                let (pause, idle) = match client.fetch(mode, &now).await {
                    Ok(frame) => {
                        retry = RETRY;
                        let fresh = frame.vehicles.iter().any(|v| v.blocks.is_some());
                        let near = !frame.vehicles.is_empty()
                            || frame.driving.is_some()
                            || !frame.space_falls.is_empty();
                        if events.send(SessionEvent::Vehicles(frame)).is_err() {
                            return;
                        }
                        if fresh {
                            // 等主线程收下再问，免得它卡住时同一批方块反复发来。
                            let _ = tokio::time::timeout(FAILED, ask.changed()).await;
                        }
                        let pause = pace.next_pause(Instant::now(), near);
                        (pause, pause > NEAR)
                    }
                    Err(_) => {
                        let pause = retry;
                        retry = (retry * 2).min(FAILED);
                        (pause, false)
                    }
                };
                if idle {
                    // 刚进场、刚传送完时要问的内容会变，不等空闲节拍。
                    let moved = async {
                        if ask.changed().await.is_err() {
                            std::future::pending::<()>().await;
                        }
                    };
                    tokio::select! {
                        _ = tokio::time::sleep(pause) => {}
                        _ = moved => tokio::time::sleep(NEAR).await,
                        _ = wake.notified() => {
                            let wait = pace.on_wake(Instant::now());
                            if !wait.is_zero() {
                                tokio::time::sleep(wait).await;
                            }
                        }
                    }
                } else {
                    tokio::time::sleep(pause).await;
                }
            }
        }))
    }

    /// 载具出发或停下时，地上的方块马上跟着变，不等轮到那个区块。
    pub(super) async fn fetch_urgent(&mut self) {
        for pos in std::mem::take(&mut self.vehicles.urgent) {
            if self.connected && self.views.contains_key(&pos) {
                self.fetch_chunk(pos, false).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pace_stays_idle_without_activity_and_wakes_immediately_with_rate_limit() {
        let t0 = Instant::now();
        let mut pace = Pace::new();

        // 无载具、无近期变动时保持低频 IDLE 轮询。
        pace.record_fetch(t0);
        assert_eq!(pace.next_pause(t0, false), IDLE);

        // 空闲 120 ms 后收到方块变动唤醒：超过 NEAR(50 ms)，零额外等待立即探测。
        let t_wake = t0 + Duration::from_millis(120);
        assert_eq!(pace.on_wake(t_wake), Duration::ZERO);
        // 探测窗口内保持 NEAR 节拍（覆盖服务端 60 ms 重力步与首段下落）。
        assert_eq!(
            pace.next_pause(t_wake + Duration::from_millis(100), false),
            NEAR
        );
        assert_eq!(
            pace.next_pause(t_wake + Duration::from_millis(350), false),
            NEAR
        );
        // 窗口结束后自动回到低频 IDLE。
        assert_eq!(pace.next_pause(t_wake + BURST, false), IDLE);

        // 若刚拉取完 10 ms 就收到高频连续唤醒，仍受 NEAR 限流不打爆服务端。
        let t_recent = t_wake + BURST + Duration::from_millis(100);
        pace.record_fetch(t_recent);
        assert_eq!(
            pace.on_wake(t_recent + Duration::from_millis(10)),
            Duration::from_millis(40)
        );
    }

    #[test]
    fn pace_keeps_near_cadence_whenever_vehicles_are_present() {
        let t0 = Instant::now();
        let mut pace = Pace::new();
        assert_eq!(pace.next_pause(t0, true), NEAR);
        assert_eq!(pace.next_pause(t0 + Duration::from_secs(10), true), NEAR);
        assert_eq!(pace.next_pause(t0 + Duration::from_secs(10), false), IDLE);
    }
}
