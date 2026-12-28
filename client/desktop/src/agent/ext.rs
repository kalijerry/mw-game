//! `mw-telemetry` 探针扩展接线与命令分发队列。

use super::{err_json, schema, AgentHub, AgentShared, HUB};
use mw_telemetry::control::{Extension, Mailbox};
use serde_json::Value;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

/// 立即命令默认等待主循环处理的超时时间。
const DEFAULT_TIMEOUT_MS: u64 = 15_000;
/// 跨帧命令默认等待完成的超时时间。
const DEFERRED_TIMEOUT_MS: u64 = 65_000;

/// 待跨帧执行的代理请求。
pub struct DeferredReq {
    /// 原始请求 JSON。
    pub req: Value,
    /// 回复通道（探针线程等待结果，不阻塞渲染）。
    pub reply: mpsc::Sender<Value>,
}

impl DeferredReq {
    /// 发送应答 JSON（接收端已超时丢弃时忽略错误）。
    pub fn send(self, value: Value) {
        let _ = self.reply.send(value);
    }
}

struct DesktopExt {
    hub: &'static AgentHub,
}

fn is_deferred_cmd(cmd: &str) -> bool {
    matches!(
        cmd,
        "agent.act"
            | "agent.wait"
            | "agent.frames"
            | "agent.screenshot"
            | "agent.action"
            | "agent.interact"
            | "agent.look_delta"
            | "agent.hold"
            | "agent.drag"
            | "agent.command"
    )
}

fn is_known_cmd(cmd: &str) -> bool {
    matches!(
        cmd,
        "agent.state"
            | "agent.ego_state"
            | "agent.inventory"
            | "agent.look"
            | "agent.look_delta"
            | "agent.hold"
            | "agent.widget_act"
            | "agent.drag"
            | "agent.think_pause"
            | "agent.act"
            | "agent.wait"
            | "agent.blocks"
            | "agent.find"
            | "agent.goto"
            | "agent.command"
            | "agent.action"
            | "agent.interact"
            | "agent.window"
            | "agent.window_click"
            | "agent.events"
            | "agent.save"
            | "agent.quit"
            | "agent.key"
            | "agent.mouse"
            | "agent.text"
            | "agent.screenshot"
            | "agent.ui"
            | "agent.frames"
            | "agent.actors"
            | "agent.drops"
            | "agent.spawn_actor"
            | "agent.set_blocks"
            | "agent.trials"
    )
}

impl Extension for DesktopExt {
    fn tools(&self) -> Value {
        schema::tools_json_for(super::profile::active_profile())
    }

    fn handle(&self, req: &Value) -> Option<Value> {
        let cmd = req.get("cmd").and_then(Value::as_str)?;
        // 调试器要联机操作记录，不经游戏主线程。
        if cmd == "ops" {
            return Some(crate::probe::save_ops());
        }
        if !is_known_cmd(cmd) {
            return None;
        }
        if let Err(reason) = super::profile::check_request(super::profile::active_profile(), req) {
            return Some(err_json(reason));
        }
        let default_ms = if is_deferred_cmd(cmd) {
            DEFERRED_TIMEOUT_MS
        } else {
            DEFAULT_TIMEOUT_MS
        };
        let timeout_ms = req
            .get("timeout_ms")
            .and_then(Value::as_u64)
            .unwrap_or(default_ms)
            .clamp(500, 120_000);
        let timeout = Duration::from_millis(timeout_ms);

        if !is_deferred_cmd(cmd) {
            return Some(self.hub.mailbox.ask(req.clone(), timeout));
        }
        let (tx, rx) = mpsc::channel();
        match self.hub.inner.lock() {
            Ok(mut s) => s.deferred.push_back(DeferredReq {
                req: req.clone(),
                reply: tx,
            }),
            Err(_) => return Some(err_json("代理队列锁已损坏")),
        }
        Some(match rx.recv_timeout(timeout) {
            Ok(v) => v,
            Err(mpsc::RecvTimeoutError::Timeout) => err_json(format!(
                "游戏主循环在 {} 秒内没有完成这条命令",
                timeout.as_secs()
            )),
            Err(mpsc::RecvTimeoutError::Disconnected) => err_json("游戏主循环已停止，命令未处理"),
        })
    }
}

/// 检查启动参数或环境变量是否启用代理控制模式，并同步解析 `authentic|dev` 模式。
pub fn enabled(args: &[std::ffi::OsString]) -> bool {
    let mw_agent_env = std::env::var_os("MW_AGENT").is_some_and(|v| v != "0" && !v.is_empty());
    let mode = super::profile::resolve_launch_mode(args, mw_agent_env);
    if let Some(bad) = &mode.invalid_profile {
        eprintln!("无效的 --playtest-profile={bad:?}，仅支持 authentic 或 dev；已回退到 authentic");
    }
    if mode.enabled {
        super::profile::set_active_profile(mode.profile);
        super::oracle::configure_clock_mode(args);
    }
    mode.enabled
}

/// 初始化代理状态（仅在启用时调用一次）。
pub fn init(on: bool) {
    if on {
        // 代理开的客户端是拿来走查的：操作丢了直接失败。
        mw_net_glue::fail_on_lost_ops();
        let _ = HUB.set(AgentHub {
            mailbox: Mailbox::new(),
            inner: Mutex::new(AgentShared::default()),
        });
    }
}

/// 是否已启用代理控制模式。
pub fn active() -> bool {
    HUB.get().is_some()
}

/// 返回需要注册到 `Probe::start_with` 的扩展实现。
pub fn extension() -> Option<Arc<dyn Extension>> {
    HUB.get()
        .map(|hub| Arc::new(DesktopExt { hub }) as Arc<dyn Extension>)
}

/// 主线程调用：取出所有已排队的立即命令并逐条执行应答。
pub fn drain_mailbox(f: impl FnMut(&Value) -> Value) {
    if let Some(hub) = HUB.get() {
        hub.mailbox.drain(f);
    }
}

/// 主线程调用：若当前跨帧任务空闲，从延迟队列取一条请求。
pub fn pop_deferred() -> Option<DeferredReq> {
    let hub = HUB.get()?;
    hub.inner.lock().ok()?.deferred.pop_front()
}
