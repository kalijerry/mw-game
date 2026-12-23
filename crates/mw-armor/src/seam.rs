//! 混合模式（Mode I/II/III）接缝应力交互准则与不可逆损伤累计。
//!
//! 二次应力交互准则仅使用受限 IEEE-754 基础浮点（`+ - * / sqrt min max abs`），
//! 禁用 `powf` 与超越函数。法向受压（`force_v < 0`）闭合接缝，不驱动 Mode I 张开失效。
use crate::config::ArmorTuning;
use crate::state::ArmorState;
use crate::types::{ArmorEvent, SeamEdge};

/// 作用于单条接缝的局部载荷分解。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeamLoad {
    /// 横向法向力 `F_v`（正为张开，负为受压闭合不驱动张开失效）。
    pub force_v: f32,
    /// 沿条轴弯矩 `M_u`（用于剥离弯曲应力）。
    pub moment_u: f32,
    /// 滑移剪切力 `F_u`（Mode II）。
    pub shear_u: f32,
    /// 面外撕裂剪力 `F_n`（Mode III）。
    pub shear_n: f32,
}

/// 单条接缝的混合模式临界应力与损伤推进参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeamStrength {
    /// Mode I 临界张开/剥离应力 `sigma_{I,c}`（须为正有限数）。
    pub sigma_i_c: f32,
    /// Mode II 临界滑移剪应力 `tau_{II,c}`（须为正有限数）。
    pub tau_ii_c: f32,
    /// Mode III 临界面外撕裂剪应力 `tau_{III,c}`（须为正有限数）。
    pub tau_iii_c: f32,
    /// 超阈值后的损伤累计速率系数 `lambda`（须为正有限数）。
    pub damage_rate: f32,
}

impl Default for SeamStrength {
    fn default() -> Self {
        Self {
            sigma_i_c: 1.0,
            tau_ii_c: 1.0,
            tau_iii_c: 1.0,
            damage_rate: 0.50,
        }
    }
}

/// 按规范几何分解后的三模式接缝应力分量。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeamStresses {
    /// Mode I 张开 + 剥离弯曲叠加应力 `sigma_I`。
    pub mode_i: f32,
    /// Mode II 面内滑移剪应力 `tau_{II}`。
    pub mode_ii: f32,
    /// Mode III 面外撕裂剪应力 `tau_{III}`。
    pub mode_iii: f32,
}

/// 计算单条接缝的 Mode I / II / III 名义应力分量。
///
/// 法向受压（`load.force_v < 0`）时，张开项被 `max(0, F_v / (l_s * t))` 截断为 `0`，
/// 仅保留剥离弯矩 `6 * |M_u| / (l_s * t^2)` 与剪切分量。
/// 若几何尺寸或载荷分量非有限/非正，返回全零以避免 `NaN` 污染。
#[must_use]
pub fn seam_mode_stresses(edge: &SeamEdge, load: SeamLoad) -> SeamStresses {
    if !valid_positive(edge.length)
        || !valid_positive(edge.thickness)
        || !load.force_v.is_finite()
        || !load.moment_u.is_finite()
        || !load.shear_u.is_finite()
        || !load.shear_n.is_finite()
    {
        return SeamStresses::default();
    }
    let area = edge.length * edge.thickness;
    let section = area * edge.thickness;
    if !valid_positive(area) || !valid_positive(section) {
        return SeamStresses::default();
    }
    let opening = (load.force_v / area).max(0.0);
    let peel = (6.0 * load.moment_u.abs()) / section;
    SeamStresses {
        mode_i: opening + peel,
        mode_ii: load.shear_u.abs() / area,
        mode_iii: load.shear_n.abs() / area,
    }
}

/// 计算单条接缝在默认临界应力下的混合模式失效准则值 `Phi_seam`。
#[must_use]
pub fn seam_failure_index(edge: &SeamEdge, load: SeamLoad, effective_efficiency: f32) -> f32 {
    seam_failure_index_with_strength(edge, load, effective_efficiency, SeamStrength::default())
}

