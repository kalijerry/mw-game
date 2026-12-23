//! 多工艺 BOM 子树切分的公开数据类型（纯数据契约，零存储网络包依赖）。

use serde::{Deserialize, Serialize};

use super::ProcessKind;

/// 工艺节点在统一工单派发视图中的徽标分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DispatchBadge {
    /// 可直接在工作台或终端本地连锁合成（绿色徽标）。
    LocalTable,
    /// 已登记工艺蓝图的熔炼或加工子树，可一键派发自动工单（青色徽标）。
    PatternOrder,
    /// 缺少工艺蓝图、存在环路/歧义或底层原料不足（琥珀/灰色徽标）。
    ManualOrMissing,
}

/// 可在工作台或终端本地立即连锁合成的单步记录（保持自底向上拓扑序）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalTableStep {
    /// 产物稳定键。
    pub item_key: String,
    /// 配方稳定标识。
    pub recipe_id: String,
    /// 需执行的合成次数（至少为 1）。
    pub runs: u32,
    /// 预计产出总量。
    pub produced: u64,
    /// 工位类别标记（`Hand` 或 `Workbench`）。
    pub process_kind: ProcessKind,
}

/// 可直接转为自动生产工单的子树根节点与净下单量。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderDispatchTarget {
    /// 目标产物稳定键。
    pub item_key: String,
    /// 扣减现有库存与上级工单覆盖后的净下单数量（至少为 1）。
    pub qty: u64,
    /// 对应配方站标识（若来自工艺节点）。
    pub station: Option<String>,
    /// 工位类别标记。
    pub process_kind: ProcessKind,
    /// 本工单内部自动覆盖的子级蓝图产物键（用于提示，避免重复派单）。
    pub covered_descendants: Vec<String>,
}

/// 无法自动合成或派单的具体原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManualReason {
    /// 熔炼或加工步骤尚未登记对应工艺蓝图。
    MissingPattern,
    /// 底层原料库存不足。
    MissingMaterial,
    /// 存在循环配方截断。
    CycleBroken,
    /// 存在多配方歧义或深度受限，尚未选定配方。
    Unresolved,
}

/// 需玩家补充蓝图、手工处理或采集底料的条目。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualOrMissing {
    /// 资源稳定键。
    pub item_key: String,
    /// 仍缺少或待处理的数量。
    pub need: u64,
    /// 阻断原因。
    pub reason: ManualReason,
    /// 所需工位标识（若有）。
    pub station: Option<String>,
    /// 工位类别标记。
    pub process_kind: ProcessKind,
}

/// 多工艺 BOM 切分结果：本地可合成段、自动派单目标与缺失项。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BomDispatchPlan {
    /// 可由工作台或终端本地连锁合成的步骤（自底向上拓扑有序）。
    pub local_table_steps: Vec<LocalTableStep>,
    /// 已登记工艺蓝图且扣减存货后的自动工单目标列表。
    pub order_targets: Vec<OrderDispatchTarget>,
    /// 缺蓝图、缺底料或未解析条目。
    pub manual_or_missing: Vec<ManualOrMissing>,
}

impl BomDispatchPlan {
    /// 是否存在至少一项可一键派发的自动工单目标。
    pub fn has_orders(&self) -> bool {
        !self.order_targets.is_empty()
    }

    /// 是否存在可在本地立即连锁合成的工作台步骤。
    pub fn has_local_steps(&self) -> bool {
        !self.local_table_steps.is_empty()
    }

    /// 导出供自动工单预演与提交使用的 `(item_key, qty)` 清单。
    pub fn target_pairs(&self) -> Vec<(String, u64)> {
        self.order_targets
            .iter()
            .map(|t| (t.item_key.clone(), t.qty))
            .collect()
    }

    /// 导出供终端本地连锁合成使用的 `(recipe_id, runs)` 步骤清单。
    pub fn local_steps(&self) -> Vec<(String, u32)> {
        self.local_table_steps
            .iter()
            .map(|s| (s.recipe_id.clone(), s.runs))
            .collect()
    }

    /// 查询某资源键在本次切分中的展示徽标分类。
    pub fn badge_for(&self, item_key: &str) -> Option<DispatchBadge> {
        if self.order_targets.iter().any(|t| t.item_key == item_key) {
            Some(DispatchBadge::PatternOrder)
        } else if self
            .local_table_steps
            .iter()
            .any(|s| s.item_key == item_key)
        {
            Some(DispatchBadge::LocalTable)
        } else if self
            .manual_or_missing
            .iter()
            .any(|m| m.item_key == item_key)
        {
            Some(DispatchBadge::ManualOrMissing)
        } else {
            None
        }
    }
}
