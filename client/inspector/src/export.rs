//! `--text`：把一份录制写成 `mw-diag/1` 文本，主要给 AI 读。

use mw_optrace::text::{secs, Header, Limits, Line, Redactor, Report};
use mw_trace_model::Timeline;

/// 最多列这么多个最慢的帧和位置。
const ROWS: usize = 20;

fn ms(ns: u64) -> String {
    format!("{:.3}ms", ns as f64 / 1e6)
}

pub fn trace(time: &Timeline) -> String {
    let meta = |key: &str| {
        let found = time.meta.iter().find(|(k, _)| k == key);
        found.map_or_else(String::new, |(_, v)| v.clone())
    };
    let mut report = Report::new(Header {
        build: meta("版本"),
        span_us: time.end.saturating_sub(time.start) / 1000,
        ..Header::default()
    });
    if time.frames.is_empty() {
        report.summary(Line::no_data("finding", "这份录制里没有帧"));
    }
    for i in time.slowest(ROWS) {
        let f = &time.frames[i];
        report.push(
            "frames",
            Line::new("frame")
                .field("number", f.number)
                .field("t", secs(f.start.saturating_sub(time.start) / 1000))
                .field("dt", ms(f.end.saturating_sub(f.start)))
                .field("idle", ms(f.idle))
                .field("basis", "measured"),
        );
    }
    let mut sites = time.stats(time.start..time.end);
    sites.sort_by_key(|s| std::cmp::Reverse(s.own));
    for s in sites.iter().take(ROWS) {
        report.push(
            "hotspots",
            Line::new("span")
                .field("name", time.name(s.site))
                .field("count", s.count)
                .field("own", ms(s.own))
                .field("total", ms(s.total))
                .field("max", ms(s.max))
                .field("basis", "measured"),
        );
    }
    report.render(&Limits::default(), &Redactor::local(Vec::new()))
}
