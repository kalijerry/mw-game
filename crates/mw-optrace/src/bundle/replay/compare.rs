//! 重放结果与原记录的逐步比对：定位第一处分歧的步骤、字段、期望值与实际值。

use super::ReplayStep;
use crate::{action_name, Reject, ServerOp, RULES};

/// 重放范围声明：本单只重放服务端命令与状态，不承诺画面逐帧一致。
pub const SCOPE_NOTE: &str =
    "仅覆盖服务端命令与游戏状态（按游戏时间推进）；画面逐帧一致不在本单范围。";

/// 第一处分歧的明细。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepMismatch {
    /// 出错步骤下标（从 0 起）。
    pub step_index: usize,
    /// 该步的线上操作号。
    pub op: u64,
    /// 该步的游戏时间（毫秒）。
    pub game_ms: u64,
    /// 首个不一致的字段名（如 `reject.rule`、`reject.actual`、`outcome`）。
    pub field: &'static str,
    /// 原记录中的预期值。
    pub expected: String,
    /// 本次重放得到的实际值。
    pub actual: String,
}

/// 一次服务端命令重放的逐步比对结论。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayComparison {
    /// 是否全部步骤一致。
    pub matched: bool,
    /// 实际核对的预期步骤数。
    pub steps_checked: usize,
    /// 第一处分歧（若存在）。
    pub first_diff: Option<StepMismatch>,
    /// 明确的覆盖范围说明。
    pub scope_note: &'static str,
}

fn rule_name(code: u16) -> String {
    RULES
        .get(usize::from(code))
        .map_or_else(|| format!("code({code})"), |s| (*s).to_owned())
}

fn f64_eq(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits() || (a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-6)
}

fn point_eq(a: Option<[f64; 3]>, b: Option<[f64; 3]>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => (0..3).all(|i| f64_eq(x[i], y[i])),
        _ => false,
    }
}

fn fmt_point(p: Option<[f64; 3]>) -> String {
    match p {
        Some([x, y, z]) => format!("({x:.3},{y:.3},{z:.3})"),
        None => "none".to_owned(),
    }
}

fn fmt_reject(r: Option<Reject>) -> String {
    match r {
        Some(j) => format!(
            "rule={} actual={} limit={} obj={}",
            rule_name(j.rule),
            j.actual,
            j.limit,
            j.object
        ),
        None => "none".to_owned(),
    }
}

fn compare_one(step_index: usize, exp: &ServerOp, act: &ServerOp) -> Option<StepMismatch> {
    let mk = |field: &'static str, expected: String, actual: String| {
        Some(StepMismatch {
            step_index,
            op: exp.op,
            game_ms: exp.game_ms,
            field,
            expected,
            actual,
        })
    };
    if exp.op != act.op {
        return mk("op", exp.op.to_string(), act.op.to_string());
    }
    if exp.game_ms != act.game_ms {
        return mk("game_ms", exp.game_ms.to_string(), act.game_ms.to_string());
    }
    if exp.action != act.action {
        return mk(
            "action",
            action_name(exp.action).to_owned(),
            action_name(act.action).to_owned(),
        );
    }
    if exp.outcome != act.outcome {
        return mk(
            "outcome",
            format!("{:?}", exp.outcome),
            format!("{:?}", act.outcome),
        );
    }
    if exp.cooldown_left_ms != act.cooldown_left_ms {
        return mk(
            "cooldown_left_ms",
            format!("{:?}", exp.cooldown_left_ms),
            format!("{:?}", act.cooldown_left_ms),
        );
    }
    if !point_eq(exp.own, act.own) {
        return mk("own", fmt_point(exp.own), fmt_point(act.own));
    }
    if !point_eq(exp.target, act.target) {
        return mk("target", fmt_point(exp.target), fmt_point(act.target));
    }
    match (exp.reject, act.reject) {
        (None, None) => None,
        (Some(er), Some(ar)) => {
            if er.rule != ar.rule {
                return mk("reject.rule", rule_name(er.rule), rule_name(ar.rule));
            }
            if !f64_eq(er.actual, ar.actual) {
                return mk(
                    "reject.actual",
                    format!("{}", er.actual),
                    format!("{}", ar.actual),
                );
            }
            if !f64_eq(er.limit, ar.limit) {
                return mk(
                    "reject.limit",
                    format!("{}", er.limit),
                    format!("{}", ar.limit),
                );
            }
            if er.object != ar.object {
                return mk(
                    "reject.object",
                    er.object.to_string(),
                    ar.object.to_string(),
                );
            }
            None
        }
        (e, a) => mk("reject", fmt_reject(e), fmt_reject(a)),
    }
}

/// 逐步比对预期记录与重放产出的服务端记录，指出第一处不同。
pub fn compare_steps(steps: &[ReplayStep], actual: &[ServerOp]) -> ReplayComparison {
    let mut checked = 0usize;
    for (idx, step) in steps.iter().enumerate() {
        let Some(exp) = &step.expected else {
            continue;
        };
        let Some(act) = actual.get(idx) else {
            return ReplayComparison {
                matched: false,
                steps_checked: checked,
                first_diff: Some(StepMismatch {
                    step_index: idx,
                    op: step.op,
                    game_ms: step.game_ms,
                    field: "step_missing",
                    expected: "present".to_owned(),
                    actual: "missing".to_owned(),
                }),
                scope_note: SCOPE_NOTE,
            };
        };
        checked += 1;
        if let Some(diff) = compare_one(idx, &exp.server, act) {
            return ReplayComparison {
                matched: false,
                steps_checked: checked,
                first_diff: Some(diff),
                scope_note: SCOPE_NOTE,
            };
        }
    }
    ReplayComparison {
        matched: true,
        steps_checked: checked,
        first_diff: None,
        scope_note: SCOPE_NOTE,
    }
}

/// 格式化人类与排查工具可读的重放比对报告（始终含范围说明）。
pub fn format_report(cmp: &ReplayComparison, domain_summary: Option<&str>) -> String {
    let mut out = String::new();
    match &cmp.first_diff {
        None => {
            out.push_str(&format!(
                "重放一致：核对 {} 步服务端命令记录，无分歧。\n",
                cmp.steps_checked
            ));
        }
        Some(d) => {
            out.push_str(&format!(
                "重放不一致：第 {} 步（op={}，game_ms={}）字段 {} 不同：预期 {}，实际 {}。\n",
                d.step_index, d.op, d.game_ms, d.field, d.expected, d.actual
            ));
        }
    }
    if let Some(summary) = domain_summary {
        out.push_str(summary);
        if !summary.ends_with('\n') {
            out.push('\n');
        }
    }
    out.push_str(&format!("范围说明：{}\n", cmp.scope_note));
    out
}
