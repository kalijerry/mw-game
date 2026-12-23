//! 库网终端内 BOM 工单派发预演与确认弹窗的纯数据模型。

use mw_items::bom::BomDispatchPlan;

/// 单项原料在工单预演中的消耗/缺口/产出行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DispatchRow {
    pub item: u32,
    pub used: u64,
    pub missing: u64,
    pub made: u64,
}

/// 单个可派单目标经 `mw-vault::plan::expand` 预演后的明细。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispatchTargetPreview {
    pub item_key: String,
    pub item: u32,
    pub qty: u64,
    pub ready: bool,
    pub rows: Vec<DispatchRow>,
}

/// 完整的库网工单派发确认弹窗数据。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VaultDispatchPreview {
    pub targets: Vec<DispatchTargetPreview>,
    pub local_steps: Vec<(String, u32)>,
    pub missing_patterns: Vec<String>,
}

impl VaultDispatchPreview {
    /// 可立即确认开工的 `(item_key, qty)` 列表（仅包含 `Plan::confirmable()` 通过的项）。
    pub fn confirmable_targets(&self) -> Vec<(String, u64)> {
        self.targets
            .iter()
            .filter(|t| t.ready && t.qty > 0)
            .map(|t| (t.item_key.clone(), t.qty))
            .collect()
    }
}

/// 库网终端持有的工单派发状态与弹窗。
#[derive(Clone, Debug, Default)]
pub struct VaultOrderDispatch {
    pub plan: Option<BomDispatchPlan>,
    pub modal: Option<VaultDispatchPreview>,
}
