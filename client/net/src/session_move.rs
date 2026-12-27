//! 会话里和走路有关的部分：记下走过的路，把服务端的回复变成该怎么纠正。
use crate::trail::{Mark, Trail, Unconfirmed, VirtualClock};
use crate::{NetSession, PlayerPose, PredictionId, SessionEvent, SessionState, WorkerMsg};
use mw_network::authority::{FarLand, MapRules, PullRule};
use mw_world::{BlockPos, Coord};
use std::collections::BTreeSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::sync::{mpsc as tokio_mpsc, oneshot, watch};

mod repair;

pub(crate) type FlushTx = tokio_mpsc::UnboundedSender<oneshot::Sender<()>>;
pub(crate) type FlushRx = tokio_mpsc::UnboundedReceiver<oneshot::Sender<()>>;

#[derive(Default)]
struct State {
    trail: Trail,
    repair: repair::Budget,
    /// 发出去还没有结果的命令。
    asked: BTreeSet<PredictionId>,
    /// 收到本次入场的位置确认后才能按附近的掉落堆发起自动拾取。
    entered: bool,
}

pub(crate) struct Walk {
    state: Mutex<State>,
    out: watch::Sender<Unconfirmed>,
    clock: Option<Arc<VirtualClock>>,
    flush_tx: Option<FlushTx>,
}

impl Walk {
    pub(crate) fn new(local: bool) -> (Self, watch::Receiver<Unconfirmed>, Option<FlushRx>) {
        let (out, rx) = watch::channel(Unconfirmed::default());
        let mut state = State::default();
        let (clock, flush_tx, flush_rx) = if local {
            let clock = VirtualClock::new(false);
            state.trail.set_clock(Some(Arc::clone(&clock)));
            let (tx, rx) = tokio_mpsc::unbounded_channel();
            (Some(clock), Some(tx), Some(rx))
        } else {
            (None, None, None)
        };
        (
            Self {
                state: Mutex::new(state),
                out,
                clock,
                flush_tx,
            },
            rx,
            flush_rx,
        )
    }

    fn mark(&self) -> Mark {
        match &self.clock {
            Some(clock) => clock.mark(),
            None => Mark::Wall(Instant::now()),
        }
    }

    /// 发出了一条命令。结果回来之前，本机走的路可能经过服务端还没改的方块。
    pub(crate) fn asked(&self, id: PredictionId) {
        if let Ok(mut state) = self.state.lock() {
            state.asked.insert(id);
        }
    }

    fn publish(&self, state: &State, serial: u64) {
        let unsettled = !state.asked.is_empty();
        self.out
            .send_replace(state.trail.unconfirmed(serial, unsettled));
    }
}

impl NetSession {
    /// 本帧可以主动请求拾取多少堆。远端写请求串行，等前一次命令有结论再按
    /// 当前位置选下一堆，避免移动后仍在发旧请求。进程内会话无需等待网络往返。
    pub fn auto_pickup_limit(&self) -> usize {
        if self.walk.clock.is_some() {
            return usize::MAX;
        }
        usize::from(
            self.walk
                .state
                .lock()
                .is_ok_and(|s| s.entered && s.asked.is_empty()),
        )
    }

    /// 画远处地形用的世界种子；服务端没给时为 `None`。
    pub fn far_land(&self) -> Option<FarLand> {
        self.source.land()
    }

    /// 服主对地图功能的限制；进服前是默认（不限）。
    pub fn map_rules(&self) -> MapRules {
        self.source.map_rules()
    }

    /// 服务端开放的水平区块半径，视距超过它的部分要不到区块。
    pub fn open_radius(&self) -> Option<i32> {
        self.source.open_radius()
    }

    /// 本机宿主改了开放范围和模拟距离，照新的要区块。只在服务也在本机时用。
    /// 还没进服时不用管，进服回复里带着新的。
    pub fn set_open_range(&self, view: [u8; 2], sim: u8) {
        if self.source.open_view().is_some() {
            self.source.set_open_view(view);
            self.sim_cap.store(sim, Ordering::Relaxed);
        }
    }

    /// 开关本地会话的确定性虚拟游戏时钟（默认关闭；仅本地进程内会话生效）。
    pub fn set_virtual_clock(&self, enabled: bool) -> bool {
        let Some(clock) = &self.walk.clock else {
            return false;
        };
        if let Ok(mut state) = self.walk.state.lock() {
            if clock.is_enabled() != enabled {
                clock.set_enabled(enabled);
                state.trail.reset_domain();
                self.walk
                    .publish(&state, self.spawn_serial.load(Ordering::Relaxed));
            }
        }
        true
    }

    /// 当前会话是否启用了确定性虚拟游戏时钟。
    pub fn virtual_clock_enabled(&self) -> bool {
        self.walk.clock.as_ref().is_some_and(|c| c.is_enabled())
    }

