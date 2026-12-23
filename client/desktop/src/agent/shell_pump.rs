//! 应用外壳级代理泵：统一驱动标题、加载、性能场景，并管理加载页只读进度/超时/取消。

use crate::agent::{
    self,
    actuate::{self, ActuateRunner},
    dispatch, parse, parse_input, profile,
    queue::{ActiveTask, TaskRunner, TickStep},
};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use winit::event_loop::ActiveEventLoop;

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
}

impl Default for LoadingAgentState {
    fn default() -> Self {
        Self {
            started_at: None,
            job_id: 0,
            timeout: Duration::from_secs(DEFAULT_LOADING_TIMEOUT_SECS),
            cancelled: false,
            timed_out: false,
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

    /// 观察当前处于加载场景，首次进入时记录起点与任务号。
    pub fn observe(&mut self, now: Instant, job_id: u64) {
        if self.started_at.is_none() || self.job_id != job_id {
            self.started_at = Some(now);
            self.job_id = job_id;
            self.cancelled = false;
            self.timed_out = false;
        }
    }

    /// 离开加载场景时复位。
    pub fn reset(&mut self) {
        self.started_at = None;
        self.cancelled = false;
        self.timed_out = false;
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
        json!({
            "ok": true,
            "profile": profile::active_profile().as_str(),
            "mode": "survival",
            "screen": "loading",
            "active_screen": "loading",
            "coords_visible": false,
            "loading": {
                "active": !self.cancelled && !self.timed_out,
                "job_id": self.job_id,
                "elapsed_ms": self.elapsed_ms(now),
                "timeout_ms": self.timeout.as_millis() as u64,
                "timed_out": self.timed_out,
                "cancelled": self.cancelled,
            },
            "player": Value::Null,
            "held": Value::Null,
            "target": Value::Null,
        })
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

/// 在加载页执行一条立即命令（纯分派逻辑，便于单元测试）。
pub fn handle_loading_cmd(
    state: &mut LoadingAgentState,
    req: &Value,
    now: Instant,
) -> (Value, LoadingPumpExit) {
    if let Err(e) = profile::check_request(profile::active_profile(), req) {
        return (agent::err_json(e), LoadingPumpExit::Stay);
    }
    let cmd = req.get("cmd").and_then(Value::as_str).unwrap_or("");
    match cmd {
        "agent.state" | "agent.ego_state" => (state.progress_json(now), LoadingPumpExit::Stay),
        "agent.ui" => (
            json!({"ok": true, "screen": "loading", "elements": agent::ui_snapshot()}),
            LoadingPumpExit::Stay,
        ),
        "agent.events" => {
            let events = profile::sanitize_events(
                agent::events_since(parse::parse_events(req)),
                profile::active_profile(),
                false,
            );
            (json!({"ok": true, "events": events}), LoadingPumpExit::Stay)
        }
        "agent.think_pause" => (
            agent::err_json("加载页不支持 agent.think_pause"),
            LoadingPumpExit::Stay,
        ),
        "agent.key" => match parse_input::parse_key_req(req) {
            Ok(kr) if kr.key.code == winit::keyboard::KeyCode::Escape => {
                state.mark_cancelled();
                (
                    json!({"ok": true, "screen": "loading", "cancelled": true}),
                    LoadingPumpExit::Cancel,
                )
            }
            Ok(_) => (
                agent::err_json("加载页仅支持只读查询或按 Escape 取消"),
                LoadingPumpExit::Stay,
            ),
            Err(e) => (agent::err_json(e), LoadingPumpExit::Stay),
        },
        "agent.quit" => {
            state.mark_cancelled();
            (json!({"ok": true, "quitting": true}), LoadingPumpExit::Quit)
        }
        other => (
            agent::err_json(format!("当前处于 loading 界面，不支持命令 {other}")),
            LoadingPumpExit::Stay,
        ),
    }
}

/// 驱动加载页的代理邮箱、跨帧等待与超时/取消判定。
pub fn pump_loading(
    window: &winit::window::Window,
    runner: &mut TaskRunner,
    loading: &mut LoadingAgentState,
    job_id: u64,
) -> LoadingPumpExit {
    actuate::set_think_paused(false);
    let now = Instant::now();
    loading.observe(now, job_id);
    let (ms, pend) = (loading.elapsed_ms(now), agent::mailbox_pending());
    agent::oracle::poll_non_play("loading", true, ms, pend);
    let size = window.inner_size();
    agent::set_window_size(size.width, size.height);
    agent::poll_shot_timeout();

    let mut exit = LoadingPumpExit::Stay;
    agent::drain_mailbox(|req| {
        let (resp, next) = handle_loading_cmd(loading, req, now);
        agent::oracle::record_replay_req(req, 0);
        if next != LoadingPumpExit::Stay {
            exit = next;
        }
        resp
    });
    if exit != LoadingPumpExit::Stay {
        loading.reset();
        return exit;
    }
    if loading.check_timeout(now) {
        let elapsed = loading.elapsed_ms(now);
        agent::record_event(elapsed, "notice", "loading timed out");
        loading.reset();
        return LoadingPumpExit::Timeout("世界加载超时".into());
    }
    if let TickStep::FinishWait { events_from, reply } = runner.tick(now) {
        let evs = profile::sanitize_events(
            agent::events_since(events_from),
            profile::active_profile(),
            false,
        );
        let _ = reply.send(json!({
            "ok": true,
            "screen": "loading",
            "loading": loading.progress_json(now)["loading"],
            "events": evs,
        }));
    }
    if !runner.busy() {
        if let Some(item) = agent::pop_deferred() {
            let cmd = item
                .req
                .get("cmd")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            match cmd.as_str() {
                "agent.wait" => match parse::parse_wait(&item.req) {
                    Ok(secs) => runner.start(
                        ActiveTask::Wait {
                            elapsed: Duration::ZERO,
                            target: Duration::from_secs_f32(secs),
                            events_from: agent::next_event_seq(),
                            reply: item.reply,
                        },
                        now,
                    ),
                    Err(e) => item.send(agent::err_json(e)),
                },
                other => item.send(agent::err_json(format!(
                    "当前处于 loading 界面，不支持命令 {other}"
                ))),
            }
        }
    }
    LoadingPumpExit::Stay
}

#[cfg(test)]
mod tests;
