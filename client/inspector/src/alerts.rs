//! 自动报警页面的状态、解析、筛选与 `mw-diag/1` 文本导出。

use crate::live::Live;
use crate::state::State;
use crate::theme;
use egui::Color32;
use mw_optrace::text::Header;
use mw_trace_model::alerts::{
    evaluate, render_report, Alert, AlertCode, AlertInput, AlertTarget, Severity, Thresholds,
};

/// 调试器自动报警页面状态。
pub struct Alerts {
    pub items: Vec<Alert>,
    pub filter_code: Option<AlertCode>,
    pub filter_severity: Option<Severity>,
    pub source_label: String,
    pub clip: Live,
}

/// 严重程度对应的「暮锻」色板颜色。
pub fn severity_color(severity: Severity) -> Color32 {
    match severity {
        Severity::Warn => theme::POWER,
        Severity::High => theme::ACCENT,
        Severity::Critical => theme::DANGER,
    }
}

fn parse_pos(raw: &str) -> Option<[i64; 3]> {
    let trimmed = raw.trim().trim_matches(|c| c == '(' || c == ')');
    let mut parts = trimmed.split(',');
    Some([
        parts.next()?.trim().parse().ok()?,
        parts.next()?.trim().parse().ok()?,
        parts.next()?.trim().parse().ok()?,
    ])
}

/// 解析 `mw-diag/1` 中的 `see=` 跳转链接。
pub fn parse_target(see: &str) -> AlertTarget {
    if let Some(rest) = see.strip_prefix("chunk:") {
        if let Some(pos) = parse_pos(rest) {
            return AlertTarget::Chunk { pos };
        }
    }
    if let Some(rest) = see.strip_prefix("frame:") {
        if let Ok(number) = rest.trim().parse::<u64>() {
            return AlertTarget::Frame { number };
        }
    }
    if let Some(rest) = see.strip_prefix("state:") {
        if let Some((ms_part, system)) = rest.split_once("ms:") {
            if let Ok(at_ms) = ms_part.trim().parse::<u64>() {
                return AlertTarget::State {
                    at_ms,
                    system: system.to_owned(),
                };
            }
        }
    }
    if let Some(rest) = see.strip_prefix("ev:") {
        if let Some((ev_s, pred_s)) = rest.split_once(":pred:") {
            if let (Ok(ev), Ok(trace)) = (ev_s.parse::<u64>(), pred_s.parse::<u64>()) {
                return AlertTarget::Op { trace, ev };
            }
        }
        if let Ok(ev) = rest.parse::<u64>() {
            return AlertTarget::Op { trace: 0, ev };
        }
    }
    if let Some(rest) = see.strip_prefix("pred:") {
        if let Ok(trace) = rest.trim().parse::<u64>() {
            return AlertTarget::Op { trace, ev: 0 };
        }
    }
    AlertTarget::Frame { number: 0 }
}

/// 切出 `键=值` 字段，支持带引号的值。
fn parse_kv(line: &str) -> Vec<(&str, String)> {
    let mut out = Vec::new();
    let mut rest = line.trim();
    while !rest.is_empty() {
        let Some((key, after)) = rest.split_once('=') else {
            break;
        };
        let key = key.trim();
        let (val, next) = if let Some(q) = after.strip_prefix('"') {
            let mut buf = String::new();
            let mut chars = q.char_indices();
            let mut end = q.len();
            while let Some((i, ch)) = chars.next() {
                if ch == '\\' {
                    if let Some((_, esc)) = chars.next() {
                        buf.push(esc);
                    }
                } else if ch == '"' {
                    end = i + 1;
                    break;
                } else {
                    buf.push(ch);
                }
            }
            (buf, q[end..].trim_start())
        } else if let Some(idx) = after.find(' ') {
            (after[..idx].to_owned(), after[idx + 1..].trim_start())
        } else {
            (after.to_owned(), "")
        };
        out.push((key, val));
        rest = next;
    }
    out
}

fn parse_leading_number(raw: &str) -> (f64, &'static str) {
    let idx = raw
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(raw.len());
    let num = raw[..idx].parse::<f64>().unwrap_or(0.0);
    let unit = match raw[idx..].trim() {
        "%" => "%",
        "ms" => "ms",
        "次" => "次",
        "条" => "条",
        "格" => "格",
        "系统" => "系统",
        _ => "",
    };
    (num, unit)
}

