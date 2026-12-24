//! `--text`：把一份录制写成 `mw-diag/1` 文本，主要给 AI 读。

use mw_trace_model::Timeline;
use std::fmt::Write;

/// 最多列这么多个最慢的帧和位置。
const ROWS: usize = 20;

pub fn trace(time: &Timeline) -> String {
    let mut out = String::from("mw-diag/1");
    for (key, value) in &time.meta {
        let _ = write!(out, " {key}=\"{value}\"");
    }
    let span = time.end.saturating_sub(time.start);
    let _ = writeln!(out, " span={:.3}s", span as f64 / 1e9);
    if time.frames.is_empty() {
        out.push_str("== summary ==\nno_data reason=\"这份录制里没有帧\"\n");
        return out;
    }
    out.push_str("== frames ==\n");
    for i in time.slowest(ROWS) {
        let f = &time.frames[i];
        let _ = writeln!(
            out,
            "frame number={} t={:.3}s dt={:.2}ms idle={:.2}ms basis=measured",
            f.number,
            f.start.saturating_sub(time.start) as f64 / 1e9,
            f.end.saturating_sub(f.start) as f64 / 1e6,
            f.idle as f64 / 1e6,
        );
    }
    out.push_str("== hotspots ==\n");
    let mut sites = time.stats(time.start..time.end);
    sites.sort_by_key(|s| std::cmp::Reverse(s.own));
    for s in sites.iter().take(ROWS) {
        let _ = writeln!(
            out,
            "span name=\"{}\" count={} own={:.3}ms total={:.3}ms max={:.3}ms basis=measured",
            time.name(s.site),
            s.count,
            s.own as f64 / 1e6,
            s.total as f64 / 1e6,
            s.max as f64 / 1e6,
        );
    }
    out
}
