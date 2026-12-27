//! 旁路性能与日志监听器：订阅 `mw-telemetry` 卡顿帧、错误日志与最新崩溃报告路径。

use mw_playtest::{AnomalyKind, OracleEvent, Severity};
use mw_telemetry::analyze::{default_threshold_us, hitches};
use mw_telemetry::crash::redact_user_paths;
use mw_telemetry::{Level, Telemetry};
use serde_json::json;

/// 增量轮询 `mw-telemetry` 遥测中枢与崩溃目录的状态机。
#[derive(Default)]
pub struct PerfMonitor {
    last_hitch_frame: u64,
    last_log_seq: u64,
    last_crash_path: Option<String>,
    /// 可选固定卡顿阈值（微秒）；为 `None` 时复用 `mw-telemetry` 默认动态阈值。
    pub hitch_threshold_us: Option<u64>,
}

impl PerfMonitor {
    /// 创建默认性能与日志监听器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 轮询一次遥测中枢与可选崩溃报告路径，仅上报新增的卡顿、错误日志与崩溃。
    pub fn poll(
        &mut self,
        hub: &Telemetry,
        sim_tick: u64,
        latest_crash_path: Option<String>,
        next_seq: &mut impl FnMut() -> u64,
    ) -> Vec<OracleEvent> {
        let mut out = Vec::new();
        self.poll_hitches(hub, sim_tick, next_seq, &mut out);
        self.poll_error_logs(hub, sim_tick, next_seq, &mut out);
        self.poll_crash(sim_tick, latest_crash_path, next_seq, &mut out);
        out
    }

    fn poll_hitches(
        &mut self,
        hub: &Telemetry,
        sim_tick: u64,
        next_seq: &mut impl FnMut() -> u64,
        out: &mut Vec<OracleEvent>,
    ) {
        let frames = hub.recent_frames(240);
        if frames.is_empty() {
            return;
        }
        let thr_us = self
            .hitch_threshold_us
            .unwrap_or_else(|| default_threshold_us(&frames));
        let fresh: Vec<_> = frames
            .iter()
            .filter(|f| f.index > self.last_hitch_frame)
            .cloned()
            .collect();
        if let Some(max_idx) = frames.last().map(|f| f.index) {
            self.last_hitch_frame = self.last_hitch_frame.max(max_idx);
        }
        for h in hitches(&fresh, thr_us) {
            let frame_index = h.get("frame").and_then(|v| v.as_u64()).unwrap_or(0);
            let busy_ms = h.get("busy_ms").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let thr_ms = thr_us as f64 / 1000.0;
            let severity = if busy_ms >= thr_ms * 3.0 {
                Severity::Major
            } else {
                Severity::Minor
            };
            out.push(OracleEvent {
                seq: next_seq(),
                sim_tick,
                frame_index,
                kind: AnomalyKind::FrameHitch,
                severity,
                summary: format!(
                    "第 {frame_index} 帧卡顿 {busy_ms:.1} 毫秒（阈值 {thr_ms:.1} 毫秒）"
                ),
                detail: Some(h),
                location: None,
            });
        }
    }

    fn poll_error_logs(
        &mut self,
        hub: &Telemetry,
        sim_tick: u64,
        next_seq: &mut impl FnMut() -> u64,
        out: &mut Vec<OracleEvent>,
    ) {
        let logs = hub.recent_logs(256);
        for entry in logs {
            if entry.seq <= self.last_log_seq {
                continue;
            }
            self.last_log_seq = entry.seq;
            if entry.level < Level::Error {
                continue;
            }
            let target = redact_user_paths(&entry.target);
            let message = redact_user_paths(&entry.message);
            out.push(OracleEvent {
                seq: next_seq(),
                sim_tick,
                frame_index: self.last_hitch_frame,
                kind: AnomalyKind::ErrorLog,
                severity: Severity::Major,
                summary: format!("错误日志 [{target}]：{message}"),
                detail: Some(json!({
                    "log_seq": entry.seq,
                    "t_ms": entry.t_ms,
                    "level": entry.level.name(),
                    "target": target,
                    "message": message,
                })),
                location: None,
            });
        }
    }

    fn poll_crash(
        &mut self,
        sim_tick: u64,
        latest_crash_path: Option<String>,
        next_seq: &mut impl FnMut() -> u64,
        out: &mut Vec<OracleEvent>,
    ) {
        let Some(raw) = latest_crash_path else {
            return;
        };
        let redacted = redact_user_paths(&raw);
        if self.last_crash_path.as_deref() == Some(redacted.as_str()) {
            return;
        }
        self.last_crash_path = Some(redacted.clone());
        out.push(OracleEvent {
            seq: next_seq(),
            sim_tick,
            frame_index: self.last_hitch_frame,
            kind: AnomalyKind::Crash,
            severity: Severity::Blocker,
            summary: format!("发现新的崩溃报告：{redacted}"),
            detail: Some(json!({
                "crash_path": redacted,
            })),
            location: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_new_hitches_redacted_error_logs_and_crash_once() {
        let hub = Telemetry::new(64, 64);
        for _ in 0..20 {
            hub.record_frame(8_000, &[("render", 4_000)]);
        }
        hub.record_frame(95_000, &[("stream", 80_000)]);
        hub.log(Level::Info, "net", "connected");
        hub.log(Level::Error, "fs", "failed at /Users/alice/saves/w1");

        let mut mon = PerfMonitor::new();
        mon.hitch_threshold_us = Some(25_000);
        let mut seq = 0u64;
        let mut next = || {
            seq += 1;
            seq
        };
        let crash = Some("/home/alice/mw/crashes/crash-42.txt".to_string());
        let evs = mon.poll(&hub, 100, crash.clone(), &mut next);
        assert_eq!(evs.len(), 3);
        assert_eq!(evs[0].kind, AnomalyKind::FrameHitch);
        assert_eq!(evs[1].kind, AnomalyKind::ErrorLog);
        assert!(!evs[1].summary.contains("/Users/alice"));
        assert!(evs[1].summary.contains("<HOME>"));
        assert_eq!(evs[2].kind, AnomalyKind::Crash);
        assert!(!evs[2].summary.contains("/home/alice"));
        assert!(evs[2].summary.contains("<HOME>"));

        // 再次轮询无新增时不重复告警。
        assert!(mon.poll(&hub, 101, crash, &mut next).is_empty());
    }
}
