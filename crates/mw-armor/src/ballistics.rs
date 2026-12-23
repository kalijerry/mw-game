//! 载具局部弹道命中、斜置等效厚度、跳弹/穿透/层裂判定（S06 / #3581 填充实现）。
//!
//! 入射余弦优先读取侧车 `ArmorState` 中的偏移法线 `n'`，禁用平台差异三角函数。
use crate::config::ArmorTuning;
use crate::shell::{DecomposedLoad, ShellImpact};
use crate::state::ArmorState;
use crate::topology::ArmorTopology;
use crate::types::LocalCell;

/// 单次局部弹道命中解算结果。
#[derive(Clone, Debug, PartialEq)]
pub struct HitOutcome {
    /// 命中的局部格。
    pub cell: LocalCell,
    /// 载具局部精确命中点。
    pub at_local: [f32; 3],
    /// 实际使用的表面单位法线（已考虑偏移法线 `n'`）。
    pub hit_normal: [f32; 3],
    /// 入射角余弦 `|v_in · n'|`。
    pub incidence_cos: f32,
    /// 斜置等效视线厚度 `t_eff = t / cos_theta`。
    pub effective_thickness: f32,
    /// 是否发生跳弹。
    pub ricochet: bool,
    /// 是否击穿装甲。
    pub penetrated: bool,
    /// 是否产生背面层裂。
    pub spalled: bool,
    /// 拟注入后续求解流程的局部载荷清单。
    pub loads: Vec<DecomposedLoad>,
}

/// 执行载具局部弹道命中判定与载荷生成（待 S06 实现）。
#[must_use]
pub fn resolve_ballistic_hit(
    _impact: &ShellImpact,
    _center_of_mass: [f32; 3],
    _topology: &ArmorTopology,
    _state: &ArmorState,
    _tuning: &ArmorTuning,
) -> Option<HitOutcome> {
    todo!("S06 (#3581) 实现载具局部弹道命中解算")
}