/// 计算单条接缝在指定临界应力参数下的混合模式二次应力交互准则值 `Phi_seam`。
///
/// 公式：`(sigma_I / (eta * sigma_Ic))^2 + (tau_II / (eta * tau_IIc))^2 + (tau_III / (eta * tau_IIIc))^2`。
#[must_use]
pub fn seam_failure_index_with_strength(
    edge: &SeamEdge,
    load: SeamLoad,
    effective_efficiency: f32,
    strength: SeamStrength,
) -> f32 {
    if !valid_positive(effective_efficiency)
        || !valid_positive(strength.sigma_i_c)
        || !valid_positive(strength.tau_ii_c)
        || !valid_positive(strength.tau_iii_c)
    {
        return 0.0;
    }
    let eta = effective_efficiency.min(1.0);
    let s = seam_mode_stresses(edge, load);
    let r1 = s.mode_i / (eta * strength.sigma_i_c);
    let r2 = s.mode_ii / (eta * strength.tau_ii_c);
    let r3 = s.mode_iii / (eta * strength.tau_iii_c);
    let phi = r1 * r1 + r2 * r2 + r3 * r3;
    if phi.is_finite() {
        phi
    } else {
        0.0
    }
}

/// 使用默认临界应力参数累计接缝不可逆损伤并在达到上限时标记断开。
///
/// 若接缝存在战地焊接覆盖效率，则优先采用 [`ArmorState::seam_efficiency_override`]。
pub fn accumulate_seam_damage(
    edge: &SeamEdge,
    load: SeamLoad,
    state: &mut ArmorState,
    tuning: &ArmorTuning,
) -> Option<ArmorEvent> {
    accumulate_seam_damage_with_strength(edge, load, state, tuning, SeamStrength::default())
}

/// 使用指定临界应力参数累计接缝不可逆损伤并在达到上限时标记断开。
///
/// 当 `Phi_seam > tuning.seam_damage_threshold` 时按
/// `D_e <- min(1, D_e + lambda * (sqrt(Phi_seam) - sqrt(Phi_0)))` 不可逆累加。
/// 已断开接缝或未超过耐久阈值时返回 `None`。
pub fn accumulate_seam_damage_with_strength(
    edge: &SeamEdge,
    load: SeamLoad,
    state: &mut ArmorState,
    tuning: &ArmorTuning,
    strength: SeamStrength,
) -> Option<ArmorEvent> {
    if state.is_seam_severed(edge.id)
        || tuning.damage_quant_max == 0
        || !valid_positive(tuning.seam_damage_threshold)
        || !valid_positive(strength.damage_rate)
    {
        return None;
    }
    let eta = state
        .seam_efficiency_override(edge.id)
        .unwrap_or(edge.efficiency);
    let phi = seam_failure_index_with_strength(edge, load, eta, strength);
    let threshold = tuning.seam_damage_threshold;
    if phi <= threshold {
        return None;
    }

    let q_max = tuning.damage_quant_max;
    let q_max_f = f32::from(q_max);
    let prev_q = state.seam_damage_q(edge.id).min(q_max);
    let d_prev = f32::from(prev_q) / q_max_f;
    let delta_d = strength.damage_rate * (phi.sqrt() - threshold.sqrt());
    if !delta_d.is_finite() || delta_d <= 0.0 {
        return None;
    }

    let d_new = (d_prev + delta_d).min(1.0);
    let raw_q = (d_new * q_max_f + 0.5).clamp(0.0, q_max_f) as u16;
    let new_q = raw_q.max(prev_q);
    if d_new >= 1.0 || new_q >= q_max {
        state.set_seam_damage_q(edge.id, q_max);
        state.mark_seam_severed(edge.id);
        return Some(ArmorEvent::SeamSevered { seam_id: edge.id });
    }
    if new_q > prev_q {
        state.set_seam_damage_q(edge.id, new_q);
        return Some(ArmorEvent::SeamDamaged {
            seam_id: edge.id,
            damage_q: new_q,
        });
    }
    None
}

fn valid_positive(value: f32) -> bool {
    value.is_finite() && value > 0.0
}
