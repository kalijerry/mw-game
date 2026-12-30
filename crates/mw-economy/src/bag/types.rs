//! 奖励袋掉落表、袋标识、回执与错误类型。

use serde::{Deserialize, Serialize};

/// 掉落表中的单条物品配置。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BagItem {
    /// 物品标识。
    pub key: String,
    /// 单次掉落数量。
    pub count: u32,
    /// 组内抽取权重（须为正）。
    pub weight: u32,
}

/// 某一等级奖励袋的掉落表。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BagTable {
    /// 奖励袋等级（1 至 4）。
    pub tier: u8,
    /// 三个掉落组，依次对应常见、少见与稀有。
    pub groups: [Vec<BagItem>; 3],
}

/// 奖励袋的全局唯一标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BagId {
    /// 所属玩家标识。
    pub player: u64,
    /// 奖励袋等级。
    pub tier: u8,
    /// 该玩家在该等级下的发放序号。
    pub seq: u64,
}

/// 已发放的一只奖励袋及其预抽定内容。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bag {
    /// 奖励袋标识。
    pub id: BagId,
    /// 袋内物品列表，元素为 `(物品标识, 数量)`。
    pub items: Vec<(String, u32)>,
    /// 是否抽中稀有组（0 基索引的 `groups[2]`）。
    pub rare: bool,
}

/// 开启奖励袋后返回的物品回执。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    /// 对应的奖励袋标识。
    pub id: BagId,
    /// 发放给玩家的物品列表，元素为 `(物品标识, 数量)`。
    pub items: Vec<(String, u32)>,
}

/// 发放奖励袋失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueError {
    /// 未配置目标等级的掉落表。
    UnknownTier,
    /// 抽签值不在 `[0, JUDGE_RANGE)` 范围内。
    InvalidRoll,
    /// 发放序号溢出或保底计数状态异常。
    Exhausted,
}

/// 开启奖励袋失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// 账本中不存在该奖励袋。
    Unknown,
    /// 尚未开启且调用方指示空间不足。
    NoSpace,
}
