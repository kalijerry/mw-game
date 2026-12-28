//! 外露表面寄生空气阻力：`F_D = -0.5 * rho_air * |v_rel| * v_rel * C_D * A_proj`。
//!
//! - 仅结算空气介质阻力（水阻暂留 `skin.rs`，待 S05 迁出至 `hydro.rs`）；
//! - 翼面与舵面正面的剖面/诱导/失速阻力已由 [`crate::aero`] 计算，此处跳过以避免重复计算；
//! - 在外露面真实作用点 `r_i` 施力，使阻力中心自然产生俯仰/偏航阻尼力矩。
use crate::body::Frame;
use crate::cell::DIRS;
use crate::hydro::Skin;
use rapier3d::prelude::Vector;

/// 单步内寄生空气阻力速度衰减安全上限，避免极轻低质量体在高密高速下数值反转。
const STABILITY_FRACTION: f32 = 0.90;

/// 施加外露非翼面表面所受的寄生空气阻力。
///
/// 当 `rho_air <= 0.0`（真空维度或超过截断高度）时直接返回零阻力。
pub(crate) fn apply(f: &mut Frame, skin: &Skin, rho_air: f32, wind: Vector, dt: f32) {
    if !rho_air.is_finite() || rho_air <= 0.0 || skin.is_empty() || dt <= 0.0 {
        return;
    }
    let body_rel = f.velocity - wind;
    if body_rel.length_squared() < 1e-6 && f.spin.length_squared() < 1e-6 {
        return;
    }
    let normals: [Vector; 6] =
        DIRS.map(|d| f.turn(Vector::new(d[0] as f32, d[1] as f32, d[2] as f32)));
    let mut windward_count = 0.0f32;
    skin.visit(f, |patch, _| {
        let v_rel = f.velocity_at(f.out(patch.at)) - wind;
        if v_rel.dot(normals[patch.dir as usize]) > 0.0 {
            windward_count += patch.count;
        }
    });
    if windward_count == 0.0 {
        return;
    }
    let share = (dt * windward_count).max(1e-6);
    let mut pushes = Vec::new();
    skin.visit(f, |patch, wet| {
        let p = f.out(patch.at);
        let air_frac = 1.0 - wet;
        if air_frac <= 0.0 {
            return;
        }
        let v_rel = f.velocity_at(p) - wind;
        let v_sq = v_rel.length_squared();
        if v_sq < 1e-6 {
            return;
        }
        let v_mag = v_sq.sqrt();
        let flow_dir = v_rel / v_mag;
        let cos_inc = flow_dir.dot(normals[patch.dir as usize]);
        if cos_inc <= 0.0 {
            return;
        }
        let raw_drag = 0.5 * rho_air * air_frac * v_sq * patch.air_cd * cos_inc;
        let max_drag = patch.count * f.heft(p, flow_dir) * v_mag * STABILITY_FRACTION / share;
        pushes.push((-flow_dir * raw_drag.min(max_drag), p));
    });
    for (force, p) in pushes {
        f.push_drag(force, p);
    }
}