impl Alerts {
    /// 基于当前已打开的录制（时间线 / 联机操作 / 区块 / 状态比对）纯计算生成报警列表。
    pub fn from_state(state: &State) -> Self {
        let mut input = AlertInput::default();
        let mut sources = Vec::new();
        if !state.time.frames.is_empty() {
            input = input.with_timeline(&state.time);
            sources.push("时间线");
        }
        if let Some(ops) = &state.ops {
            input = input.with_op_capture(&ops.capture);
            sources.push("联机操作");
        }
        if let Some(chunks) = &state.chunks {
            input = input.with_chunks(chunks.capture.clone());
            sources.push("区块");
        }
        if let Some(report) = &state.states {
            input = input.with_states(report.clone());
            sources.push("状态比对");
        }
        let items = evaluate(&input, &Thresholds::default());
        let source_label = if sources.is_empty() {
            "尚未打开任何录制".to_owned()
        } else {
            format!("当前录制（{}）", sources.join(" / "))
        };
        Self {
            items,
            filter_code: None,
            filter_severity: None,
            source_label,
            clip: Live::default(),
        }
    }

    /// 从实时 `mw-diag/1` 文本解析 `== alerts ==` 分节。
    pub fn from_diag_text(raw: &str) -> Self {
        let mut in_alerts = false;
        let mut items = Vec::new();
        for line in raw.lines() {
            let line = line.trim();
            if let Some(name) = line.strip_prefix("== ").and_then(|s| s.strip_suffix(" ==")) {
                in_alerts = name == "alerts";
                continue;
            }
            if !in_alerts {
                continue;
            }
            let Some(rest) = line.strip_prefix("alert ") else {
                continue;
            };
            let mut code = None;
            let mut severity = Severity::Warn;
            let mut value = 0.0;
            let mut threshold = 0.0;
            let mut unit = "";
            let mut detail = String::new();
            let mut cause = String::new();
            let mut see = String::new();
            for (k, v) in parse_kv(rest) {
                match k {
                    "code" => code = AlertCode::from_code(&v),
                    "severity" => severity = Severity::from_code(&v).unwrap_or(severity),
                    "value" => {
                        let (n, u) = parse_leading_number(&v);
                        value = n;
                        unit = u;
                    }
                    "threshold" => threshold = parse_leading_number(&v).0,
                    "detail" => detail = v,
                    "cause" => cause = v,
                    "see" => see = v,
                    _ => {}
                }
            }
            if let Some(code) = code {
                items.push(Alert {
                    code,
                    severity,
                    value,
                    threshold,
                    unit,
                    detail,
                    cause,
                    target: parse_target(&see),
                });
            }
        }
        Self {
            items,
            filter_code: None,
            filter_severity: None,
            source_label: "实时游戏（mw-diag/1）".to_owned(),
            clip: Live::default(),
        }
    }

    /// 过滤后的可见报警。
    pub fn visible(&self) -> impl Iterator<Item = &Alert> {
        self.items.iter().filter(|a| {
            self.filter_code.is_none_or(|c| a.code == c)
                && self.filter_severity.is_none_or(|s| a.severity == s)
        })
    }

    /// 复制当前报警的 `mw-diag/1` 文本。
    pub fn copy(&mut self) {
        let header = Header::default();
        self.clip.update(Ok(render_report(&self.items, header)));
        self.clip.copy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_optrace::chunks::{ChunkCapture, ChunkRecord, ChunkStage};

    #[test]
    fn round_trips_diag_text_and_parses_jump_targets() {
        let mut stalled = ChunkRecord::new([4, -1, 7], ChunkStage::Requested);
        stalled.stuck_us = 3_100_000;
        let input = AlertInput::default().with_chunks(ChunkCapture {
            chunks: vec![stalled],
            ..Default::default()
        });
        let raw = render_report(&evaluate(&input, &Thresholds::default()), Header::default());
        let parsed = Alerts::from_diag_text(&raw);
        assert_eq!(parsed.items.len(), 1);
        assert_eq!(parsed.items[0].code, AlertCode::ChunkTimeout);
        assert_eq!(
            parsed.items[0].target,
            AlertTarget::Chunk { pos: [4, -1, 7] }
        );
        assert_eq!(
            parse_target("ev:88:pred:12"),
            AlertTarget::Op { trace: 12, ev: 88 }
        );
        assert_eq!(parse_target("frame:42"), AlertTarget::Frame { number: 42 });
        assert_eq!(
            parse_target("state:200ms:inventory"),
            AlertTarget::State {
                at_ms: 200,
                system: "inventory".into()
            }
        );
    }
}
