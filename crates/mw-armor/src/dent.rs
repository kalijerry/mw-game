//! 弹塑性凹陷回映、量化存储与偏移法线计算（S04 / #3579 填充实现）。
//!
//! 根据载荷与屈服/硬化参数更新稀疏侧车 `ArmorState` 中的量化塑性凹陷与邻域梯度法线。
use crate::config::ArmorTuning;
use crate::state::ArmorState;
use crate::types::{ArmorEvent, LocalCell};

/// 单格弹塑性回映的材料与几何参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DentParams {
    /// 等效屈服阈值 `F_y`。
    pub yield_threshold: f32,
    /// 各向同性硬化斜率 `H`。
    pub hardening_slope: f32,
    /// 最大塑性凹陷比例（相对单格尺寸）。
    pub max_dent_ratio: f32,
    /// 单格尺寸（单位：格）。
    pub cell_size: f32,
}

/// 单格弹塑性回映结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DentReturn {
    /// 回映后的残余塑性凹陷 `w^p`（已限幅在 `[-w_max, +w_max]`）。
    pub plastic_dent: f32,
    /// 回映后的量化凹陷值。
    pub dent_q: i16,
    /// 更新后的等效累计塑性应变。
    pub plastic_strain: f32,
    /// 是否超过屈服阈值并产生不可逆塑性变形。
    pub yielded: bool,
}

/// 执行单格弹塑性凹陷回映并写回 `state`（待 S04 实现）。
pub fn apply_dent_return(
    _cell: LocalCell,
    _normal_load: f32,
    _params: DentParams,
    _state: &mut ArmorState,
    _tuning: &ArmorTuning,
) -> (DentReturn, Option<ArmorEvent>) {
    todo!("S04 (#3579) 实现弹塑性凹陷回映")
}

/// 基于邻域凹陷差分梯度计算并写回局部偏移单位法线 `n'`（待 S04 实现）。
#[must_use]
pub fn compute_offset_normal(
    _cell: LocalCell,
    _base_normal: [i8; 3],
    _cell_size: f32,
    _state: &ArmorState,
    _tuning: &ArmorTuning,
) -> [f32; 3] {
    todo!("S04 (#3579) 实现偏移单位法线计算")
}
