//! 弹塑性凹陷回映、量化存储与偏移法线计算。
//!
//! 根据法向载荷、等效刚度与屈服/硬化参数执行弹塑性回映，将量化塑性凹陷与累计塑性
//! 应变稀疏写回 [`ArmorState`]，并支持基于邻域差分梯度的纯查询偏移法线计算。
use crate::config::ArmorTuning;
use crate::state::{ArmorState, CellDamage};
use crate::types::{ArmorEvent, LocalCell};
use mw_physics::MAX_PLASTIC_DENT_RATIO;

/// 单格弹塑性回映的材料与几何参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DentParams {
    /// 等效法向刚度 `k_eff`（须为正有限数）。
    pub k_eff: f32,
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

/// 执行单格弹塑性凹陷回映并写回 `state`。
///
/// 弹性区内（`|k_eff * w_e_trial| <= F_y + H * |w^p|`）载荷卸载后残余塑性凹陷保持不变；
/// 超过当前屈服面后按各向同性硬化斜率 `H` 更新不可逆塑性凹陷，并硬限幅在
/// `[-w_max, +w_max]`（其中 `w_max <= MAX_PLASTIC_DENT_RATIO * cell_size`）。
pub fn apply_dent_return(
    cell: LocalCell,
    normal_load: f32,
    params: DentParams,
    state: &mut ArmorState,
    tuning: &ArmorTuning,
) -> (DentReturn, Option<ArmorEvent>) {
    let existing = state.cell_damage(cell).copied().unwrap_or_default();
    let quant_scale = if tuning.dent_quant_scale.is_finite() && tuning.dent_quant_scale > 0.0 {
        tuning.dent_quant_scale
    } else {
        1.0
    };
    let cell_size = if params.cell_size.is_finite() && params.cell_size > 0.0 {
        params.cell_size
    } else {
        0.0
    };
    let prev_dent = decode_dent(existing.dent_q, cell_size, quant_scale);
    let prev_strain = f32::from(existing.strain_q) / quant_scale;

    if cell_size <= 0.0
        || !normal_load.is_finite()
        || !params.k_eff.is_finite()
        || params.k_eff <= 0.0
        || !params.yield_threshold.is_finite()
        || !params.hardening_slope.is_finite()
        || params.hardening_slope < 0.0
    {
        return (
            DentReturn {
                plastic_dent: prev_dent,
                dent_q: existing.dent_q,
                plastic_strain: prev_strain,
                yielded: false,
            },
            None,
        );
    }

    let max_ratio = sanitize_max_dent_ratio(params.max_dent_ratio, tuning.max_plastic_dent_ratio);
    let w_max = max_ratio * cell_size;
    let yield_surface = params.yield_threshold.max(0.0) + params.hardening_slope * prev_dent.abs();
    let trial_w_e = normal_load / params.k_eff;
    let trial_force_abs = (params.k_eff * trial_w_e).abs();

    if trial_force_abs <= yield_surface {
        return (
            DentReturn {
                plastic_dent: prev_dent,
                dent_q: existing.dent_q,
                plastic_strain: prev_strain,
                yielded: false,
            },
            None,
        );
    }

    let sign = if trial_w_e >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let excess = trial_force_abs - yield_surface;
    let delta_wp = sign * (excess / (params.k_eff + params.hardening_slope));
    let new_dent = (prev_dent + delta_wp).max(-w_max).min(w_max);
    let new_strain = prev_strain + (new_dent - prev_dent).abs() / cell_size;
    let new_dent_q = quantize_dent(new_dent, cell_size, quant_scale);
    let new_strain_q = quantize_strain(new_strain, quant_scale);

    state.set_cell_damage(
        cell,
        CellDamage {
            dent_q: new_dent_q,
            strain_q: new_strain_q,
            normal_offset: existing.normal_offset,
        },
    );

    let event = if new_dent_q != existing.dent_q {
        Some(ArmorEvent::DentChanged {
            cell,
            dent_q: new_dent_q,
        })
    } else {
        None
    };

    (
        DentReturn {
            plastic_dent: new_dent,
            dent_q: new_dent_q,
            plastic_strain: new_strain,
            yielded: true,
        },
        event,
    )
}

