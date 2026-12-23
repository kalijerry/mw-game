//! 连锁合成按钮悬停预览与本地化拒绝原因横幅格式化（供收藏栏、配方窗与工艺树共用）。

use mw_items::craft_plan::{CraftPlan, PreflightError};

use crate::flow_view::bom_tip::{key_display_name, TipLine, TipTone};
use crate::i18n::{tr, tr_args};

/// 将预检失败原因格式化为单行本地化拒绝横幅文案。
pub(crate) fn format_preflight_error(err: &PreflightError) -> String {
    match err {
        PreflightError::InsufficientSpace {
            need_slots,
            have_slots,
        } => tr_args(
            "ui.chain.err.space",
            &[
                ("need", &need_slots.to_string()),
                ("have", &have_slots.to_string()),
            ],
        ),
        PreflightError::InsufficientDurability {
            tool_key,
            need,
            have,
        } => tr_args(
            "ui.chain.err.durability",
            &[
                ("name", &key_display_name(tool_key)),
                ("need", &need.to_string()),
                ("have", &have.to_string()),
            ],
        ),
        PreflightError::NeedsWorkbench { .. } => tr("ui.chain.err.workbench"),
        PreflightError::MissingMaterial {
            item_key,
            need,
            have,
        } => tr_args(
            "ui.chain.err.missing",
            &[
                ("name", &key_display_name(item_key)),
                ("have", &have.to_string()),
                ("need", &need.to_string()),
            ],
        ),
        PreflightError::MissingCatalyst { item_key } => tr_args(
            "ui.chain.err.catalyst",
            &[("name", &key_display_name(item_key))],
        ),
        PreflightError::UnsupportedStation { .. } => tr("ui.chain.err.station"),
        PreflightError::TooManySteps { .. }
        | PreflightError::TooManyRuns { .. }
        | PreflightError::TooManyContainers { .. } => tr("ui.chain.err.limits"),
        PreflightError::EmptyPlan | PreflightError::UnknownRecipe { .. } => {
            tr("ui.chain.err.empty")
        }
    }
}

/// 生成悬停连锁合成按钮时的结构化预览提示（步骤、原料、产出、空位、耐久、机加工或红字失败原因）。
pub(crate) fn format_plan_tip(result: &Result<CraftPlan, PreflightError>) -> Vec<TipLine> {
    let line = |text: String, tone: TipTone| TipLine { text, tone };
    let mut out = vec![line(tr("ui.chain.tip.title"), TipTone::Title)];
    match result {
        Err(err) => out.push(line(format_preflight_error(err), TipTone::Warn)),
        Ok(plan) => {
            let runs: u32 = plan.steps.iter().map(|s| s.runs).sum();
            if !plan.steps.is_empty() {
                out.push(line(
                    tr_args(
                        "ui.chain.tip.steps",
                        &[
                            ("steps", &plan.steps.len().to_string()),
                            ("runs", &runs.to_string()),
                        ],
                    ),
                    TipTone::Good,
                ));
            }
            if plan.preflight.chunks.len() > 1 || plan.preflight.remaining_batches > 0 {
                out.push(line(
                    tr_args(
                        "ui.chain.tip.chunked",
                        &[
                            ("chunks", &plan.preflight.chunks.len().to_string()),
                            ("rem", &plan.preflight.remaining_batches.to_string()),
                        ],
                    ),
                    TipTone::Accent,
                ));
            }
            for (k, c) in plan.preflight.raw_consumed.iter().take(4) {
                out.push(line(
                    tr_args(
                        "ui.chain.tip.consume",
                        &[("name", &key_display_name(k)), ("count", &c.to_string())],
                    ),
                    TipTone::Normal,
                ));
            }
            for (k, c) in plan.preflight.net_outputs.iter().take(4) {
                out.push(line(
                    tr_args(
                        "ui.chain.tip.output",
                        &[("name", &key_display_name(k)), ("count", &c.to_string())],
                    ),
                    TipTone::Good,
                ));
            }
            for (k, c) in plan.preflight.remainders.iter().take(3) {
                out.push(line(
                    tr_args(
                        "ui.chain.tip.remainder",
                        &[("name", &key_display_name(k)), ("count", &c.to_string())],
                    ),
                    TipTone::Dim,
                ));
            }
            out.push(line(
                tr_args(
                    "ui.chain.tip.slots",
                    &[
                        ("peak", &plan.preflight.peak_slots_needed.to_string()),
                        ("free", &plan.preflight.free_slots.to_string()),
                    ],
                ),
                TipTone::Dim,
            ));
            for (k, w) in &plan.preflight.tool_wear {
                out.push(line(
                    tr_args(
                        "ui.chain.tip.wear",
                        &[("name", &key_display_name(k)), ("wear", &w.to_string())],
                    ),
                    TipTone::Dim,
                ));
            }
            for b in plan.blocked_machine_steps.iter().take(3) {
                out.push(line(
                    tr_args(
                        "ui.chain.tip.machine",
                        &[
                            ("name", &key_display_name(&b.item_key)),
                            ("station", &b.station),
                            ("runs", &b.runs.to_string()),
                        ],
                    ),
                    TipTone::Warn,
                ));
            }
        }
    }
    out.push(line(tr("ui.chain.tip.controls"), TipTone::Dim));
    out
}
