//! 零外部依赖的批跑结果 JSON 序列化（保留 64 位 [`Coord`] 与种子精度）。

use super::{AttemptOutcome, BatchSummary, SeedResult, StageMetric};
use mw_world::Coord;
use std::fmt::Write;

pub use super::json_parse::seed_from_json;

fn push_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_f64(out: &mut String, v: f64) {
    if v.is_finite() {
        let _ = write!(out, "{v:.3}");
    } else {
        out.push_str("0.0");
    }
}

fn push_opt_str(out: &mut String, v: Option<&str>) {
    match v {
        Some(s) => push_str(out, s),
        None => out.push_str("null"),
    }
}

fn push_opt_pos(out: &mut String, pos: Option<[Coord; 3]>) {
    match pos {
        Some([x, y, z]) => {
            let _ = write!(out, "[{x},{y},{z}]");
        }
        None => out.push_str("null"),
    }
}

fn write_stage(out: &mut String, st: &StageMetric) {
    out.push_str("{\"era\":");
    push_str(out, &st.era);
    out.push_str(",\"name\":");
    push_str(out, &st.name);
    out.push_str(",\"game_secs\":");
    push_f64(out, st.game_secs);
    out.push_str(",\"wall_secs\":");
    push_f64(out, st.wall_secs);
    let _ = write!(out, ",\"done\":{},\"stuck\":", st.done);
    push_opt_str(out, st.stuck.as_deref());
    out.push_str(",\"stuck_pos\":");
    push_opt_pos(out, st.stuck_pos);
    let _ = write!(out, ",\"deaths\":{},\"pulled\":{}}}", st.deaths, st.pulled);
}

fn write_attempt(out: &mut String, att: &AttemptOutcome) {
    let _ = write!(
        out,
        "{{\"attempt\":{},\"passed\":{},\"game_secs\":",
        att.attempt, att.passed
    );
    push_f64(out, att.game_secs);
    out.push_str(",\"wall_secs\":");
    push_f64(out, att.wall_secs);
    out.push_str(",\"stuck_stage\":");
    push_opt_str(out, att.stuck_stage.as_deref());
    out.push_str(",\"stuck_reason\":");
    push_opt_str(out, att.stuck_reason.as_deref());
    out.push_str(",\"stuck_pos\":");
    push_opt_pos(out, att.stuck_pos);
    out.push_str(",\"stages\":[");
    for (i, st) in att.stages.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_stage(out, st);
    }
    out.push_str("]}");
}

fn write_seed(out: &mut String, sr: &SeedResult) {
    let _ = write!(out, "{{\"seed\":{},\"target\":", sr.seed);
    push_str(out, &sr.target);
    let _ = write!(
        out,
        ",\"know_all\":{},\"passed\":{},\"first_try_passed\":{},\"attempts\":[",
        sr.know_all, sr.passed, sr.first_try_passed
    );
    for (i, att) in sr.attempts.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_attempt(out, att);
    }
    out.push_str("]}");
}

/// 将单种子结果编码为紧凑 JSON 文本。
pub fn seed_to_json(sr: &SeedResult) -> String {
    let mut out = String::new();
    write_seed(&mut out, sr);
    out.push('\n');
    out
}

/// 将多种子汇总报告编码为 JSON 文本。
pub fn summary_to_json(sum: &BatchSummary) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "{{\"total_seeds\":{},\"passed_seeds\":{},\"first_try_passed_seeds\":{},\"pass_rate\":",
        sum.total_seeds, sum.passed_seeds, sum.first_try_passed_seeds
    );
    push_f64(&mut out, sum.pass_rate);
    out.push_str(",\"first_try_rate\":");
    push_f64(&mut out, sum.first_try_rate);
    out.push_str(",\"gate\":{\"min_pass_rate\":");
    push_f64(&mut out, sum.gate.min_pass_rate);
    out.push_str(",\"min_first_try_rate\":");
    push_f64(&mut out, sum.gate.min_first_try_rate);
    let _ = write!(out, "}},\"gate_passed\":{},\"seeds\":[", sum.gate_passed);
    for (i, sr) in sum.seeds.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_seed(&mut out, sr);
    }
    out.push_str("],\"stages\":[");
    for (i, d) in sum.stages.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"era\":");
        push_str(&mut out, &d.era);
        out.push_str(",\"name\":");
        push_str(&mut out, &d.name);
        let _ = write!(out, ",\"samples\":{},\"game_p50\":", d.samples);
        push_f64(&mut out, d.game_p50);
        out.push_str(",\"game_p99\":");
        push_f64(&mut out, d.game_p99);
        out.push_str(",\"game_max\":");
        push_f64(&mut out, d.game_max);
        out.push_str(",\"wall_p50\":");
        push_f64(&mut out, d.wall_p50);
        out.push_str(",\"wall_p99\":");
        push_f64(&mut out, d.wall_p99);
        out.push_str(",\"wall_max\":");
        push_f64(&mut out, d.wall_max);
        out.push('}');
    }
    out.push_str("],\"stuck_by_stage\":{");
    for (i, (k, v)) in sum.stuck_by_stage.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_str(&mut out, k);
        let _ = write!(out, ":{v}");
    }
    out.push_str("},\"stuck_points\":[");
    for (i, p) in sum.stuck_points.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"seed\":{},\"attempt\":{},\"stage\":",
            p.seed, p.attempt
        );
        push_str(&mut out, &p.stage);
        out.push_str(",\"reason\":");
        push_str(&mut out, &p.reason);
        out.push_str(",\"pos\":");
        push_opt_pos(&mut out, p.pos);
        out.push('}');
    }
    out.push_str("]}\n");
    out
}
