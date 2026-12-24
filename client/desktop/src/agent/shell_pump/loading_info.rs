//! 加载页代理状态快照序列化与跨帧延迟命令分发。

use super::LoadingAgentState;
use crate::agent::{
    self, parse, parse_input, profile,
    queue::{ActiveTask, TaskRunner},
    DeferredReq,
};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// 加载页对外暴露的阶段与进度快照（无可靠总量时不编造百分比）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadingSnapshot {
    /// 入口类型：`"create"` 或 `"load"`。
    pub kind: &'static str,
    /// 内部粗粒度步骤标识。
    pub step: &'static str,
    /// 稳定阶段标识（与 `LoadingPhase` 一一对应）。
    pub phase: &'static str,
    /// 可读阶段描述（与界面文案一致）。
    pub phase_label: String,
    /// 阶段步骤序号（1..=5）。
    pub phase_step: usize,
    /// 阶段总步骤数（5）。
    pub phase_steps: usize,
    /// 确定进度百分比（0..=99）；不确定阶段为 `None`。
    pub progress_percent: Option<u32>,
    /// 已完成数量；不确定阶段为 `None`。
    pub done: Option<usize>,
    /// 总数量；不确定阶段为 `None`。
    pub total: Option<usize>,
    /// 可选补充说明（如重试提示）。
    pub detail: Option<String>,
}

/// 组装 `agent.state` / `agent.ego_state` 的 `loading` 字段。
pub(super) fn progress_object(state: &LoadingAgentState, now: Instant) -> Value {
    let base = match state.snapshot() {
        Some(s) => json!({
            "active": state.is_active(),
            "job_id": state.job_id(),
            "elapsed_ms": state.elapsed_ms(now),
            "timeout_ms": state.timeout_ms(),
            "timed_out": state.is_timed_out(),
            "cancelled": state.is_cancelled(),
            "kind": s.kind,
            "step": s.step,
            "phase": s.phase,
            "phase_label": s.phase_label,
            "phase_step": s.phase_step,
            "phase_steps": s.phase_steps,
            "indeterminate": s.progress_percent.is_none(),
            "progress_percent": s.progress_percent,
            "done": s.done,
            "total": s.total,
            "detail": s.detail,
        }),
        None => json!({
            "active": state.is_active(),
            "job_id": state.job_id(),
            "elapsed_ms": state.elapsed_ms(now),
            "timeout_ms": state.timeout_ms(),
            "timed_out": state.is_timed_out(),
            "cancelled": state.is_cancelled(),
            "kind": Value::Null,
            "step": "waiting_first_frame",
            "phase": "initializing",
            "phase_label": "等待加载阶段上报…",
            "phase_step": 1,
            "phase_steps": 5,
            "indeterminate": true,
            "progress_percent": Value::Null,
            "done": Value::Null,
            "total": Value::Null,
            "detail": Value::Null,
        }),
    };
    base
}

/// 组装加载界面完整的只读状态响应。
pub(super) fn loading_state_json(state: &LoadingAgentState, now: Instant) -> Value {
    json!({
        "ok": true,
        "profile": profile::active_profile().as_str(),
        "mode": "survival",
        "screen": "loading",
        "active_screen": "loading",
        "coords_visible": false,
        "loading": progress_object(state, now),
        "player": Value::Null,
        "held": Value::Null,
        "target": Value::Null,
    })
}

/// 分发加载界面支持的跨帧延迟命令（`agent.wait` 与 `agent.screenshot`）。
pub(super) fn dispatch_deferred(
    item: DeferredReq,
    runner: &mut TaskRunner,
    now: Instant,
    window: &winit::window::Window,
) {
    dispatch_deferred_with(item, runner, now, agent::request_screenshot, || {
        window.request_redraw()
    });
}

/// 可测试的加载界面延迟命令分发内核（不依赖窗口句柄）。
pub(super) fn dispatch_deferred_with(
    item: DeferredReq,
    runner: &mut TaskRunner,
    now: Instant,
    on_screenshot: impl FnOnce(PathBuf, mpsc::Sender<Value>),
    on_redraw: impl FnOnce(),
) {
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
        "agent.screenshot" => {
            let path = parse_input::parse_screenshot_path(&item.req);
            on_screenshot(path, item.reply);
            on_redraw();
        }
        other => item.send(agent::err_json(format!(
            "当前处于 loading 界面，不支持命令 {other}"
        ))),
    }
}
