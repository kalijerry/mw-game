//! 接缝断开后的定向重分配与拉链式撕裂队列推进（S05 / #3580 填充实现）。
//!
//! 沿条带主轴向前传导撕裂前沿，遇自动正交叠层/相交板材锚点或战地补丁锚点即止裂，
//! 并严格受 [`ArmorBudgetConfig::max_seams_severed_per_step`] 限制。
use crate::config::ArmorBudgetConfig;
use crate::state::ArmorState;
use crate::topology::ArmorTopology;
use crate::types::ArmorEvent;

/// 单步推进拉链式撕裂队列并输出产生的断开/止裂事件（待 S05 实现）。
pub fn step_unzip_queue(
    _topology: &ArmorTopology,
    _state: &mut ArmorState,
    _budget: &ArmorBudgetConfig,
) -> Vec<ArmorEvent> {
    todo!("S05 (#3580) 实现拉链式撕裂与自动止裂推进")
}
