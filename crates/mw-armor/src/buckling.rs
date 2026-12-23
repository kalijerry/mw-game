//! 欧拉板屈曲校核与初始凹陷几何缺陷折减。
//!
//! 仅使用受限 IEEE-754 基础浮点运算与固定常数 `pi`，按有效无支撑跨距 `L_eff`
//! 与最大残余塑性凹陷计算条带临界屈曲载荷 `P_cr,u`：
//!
//! `P_cr,u = (k_c * pi^2 * D_u * b_s / L_eff^2) * max(gamma_min, 1 - beta * |w^p|_max / t)`
use crate::config::ArmorTuning;
use crate::state::ArmorState;
use crate::types::{ArmorEvent, StripId, StripInfo};

/// 欧拉板屈曲常数 `pi^2`（仅通过编译期 `f32` 乘法生成）。
const PI_SQUARED: f32 = std::f32::consts::PI * std::f32::consts::PI;

/// 单条装甲条带的屈曲校核结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BucklingResult {
    /// 条带标识。
    pub strip_id: StripId,
    /// 经凹陷折减后的临界屈曲承载力 `P_cr,u`。
    pub critical_load: f32,
    /// 触发屈曲的轴向压缩载荷。
    pub applied_load: f32,
    /// 是否发生屈曲失稳。
    pub buckled: bool,
    /// 失稳后转嫁至相邻支撑的溢出载荷。
    pub spillover_load: f32,
}

/// 计算单条条带考虑初始塑性凹陷后的临界屈曲载荷 `P_cr,u`。
///
/// 若几何参数、弯曲刚度、约束系数或调参为非有限或非正值，则返回 `0.0`。
#[must_use]
pub fn critical_buckling_load(
    strip: &StripInfo,
    bending_stiffness_u: f32,
    clamp_factor_kc: f32,
    max_plastic_dent: f32,
    tuning: &ArmorTuning,
) -> f32 {
    let l_eff = strip.effective_span;
    let thickness = strip.thickness;
    let width = strip.width_cells as f32;
    if !is_positive_finite(l_eff)
        || !is_positive_finite(thickness)
        || !is_positive_finite(width)
        || !is_positive_finite(bending_stiffness_u)
        || !is_positive_finite(clamp_factor_kc)
        || !tuning.buckling_imperfection_beta.is_finite()
        || !tuning.buckling_min_factor.is_finite()
    {
        return 0.0;
    }

    let beta = tuning.buckling_imperfection_beta.max(0.0);
    let gamma_min = tuning.buckling_min_factor.clamp(0.0, 1.0);
    let dent_abs = if max_plastic_dent.is_finite() {
        max_plastic_dent.abs()
    } else {
        0.0
    };

    let euler_load = (clamp_factor_kc * PI_SQUARED * bending_stiffness_u * width) / (l_eff * l_eff);
    let defect_ratio = dent_abs / thickness;
    let imperfection_factor = (1.0 - beta * defect_ratio).max(gamma_min);
    let critical = euler_load * imperfection_factor;
    if critical.is_finite() && critical > 0.0 {
        critical
    } else {
        0.0
    }
}

/// 对条带执行轴向压缩载荷校核并输出屈曲判定结果。
///
/// 拉伸载荷（`axial_compression <= 0.0`）不会触发欧拉板屈曲。
#[must_use]
pub fn check_strip_buckling(
    strip: &StripInfo,
    axial_compression: f32,
    bending_stiffness_u: f32,
    clamp_factor_kc: f32,
    max_plastic_dent: f32,
    tuning: &ArmorTuning,
) -> BucklingResult {
    let applied_load = if axial_compression.is_finite() {
        axial_compression.max(0.0)
    } else {
        0.0
    };
    let critical_load = critical_buckling_load(
        strip,
        bending_stiffness_u,
        clamp_factor_kc,
        max_plastic_dent,
        tuning,
    );
    let buckled = applied_load > critical_load;
    let spillover_load = if buckled {
        applied_load - critical_load
    } else {
        0.0
    };

    BucklingResult {
        strip_id: strip.id,
        critical_load,
        applied_load,
        buckled,
        spillover_load,
    }
}

/// 将屈曲失稳状态写入稀疏侧车 `state`，并在首次触发失稳时返回事件。
///
/// 失稳引发的永久褶皱凹陷可由调用方将 `result.spillover_load` 送入凹陷回映模块处理。
pub fn record_strip_buckling(result: BucklingResult, state: &mut ArmorState) -> Option<ArmorEvent> {
    if !result.buckled || state.is_strip_buckled(result.strip_id) {
        return None;
    }
    state.set_strip_buckled(result.strip_id, true);
    Some(ArmorEvent::StripBuckled {
        strip_id: result.strip_id,
        critical_load: result.critical_load,
        applied_load: result.applied_load,
    })
}

fn is_positive_finite(value: f32) -> bool {
    value.is_finite() && value > 0.0
}
