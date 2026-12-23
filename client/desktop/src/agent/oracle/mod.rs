//! 独立旁路预言机扩展（`oracle.*` 前缀）：只读观测异常、回放与截图突发环并写出脱敏证据包。
//!
//! 本模块不包含任何操作游戏的命令，可安全登记到 `mw_telemetry::CompositeExtension`
//! 的 `oracle.` 前缀下，与玩家代理的决策通道完全隔离。
#![allow(dead_code)] // 预言机入口留待 #3647 组合接线

pub mod bundle;
mod ext;
pub mod perf;
mod redact;
pub mod softlock;
pub mod visual;
mod wiring;

pub use wiring::{
    advance_play_frame, configure_clock_mode, poll_non_play, record_replay_req, sync_play_session,
};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod wiring_tests;

use crate::agent::{replay, shot_ring};
use bundle::{redact_json, redact_text, sanitize_id, write_bundle, BundleInput, BundleLimits};
use mw_playtest::{AgentProfile, ClockMode, OracleEvent};
use mw_telemetry::control::Extension;
use mw_telemetry::Telemetry;
use perf::PerfMonitor;
use serde_json::{json, Value};
use softlock::{SoftlockDetector, SoftlockSample};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};
use visual::{PixelFrame, VisualDetector, VisualMetrics};

/// 预言机事件环默认容量上限。
pub const DEFAULT_EVENT_CAP: usize = 1024;

/// 预言机全局状态机（与 `AgentHub` 决策状态分离）。
pub struct OracleHub {
    event_cap: usize,
    next_seq: u64,
    dropped: u64,
    sim_tick: u64,
    frame_index: u64,
    elapsed_ms: u64,
    configured_clock_mode: ClockMode,
    force_realtime: bool,
    last_tel_poll_at: Option<std::time::Instant>,
    last_crash_poll_at: Option<std::time::Instant>,
    events: VecDeque<OracleEvent>,
    softlock: SoftlockDetector,
    visual: VisualDetector,
    perf: PerfMonitor,
    extra_tokens: Vec<String>,
}

impl Default for OracleHub {
    fn default() -> Self {
        Self::new(DEFAULT_EVENT_CAP)
    }
}

impl OracleHub {
    /// 创建指定事件环容量的预言机状态机。
    pub fn new(event_cap: usize) -> Self {
        Self {
            event_cap: event_cap.max(1),
            next_seq: 1,
            dropped: 0,
            sim_tick: 0,
            frame_index: 0,
            elapsed_ms: 0,
            configured_clock_mode: ClockMode::Realtime,
            force_realtime: false,
            last_tel_poll_at: None,
            last_crash_poll_at: None,
            events: VecDeque::new(),
            softlock: SoftlockDetector::default(),
            visual: VisualDetector::default(),
            perf: PerfMonitor::default(),
            extra_tokens: Vec::new(),
        }
    }

    fn push_event(&mut self, ev: OracleEvent) {
        if self.events.len() >= self.event_cap {
            self.events.pop_front();
            self.dropped += 1;
        }
        self.events.push_back(ev);
    }

    fn record_batch(&mut self, evs: &[OracleEvent], next_seq: u64) {
        self.next_seq = next_seq;
        for ev in evs {
            self.push_event(ev.clone());
        }
    }

    fn tokens(&self) -> Vec<&str> {
        self.extra_tokens.iter().map(String::as_str).collect()
    }

    /// 更新当前只读模拟时钟基准。
    pub fn set_clock(&mut self, sim_tick: u64, frame_index: u64, elapsed_ms: u64) {
        (self.sim_tick, self.frame_index, self.elapsed_ms) = (sim_tick, frame_index, elapsed_ms);
    }

    /// 设置会话启动时请求的时钟模式。
    pub fn set_configured_clock_mode(&mut self, mode: ClockMode) {
        self.configured_clock_mode = mode;
    }

    /// 在联机或性能测试场景强制使用 `ClockMode::Realtime`。
    pub fn set_force_realtime(&mut self, force: bool) {
        self.force_realtime = force;
    }

    /// 返回实际生效的时钟模式。
    pub const fn effective_clock_mode(&self) -> ClockMode {
        if self.force_realtime {
            ClockMode::Realtime
        } else {
            self.configured_clock_mode
        }
    }

    /// 登记需要从证据包与查询输出中剔除的探针令牌。
    pub fn add_redacted_token(&mut self, token: impl Into<String>) {
        let tok = token.into();
        if !tok.is_empty() && !self.extra_tokens.contains(&tok) {
            self.extra_tokens.push(tok);
        }
    }

    /// 观测一帧软锁快照并记录新触发事件。
    pub fn observe_softlock(&mut self, sample: &SoftlockSample) -> Vec<OracleEvent> {
        let mut seq = self.next_seq;
        let evs = self.softlock.observe(sample, &mut || {
            let cur = seq;
            seq += 1;
            cur
        });
        self.record_batch(&evs, seq);
        evs
    }

