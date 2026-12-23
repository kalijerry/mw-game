//! 结构环断开时的确定性连通分量拆分（S05 / #3580 填充实现）。
//!
//! 当接缝断裂可能打破闭合结构环时执行确定性 BFS，输出按字典序排序的脱离碎片清单。
use crate::config::ArmorBudgetConfig;
use crate::state::ArmorState;
use crate::topology::ArmorTopology;
use crate::types::LocalCell;

/// 检测脱离主载具组件的独立碎片格集合（待 S05 实现）。
#[must_use]
pub fn find_detached_fragments(
    _root_cell: LocalCell,
    _topology: &ArmorTopology,
    _state: &ArmorState,
    _budget: &ArmorBudgetConfig,
) -> Vec<Vec<LocalCell>> {
    todo!("S05 (#3580) 实现确定性连通分量拆分")
}
