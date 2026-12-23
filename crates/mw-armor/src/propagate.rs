//! 受击格出发的有界局部冲量扩散求解器（S04 / #3579 填充实现）。
//!
//! 按出边相对刚度分流载荷并乘每跳衰减系数，严格遵守规范序与 [`ArmorBudgetConfig`]
//! 的跳数和访问边数预算。
use crate::config::{ArmorBudgetConfig, ArmorTuning};
use crate::state::ArmorState;
use crate::topology::ArmorTopology;
use crate::types::LocalCell;
use std::collections::BTreeMap;

/// 局部冲量扩散输出：按局部格字典序存储的分配载荷。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PropagationOutput {
    /// 各受波及局部格分得的等效载荷向量（载具局部坐标）。
    pub cell_loads: BTreeMap<LocalCell, [f32; 3]>,
    /// 本次扩散实际访问的边数。
    pub visited_edges: usize,
    /// 是否因到达预算上限而截断。
    pub truncated: bool,
}

/// 从受击格执行有界局部冲量扩散 BFS（待 S04 实现）。
#[must_use]
pub fn propagate_impulse(
    _origin: LocalCell,
    _impulse: [f32; 3],
    _topology: &ArmorTopology,
    _state: &ArmorState,
    _budget: &ArmorBudgetConfig,
    _tuning: &ArmorTuning,
) -> PropagationOutput {
    todo!("S04 (#3579) 实现有界局部冲量扩散 BFS")
}
