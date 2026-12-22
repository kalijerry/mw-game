//! 桌面端代理控制接口：启用检测、探针扩展、事件日志、界面快照与跨帧任务队列。
//!
//! 仅在显式指定 `--agent` 或设置 `MW_AGENT=1` 时启用（同时隐含开启遥测探针）。
//! 所有命令都在主循环线程中通过 `Mailbox::drain` 与非阻塞延迟队列执行，
//! 合成输入走与真实键鼠相同的事件与绑定路径。

pub mod dispatch;
pub mod events;
pub mod ext;
pub mod inject;
pub mod keys;
pub mod parse;
pub mod parse_input;
pub mod play;
pub mod play_tasks;
pub mod queue;
pub mod schema;
pub mod ui_scan;
pub mod world;

pub use events::EventLog;
pub use ext::{active, drain_mailbox, enabled, extension, init, pop_deferred, DeferredReq};

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{mpsc, Mutex, OnceLock};

#[derive(Default)]
pub(crate) struct AgentShared {
    ui: Vec<ui_scan::UiElement>,
    events: EventLog,
    pending_actions: Vec<mw_play::ActionResult>,
    deferred: VecDeque<DeferredReq>,
    egui_events: Vec<egui::Event>,
    shot_inflight: Option<(PathBuf, mpsc::Sender<Value>)>,
    shot_waiting: VecDeque<(PathBuf, mpsc::Sender<Value>)>,
    window_size: (u32, u32),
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

/// 取出当前界面元素快照。
pub fn ui_snapshot() -> Vec<Value> {
    let Some(hub) = HUB.get() else {
        return Vec::new();
    };
    hub.inner
        .lock()
        .map(|s| s.ui.iter().map(ui_scan::UiElement::to_json).collect())
        .unwrap_or_default()
}

/// 记录一条代理可见事件。
pub fn record_event(t_ms: u64, kind: &str, text: impl Into<String>) {
    let Some(hub) = HUB.get() else { return };
    if let Ok(mut s) = hub.inner.lock() {
        s.events.push(t_ms, kind, text);
    }
}

/// 记录聊天记录增量。
pub fn sync_chat(t_ms: u64, lines: &[&mw_chat::Line]) {
    let Some(hub) = HUB.get() else { return };
    if let Ok(mut s) = hub.inner.lock() {
        s.events.sync_chat(t_ms, lines);
    }
}

/// 记录已提交的动作结果，供 `agent.action` 和 `agent.events` 消费。
pub fn record_action_results(t_ms: u64, results: &[mw_play::ActionResult]) {
    let Some(hub) = HUB.get() else { return };
    if let Ok(mut s) = hub.inner.lock() {
        for r in results {
            let text = match &r.outcome {
                Ok(out) => format!("op={} ok ({} bytes)", r.op, out.len()),
                Err(e) => format!("op={} rejected: {e:?}", r.op),
            };
            s.events.push(t_ms, "action", text);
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

/// 登记截图请求，等待下一帧 `gpu.draw` 执行并在写盘完成后应答。
pub fn request_screenshot(path: PathBuf, reply: mpsc::Sender<Value>) {
    let Some(hub) = HUB.get() else {
        let _ = reply.send(err_json("代理未启用"));
        return;
    };
    if let Ok(mut s) = hub.inner.lock() {
        s.shot_waiting.push_back((path, reply));
    }
}

/// 取出当前帧需要传递给 `gpu.draw` 的代理截图路径。
pub fn take_shot_for_draw() -> Option<PathBuf> {
    let hub = HUB.get()?;
    let mut s = hub.inner.lock().ok()?;
    if s.shot_inflight.is_some() {
        return None;
    }
    let (path, reply) = s.shot_waiting.pop_front()?;
    s.shot_inflight = Some((path.clone(), reply));
    Some(path)
}

/// 记录窗口物理尺寸，供截图返回宽高。
pub fn set_window_size(width: u32, height: u32) {
    let Some(hub) = HUB.get() else { return };
    if let Ok(mut s) = hub.inner.lock() {
        s.window_size = (width, height);
    }
}

/// 尝试将完成的截图结果交给代理应答；若匹配代理截图则返回 `true`。
pub fn finish_shot(path: &std::path::Path, result: &Result<(), String>) -> bool {
    let Some(hub) = HUB.get() else { return false };
    let Ok(mut s) = hub.inner.lock() else {
        return false;
    };
    let matches = s.shot_inflight.as_ref().is_some_and(|(p, _)| p == path);
    if !matches {
        return false;
    }
    let (path, reply) = s.shot_inflight.take().expect("checked");
    let (w, h) = s.window_size;
    let resp = match result {
        Ok(()) => json!({
            "ok": true,
            "path": path.to_string_lossy(),
            "width": w,
            "height": h,
        }),
        Err(e) => err_json(format!("截图失败：{e}")),
    };
    let _ = reply.send(resp);
    true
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
