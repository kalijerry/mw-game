//! 物流规则编排器：基于通用标签、过滤规则、目标优先级与节拍调度的批量搬运模型。
//!
//! 本模块不绑定世界坐标，也不修改既有 [`crate::Controller`] 的程序与存档格式。
//! 规则只引用通用标签与 [`mw_filter::Rule`] 过滤条件，支持：
//! - 源标签 → 物品/流体过滤 → 单次上限与源维持量 → 按优先级分发的目标标签；
//! - 固定游戏拍周期调度、空闲自动降频、单次吞吐上限与执行统计；
//! - 可分享的纯文本模板导出、导入与校验。

mod rule;
mod scheduler;
mod template;

pub use rule::{
    validate_label, validate_rule, validate_ruleset, CargoKind, RuleError, RuleSet, TargetSpec,
    TransferRule, DEFAULT_IDLE_THRESHOLD, DEFAULT_MAX_BACKOFF_MULT, MAX_RULES,
    MAX_TARGETS_PER_RULE,
};
pub use scheduler::{
    compute_target_room, Orchestrator, RuleStats, TargetState, TickReport, TransferPort,
};
pub use template::{export_template, import_template, TemplateError, TEMPLATE_VERSION};
