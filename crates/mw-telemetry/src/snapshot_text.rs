//! 当前状况的一份文本（`mw-diag/1`），主要给 AI 读：调试器“复制给 AI”和探针命令 `diag` 用。
//!
//! 一行一条记录，`记录类型 键=值`，数值带单位。格式约定见总单 #3843。
//! 这里只写帧、分段和数值；不带日志、地址和路径，所以不需要另做脱敏。

use crate::{analyze, Telemetry};
use std::fmt::Write;
use std::time::{SystemTime, UNIX_EPOCH};

/// 看最近这么多帧。
const FRAMES: usize = 600;
/// 分段和数值各最多列这么多行，整份保持在 200 行、16 KiB 以内。
const ROWS: usize = 40;

/// 写出当前这份记录。
pub fn write(hub: &Telemetry) -> String {
    let system = hub.system();
    let extra = |key: &str| {
        let found = system.extra.iter().find(|(k, _)| k == key);
        found.map_or("unknown", |(_, v)| v.as_str())
    };
    let frames = hub.recent_frames(FRAMES);
    let span_ms: u64 = frames.iter().map(|f| f.dt_us).sum::<u64>() / 1000;
    let start = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs().saturating_sub(span_ms / 1000));
    let gpu = system.gpu.as_ref().map_or("unknown", |g| g.name.as_str());
    let mut out = String::new();
    // 写进字符串不会失败。
    let _ = writeln!(
        out,
        "mw-diag/1 build=\"{}\" os={} gpu=\"{gpu}\" mode={} start_utc={} span={}",
        extra("version"),
        system.os,
        extra("mode"),
        utc(start),
        seconds(span_ms),
    );
    let s = hub.stats(FRAMES);
    let _ = writeln!(out, "== summary ==");
    if frames.is_empty() {
        let _ = writeln!(out, "no_data reason=\"还没有记到帧\"");
        return out;
    }
    let slow = s.p99_ms > 33.4;
    let _ = writeln!(
        out,
        "finding severity={} code={} p99={:.2}ms basis=measured",
        if slow { "high" } else { "info" },
        if slow { "slow_frames" } else { "none" },
        s.p99_ms,
    );
    let _ = writeln!(out, "== frames ==");
    let _ = writeln!(
        out,
        "frames count={} fps={:.1} low1_fps={:.1} p50={:.2}ms p99={:.2}ms max={:.2}ms basis=measured",
        s.count, s.fps, s.low1_fps, s.p50_ms, s.p99_ms, s.max_ms
    );
    let _ = writeln!(out, "== hotspots ==");
    for r in analyze::breakdown_rows(&frames).iter().take(ROWS) {
        let _ = writeln!(
            out,
            "span name={} avg={:.3}ms max={:.3}ms share={:.1}% basis=measured",
            r.name,
            r.avg_ms,
            r.max_ms,
            r.share * 100.
        );
    }
    let _ = writeln!(out, "== values ==");
    for (name, value) in hub.lock().gauges.iter().take(ROWS) {
        let _ = writeln!(out, "value name={name} now={value:.3}");
    }
    let _ = writeln!(out, "== ops ==");
    let _ = writeln!(out, "no_data reason=\"操作追踪还没有接入\"");
    out
}

fn seconds(ms: u64) -> String {
    format!("{}.{:03}s", ms / 1000, ms % 1000)
}

/// Unix 秒换成 `2026-12-23T23:00:00Z`。
fn utc(secs: u64) -> String {
    let (day, rest) = (secs / 86_400, secs % 86_400);
    // 按 400 年周期从公元 0 年 3 月 1 日起算的历法换算。
    let z = day + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    let y = yoe + era * 400 + u64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_leads_with_a_versioned_header_and_says_when_there_is_no_data() {
        let hub = Telemetry::new(16, 16);
        hub.set_extra("version", "0.1.0 dev");
        let empty = write(&hub);
        assert!(
            empty.starts_with("mw-diag/1 build=\"0.1.0 dev\" "),
            "{empty}"
        );
        assert!(empty.contains("no_data"), "{empty}");
        // 第一次只是起点。
        hub.frame();
        hub.add_span("update", 2_000);
        hub.frame();
        let full = write(&hub);
        assert!(full.contains("span name=update avg=2.000ms"), "{full}");
        assert!(full.lines().count() <= 200 && full.len() <= 16 * 1024);
    }

    #[test]
    fn unix_seconds_become_calendar_time() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(951_827_696), "2000-02-29T12:34:56Z");
    }
}
