//! 目标选择器（`@s`、`@p`、`@r`、`@a`、`@e`）的语法解析与过滤参数结构。
//!
//! 本模块只负责纯数据解析与确定性筛选求值，不依赖世界存储或网络状态；
//! 随机排序（`@r` / `sort=random`）使用调用方传入的 `u64` 种子，不读墙钟。

mod eval;
mod parse;
#[cfg(test)]
mod tests;

pub use eval::{EntitySnapshot, SelectorContext};

use crate::GameMode;
use std::fmt;

/// 选择器基础目标类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectorKind {
    /// `@p`：默认按距离升序取 1 名玩家。
    Nearest,
    /// `@r`：默认按确定性随机顺序取 1 名玩家。
    Random,
    /// `@a`：默认选取全部玩家。
    AllPlayers,
    /// `@s`：仅选取执行者自身（仍受过滤条件约束）。
    SelfEntity,
    /// `@e`：默认选取全部实体。
    AllEntities,
}

/// 选择器排序方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectorSort {
    /// 距参考点由近到远。
    Nearest,
    /// 距参考点由远到近。
    Furthest,
    /// 使用执行上下文种子做确定性洗牌。
    Random,
    /// 保持输入顺序。
    Arbitrary,
}

/// 闭区间数值范围（支持 `5`、`..5`、`5..`、`1..5`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeBound<T> {
    /// 下界（含）。
    pub min: Option<T>,
    /// 上界（含）。
    pub max: Option<T>,
}

impl<T: PartialOrd + Copy> RangeBound<T> {
    /// 判断 `value` 是否落在闭区间内。
    #[must_use]
    pub fn contains(&self, value: T) -> bool {
        if let Some(lo) = self.min {
            if value < lo {
                return false;
            }
        }
        if let Some(hi) = self.max {
            if value > hi {
                return false;
            }
        }
        true
    }
}

/// 支持 `!` 取反的字符串过滤条件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StringFilter {
    /// 目标值（空字符串常用于匹配空标签/无队伍）。
    pub value: String,
    /// 是否为 `!` 取反条件。
    pub negated: bool,
}

impl StringFilter {
    /// 解析可带 `!` 前缀的字符串条件。
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        match raw.strip_prefix('!') {
            Some(rest) => Self {
                value: rest.to_owned(),
                negated: true,
            },
            None => Self {
                value: raw.to_owned(),
                negated: false,
            },
        }
    }

    /// 匹配单个可选字符串。
    #[must_use]
    pub fn matches_opt(&self, actual: Option<&str>) -> bool {
        let hit = if self.value.is_empty() {
            actual.is_none_or(str::is_empty)
        } else {
            actual == Some(self.value.as_str())
        };
        if self.negated {
            !hit
        } else {
            hit
        }
    }
}

/// 计分板数值范围过滤项（`scores={obj=1..5}`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreFilter {
    /// 计分目标名。
    pub objective: String,
    /// 允许的分数区间。
    pub range: RangeBound<i64>,
}

/// 目标选择器方括号内的过滤参数。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectorArgs {
    /// `type=` 实体类型过滤。
    pub entity_type: Option<StringFilter>,
    /// `distance=` 欧氏距离范围（禁止负值）。
    pub distance: Option<RangeBound<f64>>,
    /// `x=`、`y=`、`z=` 可选参考点重写。
    pub origin: [Option<f64>; 3],
    /// `dx=`、`dy=`、`dz=` 轴对齐包围盒尺寸。
    pub volume: [Option<f64>; 3],
    /// `tag=` 标签过滤列表（全部需满足）。
    pub tags: Vec<StringFilter>,
    /// `team=` 队伍过滤。
    pub team: Option<StringFilter>,
    /// `gamemode=` 游戏模式过滤（布尔位表示 `!` 取反）。
    pub gamemode: Option<(GameMode, bool)>,
    /// `scores={...}` 计分板过滤列表（全部需满足）。
    pub scores: Vec<ScoreFilter>,
    /// `limit=` 返回上限（必须 >= 1）。
    pub limit: Option<usize>,
    /// `sort=` 显式排序策略。
    pub sort: Option<SelectorSort>,
}

/// 已解析的目标选择器。
#[derive(Clone, Debug, PartialEq)]
pub struct TargetSelector {
    /// 选择器基础类别。
    pub kind: SelectorKind,
    /// 附加过滤参数。
    pub args: SelectorArgs,
}

/// 目标选择器解析错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectorError(pub String);

impl fmt::Display for SelectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SelectorError {}

impl TargetSelector {
    /// 解析 `@s`/`@p`/`@r`/`@a`/`@e` 及其可选 `[k=v,...]` 过滤参数。
    pub fn parse(raw: &str) -> Result<Self, SelectorError> {
        let s = raw.trim();
        let (head, rest) = match s.find('[') {
            Some(i) => (&s[..i], Some(&s[i..])),
            None => (s, None),
        };
        let kind = match head {
            "@p" => SelectorKind::Nearest,
            "@r" => SelectorKind::Random,
            "@a" => SelectorKind::AllPlayers,
            "@s" => SelectorKind::SelfEntity,
            "@e" => SelectorKind::AllEntities,
            _ => {
                return Err(SelectorError(format!(
                    "unknown selector '{head}', expected @p, @r, @a, @s or @e"
                )))
            }
        };
        let args = match rest {
            Some(bracket) => parse::parse_args(bracket)?,
            None => SelectorArgs::default(),
        };
        Ok(Self { kind, args })
    }
}
