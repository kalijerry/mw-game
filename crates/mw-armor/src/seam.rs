//! 混合模式（Mode I/II/III）接缝应力交互准则与不可逆损伤累计（S05 / #3580 填充实现）。
//!
//! 二次应力交互准则仅使用受限 IEEE-754 基础浮点（`x * x` 与 `sqrt`），禁用 `powf`。
use crate::config::ArmorTuning;
use crate::state::ArmorState;
use crate::types::{ArmorEvent, SeamEdge};

/// 作用于单条接缝的局部载荷分解。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeamLoad {
    /// 横向法向力 `F_v`（正为张开，负为受压闭合不驱动张开失效）。
    pub force_v: f32,
    /// 沿条轴弯矩 `M_u`（用于剥离应力）。
    pub moment_u: f32,
    /// 滑移剪切力 `F_u`（Mode II）。
    pub shear_u: f32,
    /// 面外撕裂剪力 `F_n`（Mode III）。
    pub shear_n: f32,
}

/// 计算单条接缝的混合模式失效准则值 `Phi_seam`（待 S05 实现）。
#[must_use]
pub fn seam_failure_index(_edge: &SeamEdge, _load: SeamLoad, _effective_efficiency: f32) -> f32 {
    todo!("S05 (#3580) 实现 Mode I/II/III 二次应力交互准则")
}

/// 累计接缝不可逆损伤并在达到阈值时标记断开（待 S05 实现）。
pub fn accumulate_seam_damage(
    _edge: &SeamEdge,
    _load: SeamLoad,
    _state: &mut ArmorState,
    _tuning: &ArmorTuning,
) -> Option<ArmorEvent> {
    todo!("S05 (#3580) 实现接缝损伤累计")
}
