//! 批量搬运规则的数据模型与静态校验。

use mw_filter::Rule;
use mw_program::MAX_LABEL;
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::fmt;

/// 单份规则集最多容纳的规则条数。
pub const MAX_RULES: usize = 64;
/// 单条规则最多配置的目标标签数。
pub const MAX_TARGETS_PER_RULE: usize = 16;
/// 连续空转多少次后触发一次周期翻倍降频。
pub const DEFAULT_IDLE_THRESHOLD: u32 = 3;
/// 空闲降频的最大周期倍率上限。
pub const DEFAULT_MAX_BACKOFF_MULT: u32 = 16;

/// 搬运介质类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CargoKind {
    /// 固态物品。
    Item,
    /// 流体。
    Fluid,
}

impl CargoKind {
    /// 返回模板使用的规范键名。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Fluid => "fluid",
        }
    }

    /// 从模板键名解析介质类型。
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "item" => Some(Self::Item),
            "fluid" => Some(Self::Fluid),
            _ => None,
        }
    }
}

/// 单个目标标签及其分发优先级与防塞满上限。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetSpec {
    /// 目标容器或机器的通用标签，不绑定世界坐标。
    pub label: String,
    /// 优先级，数值越大越先接收货物；同优先级按标签字典序排列。
    pub priority: u16,
    /// 最多允许占用的槽位数（`None` 表示不限制）。
    pub slot_cap: Option<u32>,
    /// 目标内匹配货物的维持量上限（`None` 表示不限制）。
    pub max_stock: Option<u32>,
}

/// 一条“源标签 → 过滤 → 批量上限/维持量 → 目标标签（按优先级）”的编排规则。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferRule {
    /// 规则唯一键（仅允许通用标识，不含空白或分隔符）。
    pub id: String,
    /// 是否启用该规则。
    pub enabled: bool,
    /// 来源标签。
    pub source_label: String,
    /// 搬运介质（物品或流体）。
    pub cargo: CargoKind,
    /// 可选的 [`mw_filter::Rule`] 过滤条件；`None` 表示放行该介质的全部货物。
    pub filter: Option<Rule>,
    /// 单次执行最多搬运的数量上限（必须 ≥ 1）。
    pub batch_limit: u32,
    /// 来源至少保留的数量（维持量）。
    pub source_keep: u32,
    /// 目标列表，至少包含 1 个目标标签。
    pub targets: Vec<TargetSpec>,
    /// 基础执行周期（游戏拍数，必须 ≥ 1）。
    pub interval_ticks: u64,
    /// 连续空转几次后周期翻倍；0 表示按 1 处理。
    pub idle_threshold: u32,
    /// 空闲降频的最大周期倍率（必须 ≥ 1，1 表示不降频）。
    pub max_backoff_mult: u32,
}

impl TransferRule {
    /// 按优先级降序、同名按标签升序返回目标列表引用。
    pub fn sorted_targets(&self) -> Vec<&TargetSpec> {
        let mut out: Vec<&TargetSpec> = self.targets.iter().collect();
        out.sort_by_key(|t| (Reverse(t.priority), t.label.as_str()));
        out
    }
}

/// 一组可共享、可批量调度的编排规则集合。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuleSet {
    /// 规则列表，按书写顺序编号。
    pub rules: Vec<TransferRule>,
}

/// 规则校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleError {
    /// 涉及的规则键（整集错误时为空字符串）。
    pub rule_id: String,
    /// 错误原因说明。
    pub message: String,
}

impl RuleError {
    /// 构造一条规则校验错误。
    pub fn new(rule_id: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            rule_id: rule_id.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.rule_id.is_empty() {
            f.write_str(&self.message)
        } else {
            write!(f, "规则 {}：{}", self.rule_id, self.message)
        }
    }
}

impl std::error::Error for RuleError {}

/// 检查字符串是否形如绝对世界坐标（例如 `12,64,-30` 或 `x=10`）。
fn looks_like_coord(text: &str) -> bool {
    if text.contains(',') {
        let parts: Vec<&str> = text.split(',').collect();
        if parts.len() >= 2 && parts.iter().all(|p| p.parse::<i64>().is_ok()) {
            return true;
        }
    }
    if text.starts_with("x=") || text.starts_with("y=") || text.starts_with("z=") {
        return true;
    }
    false
}

/// 校验通用标签或规则键：非空、长度受限、无空白与分隔符、不形如世界坐标。
pub fn validate_label(kind: &str, text: &str) -> Result<(), RuleError> {
    if text.is_empty() {
        return Err(RuleError::new("", format!("{kind} 不能为空")));
    }
    if text.chars().count() > MAX_LABEL {
        return Err(RuleError::new(
            "",
            format!("{kind}「{text}」超过 {MAX_LABEL} 个字符"),
        ));
    }
    if text
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '=' | ';' | ':' | '#' | '(' | ')'))
    {
        return Err(RuleError::new(
            "",
            format!("{kind}「{text}」包含空白或保留分隔符"),
        ));
    }
    if looks_like_coord(text) {
        return Err(RuleError::new(
            "",
            format!("{kind}「{text}」不能绑定绝对世界坐标"),
        ));
    }
    Ok(())
}

/// 校验单条搬运规则。
pub fn validate_rule(rule: &TransferRule) -> Result<(), RuleError> {
    let wrap = |e: RuleError| RuleError::new(rule.id.clone(), e.message);
    validate_label("规则键", &rule.id).map_err(wrap)?;
    validate_label("源标签", &rule.source_label).map_err(wrap)?;
    if rule.batch_limit == 0 {
        return Err(RuleError::new(rule.id.clone(), "单次吞吐上限必须大于 0"));
    }
    if rule.interval_ticks == 0 {
        return Err(RuleError::new(rule.id.clone(), "执行周期必须大于 0 拍"));
    }
    if rule.max_backoff_mult == 0 {
        return Err(RuleError::new(rule.id.clone(), "最大降频倍率必须至少为 1"));
    }
    if rule.targets.is_empty() {
        return Err(RuleError::new(rule.id.clone(), "至少需要一个目标标签"));
    }
    if rule.targets.len() > MAX_TARGETS_PER_RULE {
        return Err(RuleError::new(
            rule.id.clone(),
            format!("目标标签不能超过 {MAX_TARGETS_PER_RULE} 个"),
        ));
    }
    let mut seen = BTreeSet::new();
    for target in &rule.targets {
        validate_label("目标标签", &target.label).map_err(wrap)?;
        if target.label == rule.source_label {
            return Err(RuleError::new(
                rule.id.clone(),
                format!("目标标签「{}」不能与源标签相同", target.label),
            ));
        }
        if !seen.insert(target.label.as_str()) {
            return Err(RuleError::new(
                rule.id.clone(),
                format!("目标标签「{}」重复", target.label),
            ));
        }
    }
    Ok(())
}

/// 校验整份规则集：单条规则合法、总条数不超限且规则键不重复。
pub fn validate_ruleset(ruleset: &RuleSet) -> Result<(), RuleError> {
    if ruleset.rules.len() > MAX_RULES {
        return Err(RuleError::new(
            "",
            format!("规则总数不能超过 {MAX_RULES} 条"),
        ));
    }
    let mut ids = BTreeSet::new();
    for rule in &ruleset.rules {
        validate_rule(rule)?;
        if !ids.insert(rule.id.as_str()) {
            return Err(RuleError::new(rule.id.clone(), "规则键重复"));
        }
    }
    Ok(())
}
