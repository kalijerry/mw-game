//! 规则网络的纯文本模板导出、导入与校验。
//!
//! 模板只包含通用规则键、标签和 [`mw_filter::Rule`] 过滤表达式，不绑定绝对世界坐标。
//! 格式示例：
//! ```text
//! mw-orchestrator-v1
//! rule feed_ore enabled=true cargo=item from=ore_bin batch=32 keep=8 every=20 idle=3 backoff=8 filter=white;all;item=iron_ore
//!   to smelter_a priority=10 slots=2 max=64
//!   to smelter_b priority=5 max=32
//! ```

use super::rule::{validate_ruleset, CargoKind, RuleSet, TargetSpec, TransferRule};
use mw_filter::Rule;
use std::collections::BTreeMap;
use std::fmt;

/// 当前模板格式版本号。
pub const TEMPLATE_VERSION: &str = "mw-orchestrator-v1";

/// 模板解析或校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateError {
    /// 出错行号（从 1 开始；0 表示整份模板）。
    pub line: usize,
    /// 错误原因。
    pub message: String,
}

impl TemplateError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            0 => f.write_str(&self.message),
            n => write!(f, "第 {n} 行：{}", self.message),
        }
    }
}

impl std::error::Error for TemplateError {}

/// 将规则集导出为规范的可分享文本模板；目标按优先级降序输出。
pub fn export_template(ruleset: &RuleSet) -> Result<String, TemplateError> {
    validate_ruleset(ruleset).map_err(|e| TemplateError::new(0, e.to_string()))?;
    let mut out = String::from(TEMPLATE_VERSION);
    out.push('\n');
    for rule in &ruleset.rules {
        out.push_str(&format!(
            "rule {} enabled={} cargo={} from={} batch={} keep={} every={} idle={} backoff={}",
            rule.id,
            rule.enabled,
            rule.cargo.as_str(),
            rule.source_label,
            rule.batch_limit,
            rule.source_keep,
            rule.interval_ticks,
            rule.idle_threshold,
            rule.max_backoff_mult,
        ));
        if let Some(filter) = &rule.filter {
            out.push_str(" filter=");
            out.push_str(&filter.encode());
        }
        out.push('\n');
        for target in rule.sorted_targets() {
            out.push_str(&format!(
                "  to {} priority={}",
                target.label, target.priority
            ));
            if let Some(slots) = target.slot_cap {
                out.push_str(&format!(" slots={slots}"));
            }
            if let Some(max) = target.max_stock {
                out.push_str(&format!(" max={max}"));
            }
            out.push('\n');
        }
    }
    Ok(out)
}

fn parse_kv(line: usize, tokens: &[&str]) -> Result<BTreeMap<String, String>, TemplateError> {
    let mut map = BTreeMap::new();
    for token in tokens {
        let Some((key, val)) = token.split_once('=') else {
            return Err(TemplateError::new(line, format!("参数「{token}」缺少 `=`")));
        };
        if map.insert(key.to_owned(), val.to_owned()).is_some() {
            return Err(TemplateError::new(line, format!("参数「{key}」重复")));
        }
    }
    Ok(map)
}

fn require<'a>(
    line: usize,
    map: &'a BTreeMap<String, String>,
    key: &str,
) -> Result<&'a str, TemplateError> {
    map.get(key)
        .map(String::as_str)
        .ok_or_else(|| TemplateError::new(line, format!("缺少必需参数「{key}」")))
}

fn parse_num<T: std::str::FromStr>(line: usize, key: &str, val: &str) -> Result<T, TemplateError> {
    val.parse::<T>()
        .map_err(|_| TemplateError::new(line, format!("参数「{key}」不是有效数字：{val}")))
}

fn reject_unknown(
    line: usize,
    map: &BTreeMap<String, String>,
    allowed: &[&str],
) -> Result<(), TemplateError> {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(TemplateError::new(line, format!("未知参数「{key}」")));
        }
    }
    Ok(())
}