    /// 检测一帧像素数据并记录新触发视觉异常事件。
    pub fn inspect_visual(&mut self, frame: &PixelFrame<'_>) -> (VisualMetrics, Vec<OracleEvent>) {
        let mut seq = self.next_seq;
        let (metrics, evs) = self.visual.inspect(frame, &mut || {
            let cur = seq;
            seq += 1;
            cur
        });
        self.record_batch(&evs, seq);
        (metrics, evs)
    }

    /// 轮询 `mw-telemetry` 遥测中枢与最新脱敏崩溃报告路径。
    pub fn poll_telemetry(&mut self, tel: &Telemetry, crash: Option<String>) -> Vec<OracleEvent> {
        let mut seq = self.next_seq;
        let evs = self.perf.poll(tel, self.sim_tick, crash, &mut || {
            let cur = seq;
            seq += 1;
            cur
        });
        self.record_batch(&evs, seq);
        evs
    }

    /// 返回 `seq >= since` 的最多 `limit` 条脱敏异常事件。
    pub fn events_since(&self, since: u64, limit: usize) -> Vec<Value> {
        let tok = self.tokens();
        self.events
            .iter()
            .filter(|e| e.seq >= since)
            .take(limit)
            .map(|e| redact_json(&serde_json::to_value(e).unwrap_or_default(), &tok))
            .collect()
    }

    /// 返回预言机状态摘要 JSON。
    pub fn status_json(&self) -> Value {
        let (replay_len, replay_dropped) = replay::global_stats();
        let (shot_len, shot_bytes, shot_dropped) = shot_ring::global_stats();
        let crash =
            crate::diag::latest_crash_redacted_path().map(|p| redact_text(&p, &self.tokens()));
        json!({
            "ok": true, "events": self.events.len(), "dropped": self.dropped,
            "sim_tick": self.sim_tick, "frame_index": self.frame_index,
            "elapsed_ms": self.elapsed_ms, "clock_mode": self.effective_clock_mode(),
            "replay_frames": replay_len, "replay_dropped": replay_dropped,
            "shot_ring_len": shot_len, "shot_ring_bytes": shot_bytes,
            "shot_ring_dropped": shot_dropped, "latest_crash_path": crash,
        })
    }

    /// 导出当前预言机事件、全局回放与截图突发环为脱敏证据包。
    pub fn write_current_bundle(
        &self,
        session_id: &str,
        mission_id: &str,
        profile: AgentProfile,
        clock_mode: ClockMode,
    ) -> Result<Value, String> {
        let safe = sanitize_id(session_id);
        let dir = mw_telemetry::probe::default_dir()
            .join("bundles")
            .join(&safe);
        let (tok, events, rc, logs) = (
            self.tokens(),
            self.events.iter().cloned().collect::<Vec<_>>(),
            replay::clone_global(),
            wiring::collect_recent_logs(),
        );
        let manifest = shot_ring::with_global(|ring| {
            write_bundle(
                &dir,
                &BundleInput {
                    session_id: &safe,
                    mission_id,
                    profile,
                    clock_mode,
                    replay: Some(&rc),
                    events: &events,
                    logs: &logs,
                    shot_ring: Some(ring),
                    extra_tokens: &tok,
                    limits: BundleLimits::default(),
                },
            )
        })
        .unwrap_or_else(|| Err("截图突发环锁已损坏".into()))?;
        Ok(json!({"ok": true, "bundle_dir": format!("bundles/{safe}"), "manifest": manifest}))
    }
}

static ORACLE: OnceLock<Mutex<OracleHub>> = OnceLock::new();
fn oracle_hub() -> &'static Mutex<OracleHub> {
    ORACLE.get_or_init(|| Mutex::new(OracleHub::default()))
}

/// 初始化全局旁路预言机（幂等）。
pub fn init() {
    let _ = oracle_hub();
}

/// 读取当前记录的只读模拟时钟 `(sim_tick, frame_index, elapsed_ms)`。
pub fn current_clock() -> (u64, u64, u64) {
    oracle_hub()
        .lock()
        .map(|h| (h.sim_tick, h.frame_index, h.elapsed_ms))
        .unwrap_or((0, 0, 0))
}

/// 登记一条需要从预言机输出与证据包中剔除的探针令牌。
pub fn register_probe_token(token: impl Into<String>) {
    if let Ok(mut h) = oracle_hub().lock() {
        h.add_redacted_token(token);
    }
}

/// 直接向全局预言机追加一条异常事件并返回分配序号。
pub fn record_event(mut ev: OracleEvent) -> u64 {
    oracle_hub()
        .lock()
        .map(|mut h| {
            ev.seq = h.next_seq;
            h.next_seq += 1;
            h.push_event(ev);
            h.next_seq - 1
        })
        .unwrap_or(0)
}

/// 返回独立的旁路预言机探针扩展（前缀 `oracle.*`，不含任何游戏操作命令）。
pub fn extension() -> Arc<dyn Extension> {
    init();
    Arc::new(ext::OracleExt)
}
