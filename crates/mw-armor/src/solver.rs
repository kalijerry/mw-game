//! 载具各向异性装甲 `120 Hz` 事件驱动求解主循环编排（S08 / #3583 填充实现）。
//!
//! 休眠态载具仅做活跃位检查实现零开销跳过；活跃时依次编排弹道命中、局部传播、
//! 屈曲与凹陷回映、接缝损伤、拉链撕裂队列及结构环拆分检查。
use crate::config::{ArmorBudgetConfig, ArmorTuning};
use crate::shell::ShellImpact;
use crate::state::ArmorState;
use crate::topology::ArmorTopology;
use crate::types::{ArmorEvent, LocalCell};

/// 单固定物理步求解上下文。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepContext {
    /// 固定物理步长（秒，如 `1.0 / 120.0`）。
    pub dt: f32,
    /// 用于连通分量拆分判断的主载具锚点格（如驾驶座格）。
    pub root_cell: LocalCell,
    /// 载具局部质心位置。
    pub center_of_mass: [f32; 3],
}

/// 单固定物理步求解结果摘要。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepReport {
    /// 本步产生的确定性装甲事件。
    pub events: Vec<ArmorEvent>,
    /// 本步是否因载具处于休眠态而直接跳过。
    pub skipped_dormant: bool,
    /// 本步分离出的独立碎片组件列表。
    pub detached_fragments: Vec<Vec<LocalCell>>,
}

/// 载具各向异性装甲求解主循环入口（无状态编排器）。
#[derive(Clone, Copy, Debug, Default)]
pub struct ArmorSolver;

impl ArmorSolver {
    /// 推进单辆载具一个固定物理步（待 S08 实现）。
    pub fn step(
        _ctx: StepContext,
        _state: &mut ArmorState,
        _topology: &ArmorTopology,
        _pending_hits: &[ShellImpact],
        _budget: &ArmorBudgetConfig,
        _tuning: &ArmorTuning,
    ) -> StepReport {
        todo!("S08 (#3583) 实现 120 Hz 事件驱动求解主循环")
    }
}