fn parse_rule_line(line: usize, parts: &[&str]) -> Result<TransferRule, TemplateError> {
    if parts.len() < 2 {
        return Err(TemplateError::new(line, "rule 行缺少规则键"));
    }
    let id = parts[1].to_owned();
    let kv = parse_kv(line, &parts[2..])?;
    reject_unknown(
        line,
        &kv,
        &[
            "enabled", "cargo", "from", "batch", "keep", "every", "idle", "backoff", "filter",
        ],
    )?;
    let enabled = match require(line, &kv, "enabled")? {
        "true" => true,
        "false" => false,
        v => {
            return Err(TemplateError::new(
                line,
                format!("enabled 只能是 true/false：{v}"),
            ))
        }
    };
    let cargo_raw = require(line, &kv, "cargo")?;
    let cargo = CargoKind::parse(cargo_raw)
        .ok_or_else(|| TemplateError::new(line, format!("未知介质类型：{cargo_raw}")))?;
    let filter = match kv.get("filter") {
        Some(expr) => Some(
            Rule::parse(expr)
                .map_err(|e| TemplateError::new(line, format!("过滤表达式无效：{e:?}")))?,
        ),
        None => None,
    };
    Ok(TransferRule {
        id,
        enabled,
        source_label: require(line, &kv, "from")?.to_owned(),
        cargo,
        filter,
        batch_limit: parse_num(line, "batch", require(line, &kv, "batch")?)?,
        source_keep: parse_num(line, "keep", require(line, &kv, "keep")?)?,
        targets: Vec::new(),
        interval_ticks: parse_num(line, "every", require(line, &kv, "every")?)?,
        idle_threshold: parse_num(line, "idle", require(line, &kv, "idle")?)?,
        max_backoff_mult: parse_num(line, "backoff", require(line, &kv, "backoff")?)?,
    })
}

fn parse_target_line(line: usize, parts: &[&str]) -> Result<TargetSpec, TemplateError> {
    if parts.len() < 2 {
        return Err(TemplateError::new(line, "to 行缺少目标标签"));
    }
    let label = parts[1].to_owned();
    let kv = parse_kv(line, &parts[2..])?;
    reject_unknown(line, &kv, &["priority", "slots", "max"])?;
    let priority = parse_num(line, "priority", require(line, &kv, "priority")?)?;
    let slot_cap = kv
        .get("slots")
        .map(|v| parse_num(line, "slots", v))
        .transpose()?;
    let max_stock = kv
        .get("max")
        .map(|v| parse_num(line, "max", v))
        .transpose()?;
    Ok(TargetSpec {
        label,
        priority,
        slot_cap,
        max_stock,
    })
}

/// 从纯文本模板导入并校验规则集。空行与 `#` 开头的注释行会被忽略。
pub fn import_template(text: &str) -> Result<RuleSet, TemplateError> {
    let mut rules: Vec<TransferRule> = Vec::new();
    let mut saw_header = false;
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if !saw_header {
            if trimmed != TEMPLATE_VERSION {
                return Err(TemplateError::new(
                    line_no,
                    format!("不支持的模板头：{trimmed}，期望 {TEMPLATE_VERSION}"),
                ));
            }
            saw_header = true;
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        match parts[0] {
            "rule" => rules.push(parse_rule_line(line_no, &parts)?),
            "to" => {
                let target = parse_target_line(line_no, &parts)?;
                let Some(last) = rules.last_mut() else {
                    return Err(TemplateError::new(line_no, "to 行必须跟在 rule 行之后"));
                };
                last.targets.push(target);
            }
            other => {
                return Err(TemplateError::new(line_no, format!("未知指令：{other}")));
            }
        }
    }
    if !saw_header {
        return Err(TemplateError::new(0, "模板为空，缺少版本头"));
    }
    let ruleset = RuleSet { rules };
    validate_ruleset(&ruleset).map_err(|e| TemplateError::new(0, e.to_string()))?;
    Ok(ruleset)
}
