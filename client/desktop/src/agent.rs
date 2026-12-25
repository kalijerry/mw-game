//! 桌面端代理控制接口：启用检测、探针扩展、事件日志、界面快照与跨帧任务队列。
//!
//! 仅在显式指定 `--agent` 或设置 `MW_AGENT=1` 时启用（同时隐含开启遥测探针）。
//! 所有命令都在主循环线程中通过 `Mailbox::drain` 与非阻塞延迟队列执行，
//! 合成输入走与真实键鼠相同的事件与绑定路径。

pub mod actuate;
pub mod audio_feed;
pub mod command_wait;
pub mod dispatch;
pub mod ego_state;
pub mod events;
pub mod ext;
pub mod inject;
pub mod keys;
pub mod oracle;
pub mod parse;
pub mod parse_input;
pub mod play;
pub mod play_tasks;
pub mod profile;
pub mod queue;
pub mod replay;
pub mod scene;
pub mod scene_state;
pub mod schema;
pub mod shell_pump;
pub mod shot;
pub mod shot_ring;
pub mod ui_scan;
pub mod ui_tree;
pub mod world;

pub use events::EventLog;
pub use ext::{active, drain_mailbox, enabled, extension, init, pop_deferred, DeferredReq};
pub use shot::{
    after_shot_draw, finish_shot, poll_shot_timeout, request_screenshot, set_window_size,
    stamp_shot, take_shot_for_draw,
};

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
pub(crate) struct AgentShared {
    ui: Vec<ui_scan::UiElement>,
    events: EventLog,
    clock: events::PlayClock,
    pending_actions: Vec<mw_play::ActionResult>,
    deferred: VecDeque<DeferredReq>,
    egui_events: Vec<egui::Event>,
    shots: shot::ShotState,
}

/// 进程级代理共享状态（仅 `--agent` / `MW_AGENT=1` 时初始化）。
pub struct AgentHub {
    pub(crate) mailbox: mw_telemetry::control::Mailbox,
    pub(crate) inner: Mutex<AgentShared>,
}

pub(crate) static HUB: OnceLock<AgentHub> = OnceLock::new();

/// 排入一条要注入下一帧 `egui::RawInput` 的合成事件。
pub fn push_egui_event(ev: egui::Event) {
    let Some(hub) = HUB.get() else { return };
    if let Ok(mut s) = hub.inner.lock() {
        s.egui_events.push(ev);
    }
}

/// 取走所有待注入 `egui::RawInput` 的合成事件。
pub fn take_egui_events() -> Vec<egui::Event> {
    let Some(hub) = HUB.get() else {
        return Vec::new();
    };
    hub.inner
        .lock()
        .map(|mut s| std::mem::take(&mut s.egui_events))
        .unwrap_or_default()
}

/// 更新最新一帧的界面元素快照（未启用代理时为空操作）。
pub fn set_ui_snapshot(list: &mw_ui::DrawList, scale: f32) {
    let Some(hub) = HUB.get() else { return };
    let elems = ui_scan::scan(list, scale);
    if let Ok(mut s) = hub.inner.lock() {
        s.ui = elems;
    }
}

/// 追加当前帧非模态 `mw-ui` 叠加层（如主线 HUD）的语义元素快照。
pub fn append_ui_snapshot(list: &mw_ui::DrawList, scale: f32) {
    let Some(hub) = HUB.get() else { return };
    if list.hints().is_empty() {
        return;
    }
    let extra = ui_scan::scan_mw_ui(list, scale);
    if let Ok(mut s) = hub.inner.lock() {
        s.ui.extend(extra);
    }
}

/// 取出当前界面元素快照（JSON）。
pub fn ui_snapshot() -> Vec<Value> {
    let Some(hub) = HUB.get() else {
        return Vec::new();
    };
    hub.inner
        .lock()
        .map(|s| s.ui.iter().map(ui_scan::UiElement::to_json).collect())
        .unwrap_or_default()
}

/// 取出当前界面元素快照（强类型，供 `widget_act` 与 `drag` 校验启用与遮挡）。
pub fn ui_elements() -> Vec<ui_scan::UiElement> {
    let Some(hub) = HUB.get() else {
        return Vec::new();
    };
    hub.inner.lock().map(|s| s.ui.clone()).unwrap_or_default()
}

