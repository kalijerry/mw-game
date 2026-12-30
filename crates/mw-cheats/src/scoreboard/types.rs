//! 计分板显示槽位、判据、错误与条目快照类型。

use crate::RangeBound;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// 目标名与条目名的最大字节长度。
pub const MAX_SCORE_NAME_LEN: usize = 64;

/// 计分板显示槽位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DisplaySlot {
    /// 右侧边栏。
    Sidebar,
    /// 玩家列表。
    List,
    /// 实体名下方。
    BelowName,
}

impl DisplaySlot {
    /// 全部显示槽位（固定顺序）。
    pub const ALL: [Self; 3] = [Self::Sidebar, Self::List, Self::BelowName];

    /// 指令里的规范名称。
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::List => "list",
            Self::BelowName => "below_name",
        }
    }

    /// 从指令词解析显示槽位（忽略大小写）。
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "sidebar" => Some(Self::Sidebar),
            "list" => Some(Self::List),
            "below_name" | "belowname" => Some(Self::BelowName),
            _ => None,
        }
    }

    pub(super) const fn index(self) -> usize {
        match self {
            Self::Sidebar => 0,
            Self::List => 1,
            Self::BelowName => 2,
        }
    }
}

/// 计分目标判据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectiveCriterion {
    /// 通用手动更新目标。
    Dummy,
    /// 允许受授权条目单次触发自增的触发器目标。
    Trigger,
    /// 其余自定义判据标识。
    Custom(String),
}

impl ObjectiveCriterion {
    /// 是否为可触发目标。
    #[must_use]
    pub const fn is_trigger(&self) -> bool {
        matches!(self, Self::Trigger)
    }

    /// 判据规范文本。
    #[must_use]
    pub fn word(&self) -> &str {
        match self {
            Self::Dummy => "dummy",
            Self::Trigger => "trigger",
            Self::Custom(name) => name.as_str(),
        }
    }

    /// 解析判据名称。
    pub fn parse(raw: &str) -> Result<Self, ScoreboardError> {
        let trimmed = raw.trim();
        validate_ident(trimmed, "criterion")?;
        Ok(match trimmed {
            "dummy" => Self::Dummy,
            "trigger" => Self::Trigger,
            other => Self::Custom(other.to_owned()),
        })
    }
}

/// 计分板操作错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreboardError(pub String);

impl fmt::Display for ScoreboardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ScoreboardError {}

/// 一条已排序的计分条目快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreEntry {
    /// 得分持有者标识（玩家名或实体标识）。
    pub holder: String,
    /// 当前分数。
    pub value: i64,
}

/// 单个计分目标及其得分、触发器授权状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Objective {
    /// 目标唯一标识。
    pub name: String,
    /// 目标判据。
    pub criterion: ObjectiveCriterion,
    /// 展示名称。
    pub display_name: String,
    pub(super) scores: BTreeMap<String, i64>,
    pub(super) trigger_enabled: BTreeSet<String>,
}

impl Objective {
    pub(super) fn new(name: String, criterion: ObjectiveCriterion, display_name: String) -> Self {
        Self {
            name,
            criterion,
            display_name,
            scores: BTreeMap::new(),
            trigger_enabled: BTreeSet::new(),
        }
    }

    /// 读取指定持有者的当前分数。
    #[must_use]
    pub fn score(&self, holder: &str) -> Option<i64> {
        self.scores.get(holder).copied()
    }

    /// 是否已为该持有者开启单次触发器授权。
    #[must_use]
    pub fn is_trigger_enabled(&self, holder: &str) -> bool {
        self.trigger_enabled.contains(holder)
    }

    /// 条目总数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.scores.len()
    }

    /// 是否尚无任何得分条目。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.scores.is_empty()
    }

    /// 返回按分数降序、同分按持有者字典序升序排列的全部条目。
    #[must_use]
    pub fn sorted_scores(&self) -> Vec<ScoreEntry> {
        let mut out: Vec<ScoreEntry> = self
            .scores
            .iter()
            .map(|(holder, &value)| ScoreEntry {
                holder: holder.clone(),
                value,
            })
            .collect();
        out.sort_by(|a, b| b.value.cmp(&a.value).then_with(|| a.holder.cmp(&b.holder)));
        out
    }

    /// 返回落在闭区间 `range` 内的条目（确定性排序同 [`Self::sorted_scores`]）。
    #[must_use]
    pub fn query_range(&self, range: RangeBound<i64>) -> Vec<ScoreEntry> {
        self.sorted_scores()
            .into_iter()
            .filter(|entry| range.contains(entry.value))
            .collect()
    }

    pub(crate) fn scores_map(&self) -> &BTreeMap<String, i64> {
        &self.scores
    }

    pub(crate) fn trigger_enabled_set(&self) -> &BTreeSet<String> {
        &self.trigger_enabled
    }
}

pub(super) fn validate_ident(raw: &str, kind: &str) -> Result<(), ScoreboardError> {
    if raw.is_empty() {
        return Err(ScoreboardError(format!("empty {kind} name")));
    }
    if raw.len() > MAX_SCORE_NAME_LEN {
        return Err(ScoreboardError(format!(
            "{kind} name exceeds {MAX_SCORE_NAME_LEN} bytes"
        )));
    }
    if raw.chars().any(char::is_whitespace) {
        return Err(ScoreboardError(format!(
            "{kind} name must not contain whitespace: {raw}"
        )));
    }
    Ok(())
}
