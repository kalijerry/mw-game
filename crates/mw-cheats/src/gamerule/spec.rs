//! 游戏规则元数据表：分组、类型、默认值、值域与查找辅助。
//!
//! 本文件是 30 条核心规则的权威清单，单机、联机与补全共享同一组名称和校验边界。

/// 建档面板与文档使用的规则分组。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleGroup {
    /// 生存与玩家行为。
    Survival,
    /// 世界昼夜、天气与生态生成。
    World,
    /// 掉落与战利品。
    Drops,
    /// 伤害与对抗。
    Damage,
    /// 界面提示与管理辅助。
    Interface,
}

impl RuleGroup {
    /// 按界面展示顺序排列的全部规则分组。
    pub const ALL: [Self; 5] = [
        Self::Survival,
        Self::World,
        Self::Drops,
        Self::Damage,
        Self::Interface,
    ];

    /// 对应的本地化标签键。
    #[must_use]
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Survival => "ui.title.gamerules.group.survival",
            Self::World => "ui.title.gamerules.group.world",
            Self::Drops => "ui.title.gamerules.group.drops",
            Self::Damage => "ui.title.gamerules.group.damage",
            Self::Interface => "ui.title.gamerules.group.interface",
        }
    }
}

/// 规则值的类型与允许范围。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleKind {
    /// 布尔开关（`true` / `false`，指令亦接受 `on` / `off`）。
    Bool(bool),
    /// 非负整数（含默认、最小、最大值）。
    Int {
        /// 默认值。
        default: u32,
        /// 允许的最小值（含）。
        min: u32,
        /// 允许的最大值（含）。
        max: u32,
    },
}

/// 强类型的单条规则取值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleValue {
    /// 布尔取值。
    Bool(bool),
    /// 整数取值。
    Int(u32),
}

impl RuleValue {
    /// 格式化为规范指令/存档文本。
    #[must_use]
    pub fn format(self) -> String {
        match self {
            Self::Bool(b) => if b { "true" } else { "false" }.to_owned(),
            Self::Int(n) => n.to_string(),
        }
    }
}

/// 单条游戏规则的静态描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleSpec {
    /// 规范名称（驼峰标识）。
    pub name: &'static str,
    /// 所属分组。
    pub group: RuleGroup,
    /// 类型、默认值与值域。
    pub kind: RuleKind,
    /// 建档面板与帮助的本地化键。
    pub label_key: &'static str,
}

impl RuleSpec {
    /// 默认取值。
    #[must_use]
    pub const fn default_value(self) -> RuleValue {
        match self.kind {
            RuleKind::Bool(b) => RuleValue::Bool(b),
            RuleKind::Int { default, .. } => RuleValue::Int(default),
        }
    }

    /// 校验并解析文本取值。布尔接受 `true`/`false`/`on`/`off`（忽略大小写）。
    pub fn parse_value(self, raw: &str) -> Result<RuleValue, String> {
        match self.kind {
            RuleKind::Bool(_) => match raw.to_ascii_lowercase().as_str() {
                "true" | "on" => Ok(RuleValue::Bool(true)),
                "false" | "off" => Ok(RuleValue::Bool(false)),
                _ => Err(format!(
                    "gamerule {} expects true or false (got {raw})",
                    self.name
                )),
            },
            RuleKind::Int { min, max, .. } => {
                let n = raw.parse::<u32>().map_err(|_| {
                    format!(
                        "gamerule {} expects an integer in {min}..={max} (got {raw})",
                        self.name
                    )
                })?;
                if (min..=max).contains(&n) {
                    Ok(RuleValue::Int(n))
                } else {
                    Err(format!(
                        "gamerule {} value {n} out of range {min}..={max}",
                        self.name
                    ))
                }
            }
        }
    }

    /// 校验一个已构造的 [`RuleValue`] 是否符合类型与值域。
    pub fn validate(self, value: RuleValue) -> Result<RuleValue, String> {
        match (self.kind, value) {
            (RuleKind::Bool(_), RuleValue::Bool(b)) => Ok(RuleValue::Bool(b)),
            (RuleKind::Int { min, max, .. }, RuleValue::Int(n)) if (min..=max).contains(&n) => {
                Ok(RuleValue::Int(n))
            }
            (RuleKind::Bool(_), _) => Err(format!("gamerule {} expects true or false", self.name)),
            (RuleKind::Int { min, max, .. }, RuleValue::Int(n)) => Err(format!(
                "gamerule {} value {n} out of range {min}..={max}",
                self.name
            )),
            (RuleKind::Int { min, max, .. }, RuleValue::Bool(_)) => Err(format!(
                "gamerule {} expects an integer in {min}..={max}",
                self.name
            )),
        }
    }
}

use super::table::RULE_SPECS;

/// 按规范名查找规则（忽略大小写）。
#[must_use]
pub fn find_rule(name: &str) -> Option<&'static RuleSpec> {
    RULE_SPECS
        .iter()
        .find(|spec| spec.name.eq_ignore_ascii_case(name))
}

/// 全部规则的规范名称迭代器。
pub fn rule_names() -> impl Iterator<Item = &'static str> {
    RULE_SPECS.iter().map(|spec| spec.name)
}

/// 某分组下的全部规则。
pub fn rules_in_group(group: RuleGroup) -> impl Iterator<Item = &'static RuleSpec> {
    RULE_SPECS.iter().filter(move |spec| spec.group == group)
}
