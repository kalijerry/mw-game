//! 阿基米德排水浮力、初稳心高 `GM` 与方向性水动力阻力。
//!
//! 遵循决策 0013 §5.5：
//! - 严格区分实心方块排水（`volume_fraction * submerged`）与水密船壳排水（内腔与水密壳壁排开体积）；
//! - 浮力 `F_b = -rho_water * V_disp * g` 精确作用于实时浸没体积形心 `CoB`，自然产生扶正/倾覆力矩；
//! - 阻力拆分为法向形状压差阻力、切向表面摩阻与龙骨侧向抗横漂阻力；舵面力矩由 `aero.rs` 结算避免重复。
use crate::body::Frame;
use crate::cell::DIRS;
use crate::flood::Hold;
use crate::hydro_geom::{cell_submerged, HydroCell};
use crate::propulsion::gas_lift_per_cell;
use crate::tune::Tune;
pub(crate) use bulk::HydroCells;
use mw_physics::MediumSample;
use rapier3d::prelude::Vector;
use std::collections::BTreeSet;
mod bulk;
mod buoyancy;
mod drag;
mod faces;
mod tree;
pub(crate) use buoyancy::apply_buoyancy;
pub(crate) use drag::apply_water_drag;
pub(crate) use faces::Skin;

/// 水动力切向表面摩阻系数（相对法向压差阻力）。
const SKIN_FRICTION_CD: f32 = 0.08;
/// 龙骨/舷侧抗横漂侧向阻力倍率（抑制横向 leeway 滑移）。
const KEEL_LATERAL_GAIN: f32 = 2.6;
/// 单步水阻速度衰减安全上限，避免极轻载具数值反转。
const DRAG_STABILITY_FRACTION: f32 = 0.85;

/// 水动力与静稳性诊断读数（供遥测、调试与测试使用）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HydroStatus {
    /// 实时吃水深度（格，最低浸没点到局地水面的距离）。
    pub draft: f32,
    /// 实时干舷高度（格，最低舷缘开口到局地水面的距离；负值表示没顶）。
    pub freeboard: f32,
    /// 当前排水总体积（格³）。
    pub displacement: f32,
    /// 当前浮心世界坐标（格）。
    pub buoyancy_center: [f32; 3],
    /// 横向初稳心高 `GM_T = KB + BM_T - KG - ΔGM_fs_T`（格；正值扶正，负值倾覆）。
    pub gm_transverse: f32,
    /// 纵向初稳心高 `GM_L = KB + BM_L - KG - ΔGM_fs_L`（格）。
    pub gm_longitudinal: f32,
    /// 未进水的水密内腔水下空气体积（格³）。
    pub cavity_air_submerged: f32,
    /// 当前进水总质量（项目质量单位）。
    pub flood_mass: f32,
    /// 舱室按容积加权的平均进水率（`0.0..=1.0`）。
    pub flood_fraction: f32,
}

#[derive(Default)]
struct Waterplane {
    pts: BTreeSet<(i32, i32)>,
    area: f32,
    sx: f32,
    sz: f32,
    sxx: f32,
    szz: f32,
}

impl Waterplane {
    fn add(&mut self, p_local: Vector) {
        let key = (p_local.x.floor() as i32, p_local.z.floor() as i32);
        if self.pts.insert(key) {
            self.area += 1.0;
            self.sx += p_local.x;
            self.sz += p_local.z;
            self.sxx += p_local.x * p_local.x + 1.0 / 12.0;
            self.szz += p_local.z * p_local.z + 1.0 / 12.0;
        }
    }

    fn moments(&self) -> (f32, f32) {
        if self.area <= 0.0 {
            return (0.0, 0.0);
        }
        let (mx, mz) = (self.sx / self.area, self.sz / self.area);
        (
            (self.sxx - self.area * mx * mx).max(0.0),
            (self.szz - self.area * mz * mz).max(0.0),
        )
    }
}

#[cfg(test)]
mod bulk_tests;