/// 基于邻域凹陷差分梯度计算局部偏移单位法线 `n'`（纯查询，不修改 `state`）。
///
/// 按右手参数曲面法线推导：`n' = normalize(n - grad(w^p))`，其中 `grad(w^p)` 仅在
/// 与 `base_normal` 正交的两个切平面基轴上通过中心差分求取。
#[must_use]
pub fn compute_offset_normal(
    cell: LocalCell,
    base_normal: [i8; 3],
    cell_size: f32,
    state: &ArmorState,
    tuning: &ArmorTuning,
) -> [f32; 3] {
    let base = [
        f32::from(base_normal[0]),
        f32::from(base_normal[1]),
        f32::from(base_normal[2]),
    ];
    let base_len = (base[0] * base[0] + base[1] * base[1] + base[2] * base[2]).sqrt();
    if !base_len.is_finite() || base_len <= 0.0 {
        return [0.0, 1.0, 0.0];
    }
    let unit_base = [base[0] / base_len, base[1] / base_len, base[2] / base_len];

    if !cell_size.is_finite()
        || cell_size <= 0.0
        || !tuning.dent_quant_scale.is_finite()
        || tuning.dent_quant_scale <= 0.0
    {
        return unit_base;
    }

    let quant_scale = tuning.dent_quant_scale;
    let w_center = decode_dent(state.dent_q(cell), cell_size, quant_scale);
    let span = 2.0 * cell_size;
    let mut grad = [0.0_f32; 3];

    for axis in 0..3 {
        if base_normal[axis] != 0 {
            continue;
        }
        let w_pos = cell[axis].checked_add(1).map_or(w_center, |c| {
            let mut nb = cell;
            nb[axis] = c;
            decode_dent(state.dent_q(nb), cell_size, quant_scale)
        });
        let w_neg = cell[axis].checked_sub(1).map_or(w_center, |c| {
            let mut nb = cell;
            nb[axis] = c;
            decode_dent(state.dent_q(nb), cell_size, quant_scale)
        });
        grad[axis] = (w_pos - w_neg) / span;
    }

    let raw = [
        unit_base[0] - grad[0],
        unit_base[1] - grad[1],
        unit_base[2] - grad[2],
    ];
    let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt();
    if len.is_finite() && len > 0.0 {
        [raw[0] / len, raw[1] / len, raw[2] / len]
    } else {
        unit_base
    }
}

fn sanitize_max_dent_ratio(requested: f32, tuning_max: f32) -> f32 {
    let req = if requested.is_finite() {
        requested.max(0.0)
    } else {
        0.0
    };
    let tun = if tuning_max.is_finite() {
        tuning_max.max(0.0)
    } else {
        MAX_PLASTIC_DENT_RATIO
    };
    req.min(tun).min(MAX_PLASTIC_DENT_RATIO)
}

fn decode_dent(dent_q: i16, cell_size: f32, quant_scale: f32) -> f32 {
    (f32::from(dent_q) / quant_scale) * cell_size
}

fn quantize_dent(dent: f32, cell_size: f32, quant_scale: f32) -> i16 {
    let scaled = (dent / cell_size) * quant_scale;
    let rounded = if scaled >= 0.0 {
        scaled + 0.5
    } else {
        scaled - 0.5
    };
    let clamped = rounded.max(-(i16::MAX as f32)).min(i16::MAX as f32);
    clamped as i16
}

fn quantize_strain(strain: f32, quant_scale: f32) -> u16 {
    let scaled = strain * quant_scale;
    let rounded = (scaled + 0.5).max(0.0).min(f32::from(u16::MAX));
    rounded as u16
}