    /// 当前确定性虚拟游戏时钟的毫秒数；未启用时返回 `None`。
    pub fn virtual_clock_ms(&self) -> Option<u64> {
        self.walk
            .clock
            .as_ref()
            .filter(|c| c.is_enabled())
            .map(|c| c.now_ms())
    }

    /// 推进本地会话的确定性虚拟游戏时钟 `dt_ms` 毫秒；未启用时不产生效果。
    pub fn advance_virtual_clock(&self, dt_ms: u64) {
        if let Some(clock) = self.walk.clock.as_ref().filter(|c| c.is_enabled()) {
            clock.advance_ms(dt_ms);
        }
    }

    /// 本地会话启用虚拟时钟时，同步发出尚未确认的路径步子并等待服务端回复入队。
    pub fn flush_presence(&self) {
        if !self.virtual_clock_enabled() {
            return;
        }
        let Some(tx) = &self.walk.flush_tx else {
            return;
        };
        let (reply_tx, reply_rx) = oneshot::channel();
        if tx.send(reply_tx).is_ok() {
            let _ = reply_rx.blocking_recv();
        }
    }

    /// 每帧交来此刻的位姿；走过的路由会话记下，逐步报给服务端。失去碰撞基线时传空。
    pub fn set_pose(&self, pose: Option<PlayerPose>) {
        self.set_pose_with_motion(pose, None);
    }

    /// 每帧交来此刻的位姿与可选运动元数据（未传时由相邻步位移与耗时自动推导）。
    pub fn set_pose_with_motion(
        &self,
        pose: Option<PlayerPose>,
        motion: Option<mw_network::authority::MotionState>,
    ) {
        let serial = self.spawn_serial.load(Ordering::Relaxed);
        self.pose.send_replace((serial, pose));
        let now = self.walk.mark();
        let Ok(mut state) = self.walk.state.lock() else {
            return;
        };
        let changed = match pose {
            Some(pose) => state.trail.record_with_motion(pose, motion, now),
            None => {
                state.trail.clear();
                true
            }
        };
        if changed {
            self.walk.publish(&state, serial);
        }
    }

    /// 照 [`crate::Correction::after`] 重走之后，交回每一步实际到达的脚底位置。
    pub fn retrace(&self, feet: &[[f64; 3]]) {
        if let Ok(mut state) = self.walk.state.lock() {
            state.trail.retrace(feet);
            self.walk
                .publish(&state, self.spawn_serial.load(Ordering::Relaxed));
        }
    }

    /// 从收到的事件更新确认进度；服务端改了位置时填上怎么走。
    pub(crate) fn track_walk(&self, ev: &mut SessionEvent) {
        let now = self.walk.mark();
        let Ok(mut state) = self.walk.state.lock() else {
            return;
        };
        match ev {
            SessionEvent::Spawn { .. } | SessionEvent::SceneClearing => {
                state.entered = false;
                state.repair = repair::Budget::default();
                state.trail.clear();
            }
            SessionEvent::CommandAck { prediction, .. }
            | SessionEvent::CommandErr { prediction, .. } => {
                state.asked.remove(prediction);
            }
            SessionEvent::StateChanged(now) if !matches!(now, SessionState::Connected { .. }) => {
                state.entered = false;
                state.repair = repair::Budget::default();
                state.asked.clear();
            }
            SessionEvent::Presence {
                settled,
                own,
                correction,
                why,
                ..
            } => {
                state.entered = true;
                let too_fast = matches!(why, Some(p) if p.rule == PullRule::TooFast);
                let blocked = matches!(why, Some(p) if p.rule == PullRule::Blocked);
                let target = if blocked {
                    state.trail.after(settled.0).map(|s| s.pose.feet)
                } else {
                    None
                };
                *correction = state.trail.hear(*settled, *own, now, !too_fast);
                if correction.is_some() {
                    if let Some(why) = *why {
                        self.note_pull(why, own.feet);
                    }
                    // 多半是本机那里的方块过时了，马上重取；纯超速拉回不必刷区块。
                    if blocked {
                        let chunks = state.repair.take(Instant::now(), own.feet, target);
                        if !chunks.is_empty() {
                            let serial = self.spawn_serial.load(Ordering::Relaxed);
                            let _ = self.cmd_tx.send(WorkerMsg::RepairGround(serial, chunks));
                        }
                    } else if !too_fast {
                        let [x, y, z] = own.feet.map(|v| v.floor() as Coord);
                        let around = [
                            [0, 0, 0],
                            [1, 0, 0],
                            [-1, 0, 0],
                            [0, 0, 1],
                            [0, 0, -1],
                            [0, -1, 0],
                            [0, 2, 0],
                        ];
                        let near: BTreeSet<_> = around
                            .map(|d| BlockPos::new(x, y, z).offset(d).chunk())
                            .into();
                        self.refresh_chunks(near.into_iter().collect());
                    }
                }
            }
            _ => return,
        }
        // 序号在入场事件之后才加一，那时的路已经清空，下一次 `set_pose` 会重新交出去。
        self.walk
            .publish(&state, self.spawn_serial.load(Ordering::Relaxed));
    }
}
