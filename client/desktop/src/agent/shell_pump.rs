//! 应用外壳级代理泵：统一驱动标题、加载、性能场景，并管理加载页只读进度/超时/取消。

mod loading_info;
pub use loading_info::LoadingSnapshot;

use crate::agent::{
    self,
    actuate::{self, ActuateRunner},
    dispatch, parse, parse_input, profile,
    queue::{TaskRunner, TickStep},
};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use winit::event_loop::ActiveEventLoop;
mod handle_loading_cmd_ops;
#[cfg(test)]
pub use handle_loading_cmd_ops::handle_loading_cmd;
pub use handle_loading_cmd_ops::pump_loading;

/// 加载页默认代理超时阈值（秒）。
pub const DEFAULT_LOADING_TIMEOUT_SECS: u64 = 90;

/// 应用外壳持有的代理运行状态（任务队列、平滑原语与加载页监测）。
#[derive(Default)]
pub struct AgentHost {
    /// 跨帧阻塞任务队列。
    pub runner: TaskRunner,
    /// 平滑视角/持续按键/拖拽执行器。
    pub actuate: ActuateRunner,
    /// 加载页监测状态。
    pub loading: LoadingAgentState,
}

impl AgentHost {
    /// 离开游玩局时复位思考暂停与游玩时钟，并取消在途任务。
    pub fn leave_play(&mut self, reason: &str) {
        actuate::set_think_paused(false);
        agent::reset_play_clock();
        self.actuate.cancel(reason);
        self.runner.cancel(reason);
    }

    /// 驱动标题页或性能页的代理泵。
    pub fn pump_non_play(
        &mut self,
        screen: &str,
        window: &winit::window::Window,
        events: &ActiveEventLoop,
    ) {
        self.loading.reset();
        actuate::set_think_paused(false);
        agent::reset_play_clock();
        dispatch::pump_non_play(screen, window, events, &mut self.runner);
    }

    /// 驱动加载页代理泵，返回需要的场景退出动作。
    pub fn pump_loading(&mut self, window: &winit::window::Window, job_id: u64) -> LoadingPumpExit {
        pump_loading(window, &mut self.runner, &mut self.loading, job_id)
    }
}

/// 加载页代理监测状态（不侵入 `loading.rs` 私有实现）。
#[derive(Clone, Debug)]
pub struct LoadingAgentState {
    started_at: Option<Instant>,
    job_id: u64,
    timeout: Duration,
    cancelled: bool,
    timed_out: bool,
    snapshot: Option<LoadingSnapshot>,
}

impl Default for LoadingAgentState {
    fn default() -> Self {
        Self {
            started_at: None,
            job_id: 0,
            timeout: Duration::from_secs(DEFAULT_LOADING_TIMEOUT_SECS),
            cancelled: false,
            timed_out: false,
            snapshot: None,
        }
    }
}

impl LoadingAgentState {
    /// 以指定超时构造监测状态（用于测试或定制配置）。
    #[cfg(test)]
    pub fn with_timeout(timeout: Duration) -> Self {
        Self {
            timeout,
            ..Default::default()
        }
    }

    /// 观察当前处于加载场景，首次进入或任务切换时记录起点并重置快照。
    pub fn observe(&mut self, now: Instant, job_id: u64) {
        if self.started_at.is_none() || self.job_id != job_id {
            self.started_at = Some(now);
            self.job_id = job_id;
            self.cancelled = false;
            self.timed_out = false;
            self.snapshot = None;
        }
    }

    /// 更新当前加载阶段与进度快照。
    pub fn set_snapshot(&mut self, snapshot: LoadingSnapshot) {
        self.snapshot = Some(snapshot);
    }

    /// 离开加载场景时复位。
    pub fn reset(&mut self) {
        self.started_at = None;
        self.cancelled = false;
        self.timed_out = false;
        self.snapshot = None;
    }

    pub(super) fn is_active(&self) -> bool {
        !self.cancelled && !self.timed_out
    }

    pub(super) fn job_id(&self) -> u64 {
        self.job_id
    }

    pub(super) fn timeout_ms(&self) -> u64 {
        self.timeout.as_millis() as u64
    }

    pub(super) fn is_timed_out(&self) -> bool {
        self.timed_out
    }

    pub(super) fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    pub(super) fn snapshot(&self) -> Option<&LoadingSnapshot> {
        self.snapshot.as_ref()
    }

    /// 已加载耗时（毫秒）。
    pub fn elapsed_ms(&self, now: Instant) -> u64 {
        self.started_at
            .map(|t| now.saturating_duration_since(t).as_millis() as u64)
            .unwrap_or(0)
    }

    /// 检查是否超过加载超时阈值，若超时则置位并返回 `true`。
    pub fn check_timeout(&mut self, now: Instant) -> bool {
        if self.timed_out {
            return true;
        }
        if let Some(t) = self.started_at {
            if now.saturating_duration_since(t) >= self.timeout {
                self.timed_out = true;
                return true;
            }
        }
        false
    }

    /// 标记为已由代理请求取消。
    pub fn mark_cancelled(&mut self) {
        self.cancelled = true;
    }

    /// 输出只读加载进度 JSON。
    pub fn progress_json(&self, now: Instant) -> Value {
        loading_info::loading_state_json(self, now)
    }
}

/// 加载页代理泵驱动后需要外壳执行的场景迁移指令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadingPumpExit {
    /// 保持加载页。
    Stay,
    /// 代理请求取消加载并返回标题。
    Cancel,
    /// 加载超时，返回标题并提示错误。
    Timeout(String),
    /// 代理请求退出应用。
    Quit,
}

#[cfg(test)]
mod tests;
