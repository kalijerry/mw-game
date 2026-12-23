//! 多目标配方组 BOM 求解器：统一只读库存池、循环检测、余料复用与成本汇总。
//!
//! 本模块为 100% 确定性纯规则，全部集合使用 `BTreeMap`/`BTreeSet`，
//! 不读取墙钟、不启动线程、不修改背包或容器状态。

pub mod dispatch;
#[cfg(test)]
mod dispatch_tests;
mod dispatch_types;
pub mod pool;
mod rollup;
mod rules;
pub mod solver;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub use dispatch::{
    deduct_live_stock, partition_bom, BomDispatchPlan, DispatchBadge, LocalTableStep,
    ManualOrMissing, ManualReason, OrderDispatchTarget,
};

pub use pool::{IngredientPool, StockSource};
pub use rollup::CycleGuard;
pub use rules::{BomRules, Catalyst, ContainerRemainder, Leftover, RawMaterial, ToolDurability};
pub use solver::{solve_group, solve_group_with_rules, solve_targets, solve_targets_with_rules};

/// 默认最大工艺树展开深度。
pub const DEFAULT_MAX_DEPTH: u16 = 32;

/// BOM 求解选项。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BomOptions {
    /// 为 `true` 时先扣减库存池中已有的中间产物；为 `false` 时从原材料全量展开。
    pub reuse_held_intermediates: bool,
    /// 最大递归展开深度（默认 `32`）。
    pub max_depth: u16,
}

impl Default for BomOptions {
    fn default() -> Self {
        Self {
            reuse_held_intermediates: true,
            max_depth: DEFAULT_MAX_DEPTH,
        }
    }
}

/// 单个求解目标：资源稳定键、目标数量及可选显式配方标识。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BomTarget {
    /// 目标物品键（液体以 `fluid:` 开头或原始流体键）。
    pub item_key: String,
    /// 目标需求数量（至少为 1）。
    pub count: u64,
    /// 条目显式绑定的配方标识（若未在 `PreferredRecipe` 覆盖则采用）。
    pub recipe_id: Option<String>,
}

impl BomTarget {
    /// 创建只按物品键与数量求解的目标。
    pub fn new(item_key: impl Into<String>, count: u64) -> Self {
        Self {
            item_key: item_key.into(),
            count: count.max(1),
            recipe_id: None,
        }
    }

    /// 创建显式绑定配方标识的求解目标。
    pub fn with_recipe(
        item_key: impl Into<String>,
        count: u64,
        recipe_id: impl Into<String>,
    ) -> Self {
        Self {
            item_key: item_key.into(),
            count: count.max(1),
            recipe_id: Some(recipe_id.into()),
        }
    }
}

/// 节点工位类别标记。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessKind {
    /// 随身 2×2 手工合成。
    Hand,
    /// 3×3 工作台合成。
    Workbench,
    /// 熔炉与窑炉烧炼。
    Smelter,
    /// 工厂设备加工。
    Machine,
    /// 存储网络工艺蓝图。
    VaultPattern,
    /// 原始采集/直接备料。
    RawGather,
}

impl ProcessKind {
    /// 按配方站标识推导工位类别。
    pub fn from_station(station: Option<&str>) -> Self {
        match station {
            None => Self::RawGather,
            Some("hand") => Self::Hand,
            Some("workbench") => Self::Workbench,
            Some(s)
                if s.contains("smelt")
                    || s.contains("furnace")
                    || s.contains("kiln")
                    || s.contains("blast") =>
            {
                Self::Smelter
            }
            Some(s) if s.contains("vault") || s.contains("pattern") => Self::VaultPattern,
            Some(_) => Self::Machine,
        }
    }
}

/// 整体可制作状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Craftability {
    /// 无需展开中间步骤（全由直取/单步满足）且无缺口。
    ReadyDirect,
    /// 全部原料、催化剂与工具耐久均充足，需经中间步骤连锁补齐。
    ReadyChain,
    /// 存在原材料缺口、缺失催化剂或工具耐久不足。
    Missing,
}

/// 工艺树中的单个拓扑节点。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BomNode {
    /// 资源稳定键。
    pub item_key: String,
    /// 在 [`crate::flow::FlowBook`] 中的资源编号（若存在）。
    pub res_id: Option<usize>,
    /// 选中的做法下标；`None` 表示作为叶节点备料。
    pub way_index: Option<usize>,
    /// 选中的配方稳定标识。
    pub recipe_id: Option<String>,
    /// 配方站标识。
    pub station: Option<String>,
    /// 工位类别标记。
    pub process_kind: ProcessKind,
    /// 整组累计需求量。
    pub need: u64,
    /// 从库存池扣减的已有中间产物数量。
    pub reused_held: u64,
    /// 从跨分支余料与副产物池复用的数量。
    pub reused_leftover: u64,
    /// 实际需要执行的配方次数。
    pub runs: u64,
    /// 配方执行产出的总量（`runs * yield`）。
    pub produced: u64,
    /// 是否因 [`CycleGuard`] 触发循环截断而停在叶节点。
    pub cycle_broken: bool,
    /// 截断环路涉及的资源键序列。
    pub cycle_keys: Vec<String>,
    /// 是否存在多配方歧义或深度受限而停在未解析叶节点。
    pub unresolved: bool,
    /// 是否触及 `max_depth` 展开深度上限。
    pub depth_limited: bool,
}

impl BomNode {
    pub(crate) fn blank(key: &str, res_id: Option<usize>) -> Self {
        Self {
            item_key: key.to_owned(),
            res_id,
            way_index: None,
            recipe_id: None,
            station: None,
            process_kind: ProcessKind::RawGather,
            need: 0,
            reused_held: 0,
            reused_leftover: 0,
            runs: 0,
            produced: 0,
            cycle_broken: false,
            cycle_keys: Vec::new(),
            unresolved: false,
            depth_limited: false,
        }
    }
}

/// 多目标 BOM 求解输出汇总。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BomSummary {
    /// 拓扑有序节点列表（前置依赖在前、最终目标在后）。
    pub nodes: Vec<BomNode>,
    /// 扁平化原始材料总表（按键名确定性排序）。
    pub raw_materials: Vec<RawMaterial>,
    /// 最终净剩余余料与副产物。
    pub leftovers: Vec<Leftover>,
    /// 去重后的非消耗催化剂列表。
    pub catalysts: Vec<Catalyst>,
    /// 容器返还物列表。
    pub remainders: Vec<ContainerRemainder>,
    /// 耐久工具消耗与告警列表。
    pub durability_costs: Vec<ToolDurability>,
    /// 所需工位集合（确定性排序）。
    pub stations_required: BTreeSet<String>,
    /// 汇总加工时长（游戏毫秒）。
    pub total_time_ms: u64,
    /// 汇总加工能耗。
    pub total_energy: u64,
    /// 整体可制作状态。
    pub craftability: Craftability,
    /// 是否存在任一节点触发循环截断。
    pub cycle_broken: bool,
    /// 全部被截断环路涉及的去重键列表。
    pub cycle_keys: Vec<String>,
    /// 是否存在未解析的多配方叶节点。
    pub has_unresolved: bool,
}
