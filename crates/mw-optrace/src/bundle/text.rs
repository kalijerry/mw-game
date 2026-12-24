//! 把 [`SnapshotBundle`] 渲染为统一 `mw-diag/1` 文本报告。

use super::{is_chat_log, is_sensitive_key, sanitize_text, SnapshotBundle};
use crate::text::{kib, secs, utc, Header, Line, Redactor, Report};
use crate::{chunks, decode as decode_ops, Query};

/// 生成现场快照包的 `mw-diag/1` 报告；同时合并内嵌操作记录和区块诊断。
pub fn report(
    bundle: &SnapshotBundle,
    mut header: Header,
    query: &Query,
    redactor: &Redactor,
) -> Report {
    if header.build.is_empty() {
        header.build = sanitize_text(redactor, &bundle.meta.build);
    }
    if header.os.is_empty() {
        header.os = sanitize_text(redactor, &bundle.meta.os);
    }
    if header.gpu.is_empty() {
        header.gpu = sanitize_text(redactor, &bundle.meta.gpu);
    }
    header.remote = bundle.meta.remote;
    if header.start_utc.is_empty() && bundle.meta.start_unix_ms > 0 {
        header.start_utc = utc(bundle.meta.start_unix_ms);
    }
    if header.span_us == 0 {
        header.span_us = bundle.meta.span_us;
    }

    let mut out = Report::new(header.clone());
    out.summary(
        Line::new("bundle")
            .field("redacted", bundle.redacted)
            .field("keys", bundle.keys.len())
            .field("messages", bundle.messages.len())
            .field("logs", bundle.logs.len())
            .field("settings", bundle.settings.len())
            .field("trace", kib(bundle.trace_bytes.len() as u64))
            .field("ops", kib(bundle.ops_bytes.len() as u64))
            .field("chunks", kib(bundle.chunks_bytes.len() as u64))
            .field("save_slice", bundle.save_slice.is_some())
            .field("mem_dump", bundle.mem_dump.is_some())
            .field("basis", "measured"),
    );

    if !bundle.ops_bytes.is_empty() {
        match decode_ops(&bundle.ops_bytes) {
            Ok(cap) => append_ops_summary(&cap, &mut out, query),
            Err(_) => {
                out.summary(Line::no_data("ops", "embedded_ops_corrupt").important());
            }
        }
    }

    if !bundle.chunks_bytes.is_empty() {
        match chunks::decode(&bundle.chunks_bytes) {
            Ok(cap) => {
                let counts = cap.stage_counts();
                let failed = counts[chunks::ChunkStage::Failed.index()];
                out.summary(
                    Line::new("chunks")
                        .field("total", cap.chunks.len())
                        .field("failed", failed)
                        .field("basis", "measured"),
                );
                for c in cap.chunks.iter().filter(|c| c.is_problem()).take(16) {
                    out.push(
                        "chunks",
                        Line::new("chunk")
                            .field("pos", format!("({},{},{})", c.pos[0], c.pos[1], c.pos[2]))
                            .field("stage", c.stage.code())
                            .maybe(
                                "reason",
                                (!c.reason.is_empty()).then(|| sanitize_text(redactor, &c.reason)),
                            )
                            .field("basis", "measured")
                            .important(),
                    );
                }
            }
            Err(_) => {
                out.summary(Line::no_data("chunks", "embedded_chunks_corrupt").important());
            }
        }
    }

    for (k, v) in &bundle.settings {
        if is_sensitive_key(k) {
            continue;
        }
        out.push(
            "settings",
            Line::new("setting")
                .field("key", sanitize_text(redactor, k))
                .field("val", sanitize_text(redactor, v)),
        );
    }

    for k in &bundle.keys {
        out.push(
            "keys",
            Line::new("key")
                .field("t", secs(k.t_us))
                .field("key", sanitize_text(redactor, &k.key))
                .field("edge", if k.down { "down" } else { "up" })
                .maybe("repeat", k.repeat.then_some(true)),
        );
    }

    for m in &bundle.messages {
        let mut line = Line::new("msg")
            .field("t", secs(m.t_us))
            .field("dir", m.dir.as_str())
            .field("kind", sanitize_text(redactor, &m.kind))
            .field("bytes", m.bytes)
            .field("ok", m.ok);
        if !m.ok {
            line = line.important();
        }
        out.push("net_headers", line);
    }

    for l in &bundle.logs {
        let msg = if is_chat_log(&l.target, &l.message) {
            "<chat_redacted>".to_owned()
        } else {
            sanitize_text(redactor, &l.message)
        };
        let mut line = Line::new("log")
            .field("t", secs(l.t_us))
            .field("level", sanitize_text(redactor, &l.level))
            .field("target", sanitize_text(redactor, &l.target))
            .field("msg", msg);
        if l.level.eq_ignore_ascii_case("error") || l.level.eq_ignore_ascii_case("warn") {
            line = line.important();
        }
        out.push("logs", line);
    }

    if let Some(save) = &bundle.save_slice {
        out.push(
            "attachments",
            Line::new("attachment")
                .field("kind", "save_slice")
                .field("size", kib(save.len() as u64)),
        );
    }
    if let Some(mem) = &bundle.mem_dump {
        out.push(
            "attachments",
            Line::new("attachment")
                .field("kind", "mem_dump")
                .field("size", kib(mem.len() as u64)),
        );
    }
    out
}

fn append_ops_summary(cap: &crate::Capture, out: &mut Report, query: &Query) {
    let ops = crate::summarize(&cap.events);
    let mut refused = 0usize;
    for o in &ops {
        let at = o.press.or(o.queued).or(o.sent).or(o.reply).unwrap_or(0);
        if query.from_us.is_some_and(|f| at < f) || query.to_us.is_some_and(|t| at > t) {
            continue;
        }
        let result = match o.outcome {
            crate::Outcome::None => "pending",
            crate::Outcome::Applied => "applied",
            crate::Outcome::NotExecuted => {
                refused += 1;
                "refused"
            }
            crate::Outcome::NotSent => "not_sent",
            crate::Outcome::Unknown => "unknown",
            crate::Outcome::Superseded => "superseded",
        };
        let mut line = Line::new("op")
            .field("t", secs(at))
            .field("pred", o.trace)
            .maybe("op", (o.op != 0).then_some(o.op))
            .field("cmd", crate::action_name(o.action))
            .field("result", result);
        if !query.filters.is_empty() && query.filters.iter().any(|(k, v)| line.get(k) != Some(v)) {
            continue;
        }
        if matches!(
            o.outcome,
            crate::Outcome::NotExecuted | crate::Outcome::NotSent | crate::Outcome::Unknown
        ) {
            line = line.important();
        }
        out.push("ops", line);
    }
    out.summary(
        Line::new("ops_stat")
            .field("total", ops.len())
            .field("refused", refused)
            .field("basis", "measured"),
    );
}
