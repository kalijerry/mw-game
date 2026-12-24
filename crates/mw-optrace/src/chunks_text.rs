//! 把 [`ChunkCapture`] 渲染为统一 `mw-diag/1` 文本。

use crate::chunks::{ChunkCapture, ChunkRecord, ChunkStage};
use crate::text::{ms, utc, Header, Line, Report};

fn format_pos(pos: [i64; 3]) -> String {
    format!("({},{},{})", pos[0], pos[1], pos[2])
}

fn matches_filters(rec: &ChunkRecord, filters: &[(String, String)]) -> bool {
    filters.iter().all(|(k, v)| match k.as_str() {
        "stage" => rec.stage.code() == v,
        "pos" => format_pos(rec.pos) == *v,
        "only" if v == "problem" => rec.is_problem(),
        "only" if v == "missing" => rec.stage != ChunkStage::Shown,
        _ => true,
    })
}

/// 生成包含 `== summary ==` 和 `== chunks ==` 的 `mw-diag/1` 报告。
pub fn report(capture: &ChunkCapture, mut header: Header, filters: &[(String, String)]) -> Report {
    if header.start_utc.is_empty() && capture.start_unix_ms > 0 {
        header.start_utc = utc(capture.start_unix_ms);
    }
    if header.span_us == 0 {
        header.span_us = capture.span_us;
    }
    let mut out = Report::new(header);
    let counts = capture.stage_counts();
    let failed = counts[ChunkStage::Failed.index()];
    let shown = counts[ChunkStage::Shown.index()];
    let total = capture.chunks.len();

    let mut stalled = 0usize;
    let mut worst_stall: Option<(u64, ChunkStage, [i64; 3])> = None;
    for c in &capture.chunks {
        if c.is_stalled() {
            stalled += 1;
            if worst_stall.is_none_or(|(best, _, _)| c.stuck_us > best) {
                worst_stall = Some((c.stuck_us, c.stage, c.pos));
            }
        }
    }

    if total == 0 {
        out.summary(Line::no_data("finding", "no_chunk_records"));
    } else {
        if failed > 0 {
            let sample_reason = capture
                .chunks
                .iter()
                .find(|c| c.stage == ChunkStage::Failed && !c.reason.is_empty())
                .map(|c| c.reason.as_str())
                .unwrap_or("unknown");
            out.summary(
                Line::new("finding")
                    .field("severity", "high")
                    .field("code", "chunk_failed")
                    .field("count", failed)
                    .field("total", total)
                    .field("reason", sample_reason)
                    .field("basis", "measured"),
            );
        }
        if let Some((stuck_us, stage, pos)) = worst_stall {
            out.summary(
                Line::new("finding")
                    .field("severity", "warn")
                    .field("code", "chunk_stalled")
                    .field("count", stalled)
                    .field("stage", stage.code())
                    .field("pos", format_pos(pos))
                    .field("max_stuck", ms(stuck_us))
                    .field("basis", "measured"),
            );
        }
        if failed == 0 && stalled == 0 {
            out.summary(
                Line::new("finding")
                    .field("severity", "info")
                    .field("code", "chunks_ok")
                    .field("shown", shown)
                    .field("total", total)
                    .field("basis", "measured"),
            );
        }
    }

    let t = &capture.traffic;
    out.summary(
        Line::new("stat")
            .field("center", format_pos(capture.center))
            .field("radius_h", capture.radius_h)
            .field("radius_v", capture.radius_v)
            .field("asked", t.asked)
            .field("received", t.received)
            .field("unreadable", t.unreadable)
            .field("rejected", t.rejected)
            .field("busy", t.busy)
            .field("failed", t.failed)
            .field("queued", t.queued)
            .field("flying", t.flying)
            .field("cooling", t.cooling)
            .field("bytes_rx", t.bytes_received)
            .field("slowest", ms(t.slowest_us))
            .field("basis", "measured"),
    );

    let mut rows: Vec<&ChunkRecord> = capture
        .chunks
        .iter()
        .filter(|c| matches_filters(c, filters))
        .collect();
    // 异常和停留最久的排前面，确保截断时最关键的空缺区块先被看到。
    rows.sort_by(|a, b| {
        b.is_problem()
            .cmp(&a.is_problem())
            .then_with(|| (b.stage == ChunkStage::Failed).cmp(&(a.stage == ChunkStage::Failed)))
            .then_with(|| b.stuck_us.cmp(&a.stuck_us))
            .then_with(|| a.pos.cmp(&b.pos))
    });

    for c in rows {
        let mut line = Line::new("chunk")
            .field("pos", format_pos(c.pos))
            .field("stage", c.stage.code())
            .field("stuck", ms(c.stuck_us))
            .field("total", ms(c.total_us))
            .maybe("reason", (!c.reason.is_empty()).then_some(&c.reason))
            .field("basis", "measured");
        if c.is_problem() {
            line = line.important();
        }
        out.push("chunks", line);
    }

    out
}
