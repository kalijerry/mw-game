//! 词条重铸候选池与概率区间只读视图模型（供 `enchant_screen` 重铸池子模式渲染）。

use super::view::AffixView;

/// 重铸候选池中的单条候选词条及其千分比概率区间 `[range_start_permille, range_end_permille)`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReforgePoolEntryView {
    /// 词条稳定 ID。
    pub id: String,
    /// 本地化词条名。
    pub name: String,
    /// 所属共鸣谱系显示名。
    pub lineage_label: String,
    /// 归一化千分比概率（全部候选之和为 `1000`）。
    pub prob_permille: u16,
    /// 累计概率区间起点（含，千分比）。
    pub range_start_permille: u16,
    /// 累计概率区间终点（不含，千分比）。
    pub range_end_permille: u16,
}

/// 词条重铸候选池、已锁定项与保底概率的只读预览视图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReforgePoolPreviewView {
    /// 当前被锁定并将在重铸中原样保留的词条。
    pub locked_affixes: Vec<AffixView>,
    /// 单次重铸允许锁定的最大词条数。
    pub max_locks: usize,
    /// 本次重铸计划新抽样的词条槽位数量。
    pub roll_slots: usize,
    /// 候选词条池与概率区间列表。
    pub pool: Vec<ReforgePoolEntryView>,
    /// 所需回收精华。
    pub essence_cost: u64,
    /// 所需历练经验。
    pub xp_cost: u64,
    /// 当前保底进度提供的满级概率（千分比 `0..=1000`）。
    pub max_level_chance_permille: u16,
    /// 当前连续未出满级的保底计数。
    pub pity_count: u8,
    /// 必出满级的保底阈值。
    pub pity_threshold: u8,
    /// 当前环境与资源是否满足重铸条件。
    pub can_roll: bool,
    /// 不满足条件时的清晰原因说明。
    pub reject_reason: Option<String>,
}