/// 同步当前游玩局的时间源（`remote=true` 时从首次观测时刻起走单调累计游玩毫秒）。
pub fn sync_play_clock(remote: bool) {
    let Some(hub) = HUB.get() else { return };
    if let Ok(mut s) = hub.inner.lock() {
        s.clock.sync(remote, std::time::Instant::now());
    }
}

/// 离开游玩局时复位代理时间源，使标题、性能与加载页沿用各自传入时间。
pub fn reset_play_clock() {
    let Some(hub) = HUB.get() else { return };
    if let Ok(mut s) = hub.inner.lock() {
        s.clock.reset();
    }
}

/// 解析对外暴露的毫秒时间戳：单机透传 `sim_ms`，接服务端时返回不倒退的累计游玩毫秒。
pub fn effective_time_ms(sim_ms: u64) -> u64 {
    let Some(hub) = HUB.get() else {
        return sim_ms;
    };
    hub.inner
        .lock()
        .map(|mut s| s.clock.resolve(sim_ms, std::time::Instant::now()))
        .unwrap_or(sim_ms)
}

/// 记录一条代理可见事件。
pub fn record_event(t_ms: u64, kind: &str, text: impl Into<String>) {
    let Some(hub) = HUB.get() else { return };
    if let Ok(mut s) = hub.inner.lock() {
        let resolved = s.clock.resolve(t_ms, std::time::Instant::now());
        s.events.push(resolved, kind, text);
    }
}

/// 记录聊天记录增量。
pub fn sync_chat(t_ms: u64, lines: &[&mw_chat::Line]) {
    let Some(hub) = HUB.get() else { return };
    if let Ok(mut s) = hub.inner.lock() {
        let resolved = s.clock.resolve(t_ms, std::time::Instant::now());
        s.events.sync_chat(resolved, lines);
    }
}

/// 记录已提交的动作结果，供 `agent.action` 和 `agent.events` 消费。
pub fn record_action_results(t_ms: u64, results: &[mw_play::ActionResult]) {
    let Some(hub) = HUB.get() else { return };
    if let Ok(mut s) = hub.inner.lock() {
        let resolved = s.clock.resolve(t_ms, std::time::Instant::now());
        for r in results {
            let text = match &r.outcome {
                Ok(out) => format!("op={} ok ({} bytes)", r.op, out.len()),
                Err(e) => format!("op={} rejected: {e:?}", r.op),
            };
            s.events.push(resolved, "action", text);
        }
        s.pending_actions.extend(results.iter().cloned());
    }
}

/// 取走缓存的动作结果（供 `agent.action` 配对）。
pub fn take_action_results() -> Vec<mw_play::ActionResult> {
    let Some(hub) = HUB.get() else {
        return Vec::new();
    };
    hub.inner
        .lock()
        .map(|mut s| std::mem::take(&mut s.pending_actions))
        .unwrap_or_default()
}

/// 读取 `since` 之后的增量事件。
pub fn events_since(since: u64) -> Vec<Value> {
    let Some(hub) = HUB.get() else {
        return Vec::new();
    };
    hub.inner
        .lock()
        .map(|s| s.events.since(since))
        .unwrap_or_default()
}

/// 当前事件日志下一个序号。
pub fn next_event_seq() -> u64 {
    let Some(hub) = HUB.get() else { return 0 };
    hub.inner.lock().map(|s| s.events.next_seq()).unwrap_or(0)
}

/// 返回当前命令邮箱中未超时的排队条数。
pub fn mailbox_pending() -> usize {
    HUB.get().map_or(0, |h| h.mailbox.pending())
}

/// 构造失败 JSON 应答。
pub fn err_json(msg: impl Into<String>) -> Value {
    json!({
        "ok": false,
        "error": msg.into(),
    })
}

/// 默认截图路径：探针目录下的 `shot-<时间戳>.png`。
pub fn default_shot_path() -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    mw_telemetry::probe::default_dir().join(format!("shot-{stamp}.png"))
}
