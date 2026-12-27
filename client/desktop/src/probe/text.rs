//! 当前状况的一份文本（`mw-diag/1`），主要给 AI 读：调试器“复制给 AI”和探针命令 `diag` 用。
//!
//! 格式、截断和脱敏在 `mw_optrace::text`；这里只造帧、分段和数值的记录，
//! 有联机操作记录时连同它的 `ops` 分节一起写。不带日志。

use mw_net::optrace::text::{percent, utc, Header, Limits, Line, Redactor, Report};
use mw_net::optrace::{self, Capture, OpLog, Query};
use mw_telemetry::{analyze, probe::handle_with, Frame, Telemetry};
use serde_json::json;
use std::sync::{Arc, Mutex, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

/// 看最近这么多帧。
const FRAMES: usize = 600;
/// 分段和数值各最多列这么多行。
const ROWS: usize = 40;

/// 当前这一局的操作记录。
static OPS: Mutex<Weak<OpLog>> = Mutex::new(Weak::new());
/// 当前这一局的区块流水线记录。
static CHUNKS: Mutex<Weak<mw_net::ChunkDiag>> = Mutex::new(Weak::new());

/// 换了一局时登记它的区块流水线记录并开启采集。
pub fn attach_chunks(diag: Option<&Arc<mw_net::ChunkDiag>>) {
    let Ok(mut held) = CHUNKS.lock() else {
        return;
    };
    let next = diag.map_or_else(Weak::new, Arc::downgrade);
    if !Weak::ptr_eq(&held, &next) {
        if let Some(old) = held.upgrade() {
            old.set_enabled(false);
        }
        if let Some(d) = diag {
            d.set_enabled(true);
        }
        *held = next;
    }
}

pub(super) fn chunk_diag() -> Option<Arc<mw_net::ChunkDiag>> {
    CHUNKS.lock().ok()?.upgrade()
}

/// 换了一局时登记它的操作记录；返回是不是换了。
pub fn attach_ops(ops: Option<&Arc<OpLog>>) -> bool {
    let Ok(mut held) = OPS.lock() else {
        return false;
    };
    let next = ops.map_or_else(Weak::new, Arc::downgrade);
    let changed = !Weak::ptr_eq(&held, &next);
    *held = next;
    changed
}

/// 当前这一局的操作记录，没连着世界时没有。
pub fn ops_log() -> Option<Arc<OpLog>> {
    OPS.lock().ok()?.upgrade()
}

fn ms(value: f64) -> String {
    format!("{value:.2}ms")
}

/// 区块收发计数记进量表，读不出的原文记进会话信息。
pub fn chunk_gauges(hub: &Telemetry, s: &mw_net::ChunkStats) {
    for (name, n) in [
        ("chunks.asked", s.asked),
        ("chunks.received", s.received),
        ("chunks.unreadable", s.unreadable),
        ("chunks.rejected", s.rejected),
        ("chunks.busy", s.busy),
        ("chunks.failed", s.failed),
        ("chunks.queued", s.queued),
        ("chunks.flying", s.flying),
        ("chunks.cooling", s.cooling),
    ] {
        hub.gauge(name, n as f64);
    }
    if let Some(secs) = s.since_entry {
        hub.gauge("chunks.since_entry_s", secs);
    }
    hub.set_extra(REASON, s.unreadable_reason.as_deref().unwrap_or_default());
}

const REASON: &str = "chunk_unreadable";

/// 写出当前这份记录。
pub fn write(hub: &Telemetry) -> String {
    let system = hub.system();
    let extra = |key: &str| {
        let found = system.extra.iter().find(|(k, _)| k == key);
        found.map_or("", |(_, v)| v.as_str())
    };
    let frames = hub.recent_frames(FRAMES);
    let span_us: u64 = frames.iter().map(|f| f.dt_us).sum();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let header = Header {
        build: extra("version").to_owned(),
        os: system.os.clone(),
        gpu: system
            .gpu
            .as_ref()
            .map_or_else(String::new, |g| g.name.clone()),
        remote: extra("mode") == "remote",
        start_utc: utc(now.saturating_sub(span_us / 1000)),
        span_us,
    };
    let ops = ops_log();
    let capture = ops.map(|log| Capture {
        start_unix_ms: log.start_unix_ms(),
        events: log.events(),
        server: log.server_records(),
    });
    let mut report = match capture.filter(|c| !c.events.is_empty()) {
        Some(c) => optrace::report(&c, header, &Query::default()),
        None => {
            let mut report = Report::new(header);
            report.push("ops", Line::no_data("op", "还没有记到操作"));
            report
        }
    };
    if frames.is_empty() {
        report.summary(Line::no_data("finding", "还没有记到帧"));
    } else {
        add_frames(hub, &frames, &mut report);
    }
    let reason = extra(REASON);
    if !reason.is_empty() {
        report.push("values", Line::new("chunk_error").field("text", reason));
    }
    if let Some(diag) = chunk_diag() {
        let cap = diag.snapshot_current();
        if !cap.chunks.is_empty() || cap.traffic != Default::default() {
            append_chunks(&cap, &mut report);
        }
    }
    super::inspect::append_diag(&mut report);
    super::alerts::append_diag(hub, &mut report);
    report.render(&Limits::default(), &Redactor::local(Vec::new()))
}

const MAX_CHUNK_ROWS: usize = 64;
const MAX_IMPORTANT_CHUNKS: usize = 24;
const MAX_IMPORTANT_HOTSPOTS: usize = 8;

fn append_chunks(cap: &mw_net::optrace::chunks::ChunkCapture, report: &mut Report) {
    use mw_net::optrace::chunks::{ChunkRecord, ChunkStage};
    let traffic = cap.traffic;
    let tracked = cap.chunks.len();
    let shown = cap
        .chunks
        .iter()
        .filter(|c| c.stage == ChunkStage::Shown)
        .count();
    report.summary(
        Line::new("stat")
            .field(
                "center",
                format!("({},{},{})", cap.center[0], cap.center[1], cap.center[2]),
            )
            .field("radius_h", cap.radius_h)
            .field("radius_v", cap.radius_v)
            .field("tracked", tracked)
            .field("shown", shown)
            .field("asked", traffic.asked)
            .field("received", traffic.received)
            .field("unreadable", traffic.unreadable)
            .field("rejected", traffic.rejected)
            .field("busy", traffic.busy)
            .field("failed", traffic.failed)
            .field("queued", traffic.queued)
            .field("flying", traffic.flying)
            .field("cooling", traffic.cooling)
            .field("bytes_received", traffic.bytes_received)
            .field("slowest_us", traffic.slowest_us)
            .field("basis", "measured"),
    );
    if tracked == 0 {
        report.push("chunks", Line::no_data("chunk", "还没有区块阶段记录"));
        return;
    }
    let mut active: Vec<&ChunkRecord> = cap
        .chunks
        .iter()
        .filter(|c| c.stage != ChunkStage::Shown)
        .collect();
    if active.is_empty() {
        report.push(
            "chunks",
            Line::new("chunks_ok")
                .field("shown", shown)
                .field("total", tracked)
                .field("basis", "measured"),
        );
        return;
    }
    active.sort_by(|a, b| {
        (b.stage == ChunkStage::Failed)
            .cmp(&(a.stage == ChunkStage::Failed))
            .then_with(|| b.is_stalled().cmp(&a.is_stalled()))
            .then_with(|| b.stuck_us.cmp(&a.stuck_us))
            .then_with(|| a.pos.cmp(&b.pos))
    });
    let mut important_used = 0usize;
    for c in active.into_iter().take(MAX_CHUNK_ROWS) {
        let mut line = Line::new("chunk")
            .field("pos", format!("({},{},{})", c.pos[0], c.pos[1], c.pos[2]))
            .field("stage", c.stage.code())
            .field("stuck", format!("{:.2}ms", c.stuck_us as f64 / 1000.0))
            .field("total", format!("{:.2}ms", c.total_us as f64 / 1000.0))
            .maybe("reason", (!c.reason.is_empty()).then_some(&c.reason))
            .field("basis", "measured");
        if (c.stage == ChunkStage::Failed || c.is_stalled())
            && important_used < MAX_IMPORTANT_CHUNKS
        {
            line = line.important();
            important_used += 1;
        }
        report.push("chunks", line);
    }
}

fn add_frames(hub: &Telemetry, frames: &[Frame], report: &mut Report) {
    let s = hub.stats(FRAMES);
    let slow = s.p99_ms > 33.4;
    // 帧数再好，世界里一个区块都没有也是坏的：排在帧数结论前面。
    if hub.gauge_value("world.chunks_loaded") == Some(0.0) {
        report.summary(
            Line::new("finding")
                .field("severity", "critical")
                .field("code", "no_chunks_loaded")
                .field("basis", "measured"),
        );
    }
    report.summary(
        Line::new("finding")
            .field("severity", if slow { "high" } else { "info" })
            .field("code", if slow { "slow_frames" } else { "frames_ok" })
            .field("p99", ms(s.p99_ms))
            .field("basis", "measured"),
    );
    report.push(
        "frames",
        Line::new("frames")
            .field("count", s.count)
            .field("fps", format!("{:.1}", s.fps))
            .field("low1_fps", format!("{:.1}", s.low1_fps))
            .field("p50", ms(s.p50_ms))
            .field("p99", ms(s.p99_ms))
            .field("max", ms(s.max_ms))
            .field("basis", "measured")
            .important(),
    );
    for (idx, r) in analyze::breakdown_rows(frames)
        .iter()
        .take(ROWS)
        .enumerate()
    {
        let mut line = Line::new("span")
            .field("name", r.name)
            .field("avg", ms(r.avg_ms))
            .field("max", ms(r.max_ms))
            .field("share", percent(r.share))
            .field("basis", "measured");
        if idx < MAX_IMPORTANT_HOTSPOTS {
            line = line.important();
        }
        report.push("hotspots", line);
    }
    let counters = handle_with(hub, &json!({"cmd": "counters"}), None);
    let gauges = counters["gauges"].as_object().into_iter().flatten();
    for (name, value) in gauges.take(ROWS) {
        report.push(
            "values",
            Line::new("value")
                .field("name", name)
                .field("now", format!("{:.3}", value.as_f64().unwrap_or_default())),
        );
    }
}

#[cfg(test)]
mod tests;
