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
use crate::skin::Face;
use crate::tune::Tune;
use mw_physics::MediumSample;
use rapier3d::prelude::Vector;
use std::collections::BTreeSet;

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

/// 施加阿基米德排水浮力与气囊热力浮力，返回本步水动力与稳性诊断读数。
pub(crate) fn apply_buoyancy(
    f: &mut Frame,
    cells: &[HydroCell],
    holds: &[Hold],
    heat: f32,
    med: &MediumSample,
    gravity_vec: Vector,
    flood_mass: f32,
) -> HydroStatus {
    let g_mag = gravity_vec.length();
    let rho_w = med.water_density as f32;
    let gas_cell = gas_lift_per_cell(med, g_mag, heat);
    let up = if g_mag > 1e-6 {
        -gravity_vec / g_mag
    } else {
        Vector::Y
    };
    let (mut total_hold_vol, mut weighted_flood) = (0.0f32, 0.0f32);
    for h in holds {
        if h.gas {
            if gas_cell > 0.0 && !h.cells.is_empty() {
                let sum: Vector = h.cells.iter().copied().sum();
                f.push_buoyancy(
                    up * (gas_cell * h.cells.len() as f32),
                    f.out(sum / h.cells.len() as f32),
                );
            }
        } else {
            total_hold_vol += h.volume();
            weighted_flood += h.flood * h.volume();
        }
    }
    let flood_fraction = if total_hold_vol > 0.0 {
        weighted_flood / total_hold_vol
    } else {
        0.0
    };
    if !f.near_water() || rho_w <= 0.0 {
        return HydroStatus {
            flood_mass,
            flood_fraction,
            ..HydroStatus::default()
        };
    }
    let water = f.water();
    let water_normal = water.normal;
    let local_n = f.un_turn(water_normal).normalize_or(Vector::Y);
    let ext = 0.5 * (local_n.x.abs() + local_n.y.abs() + local_n.z.abs());
    let has_openings = holds.iter().any(|h| !h.gas && !h.openings.is_empty());
    let (mut v_disp, mut cob_moment, mut draft) = (0.0f32, Vector::ZERO, 0.0f32);
    let mut freeboard = f32::INFINITY;
    let mut wp = Waterplane::default();

    for c in cells {
        let p_w = f.out(c.at);
        let d = water.depth(p_w);
        if !d.is_finite() {
            continue;
        }
        let (sub, off_l) = cell_submerged(d, local_n);
        if sub <= 0.0 {
            if c.hull_wall && !has_openings {
                freeboard = freeboard.min(-d + ext);
            }
            continue;
        }
        let wall_dry = if c.hull_wall {
            let h = &holds[c.wall_hold as usize];
            if h.breached {
                1.0 - h.flood
            } else {
                1.0
            }
        } else {
            0.0
        };
        let dv = (c.volume_fraction + (1.0 - c.volume_fraction) * wall_dry) * sub;
        v_disp += dv;
        cob_moment += (p_w + f.turn(off_l)) * dv;
        draft = draft.max(d + ext);
        if sub < 1.0 || d <= ext + 0.02 {
            wp.add(c.at);
        }
    }
    let (mut cavity_air_sub, mut fs_t, mut fs_l) = (0.0f32, 0.0f32, 0.0f32);
    for h in holds.iter().filter(|h| !h.gas) {
        let mut hold_sub = 0.0f32;
        for &c_at in &h.cells {
            let p_w = f.out(c_at);
            let d = water.depth(p_w);
            if !d.is_finite() {
                continue;
            }
            let (sub, off_l) = cell_submerged(d, local_n);
            if sub <= 0.0 {
                continue;
            }
            hold_sub += sub;
            v_disp += sub;
            cob_moment += (p_w + f.turn(off_l)) * sub;
            if sub < 1.0 || d <= ext + 0.02 {
                wp.add(c_at);
            }
        }
        cavity_air_sub += (hold_sub - h.flood * h.volume()).max(0.0);
        fs_t += h.free_surface_i.0;
        fs_l += h.free_surface_i.1;
        for &op in &h.openings {
            freeboard = freeboard.min(-water.depth(f.out(op)));
        }
    }
    let freeboard = if freeboard.is_finite() {
        freeboard
    } else {
        0.0
    };
    if v_disp <= 1e-6 {
        return HydroStatus {
            draft,
            freeboard,
            flood_mass,
            flood_fraction,
            ..HydroStatus::default()
        };
    }
    let cob = cob_moment / v_disp;
    f.push_buoyancy(-gravity_vec * (rho_w * v_disp), cob);
    let (i_wp_t, i_wp_l) = wp.moments();
    let kb_minus_kg = (cob - f.center).dot(water_normal);
    HydroStatus {
        draft,
        freeboard,
        displacement: v_disp,
        buoyancy_center: cob.into(),
        gm_transverse: kb_minus_kg + (i_wp_t - fs_t) / v_disp,
        gm_longitudinal: kb_minus_kg + (i_wp_l - fs_l) / v_disp,
        cavity_air_submerged: cavity_air_sub,
        flood_mass,
        flood_fraction,
    }
}

/// 施加方向性水动力阻力（法向压差阻 + 切向表面摩阻 + 龙骨侧向抗横漂）。
pub(crate) fn apply_water_drag(
    f: &mut Frame,
    faces: &[Face],
    rho_water: f32,
    dt: f32,
    tune: &Tune,
) {
    if !f.near_water() || rho_water <= 0.0 || dt <= 0.0 || faces.is_empty() {
        return;
    }
    if f.velocity.length_squared() < 1e-5 && f.spin.length_squared() < 1e-5 {
        return;
    }
    let normals: [Vector; 6] =
        DIRS.map(|d| f.turn(Vector::new(d[0] as f32, d[1] as f32, d[2] as f32)));
    let wet_count = faces
        .iter()
        .filter(|face| !face.broad_foil && f.wet(f.out(face.at)) > 0.0)
        .count();
    if wet_count == 0 {
        return;
    }
    let share = (dt * wet_count as f32).max(1e-6);
    for face in faces {
        // 舵面/翼面宽面由 `aero.rs` 按水密度结算水动力升阻与偏航力矩，此处跳过避免重复计算。
        if face.broad_foil {
            continue;
        }
        let p = f.out(face.at);
        let wet = f.wet(p);
        if wet <= 0.0 {
            continue;
        }
        let v_rel = f.velocity_at(p);
        if v_rel.length_squared() < 1e-6 {
            continue;
        }
        let n = normals[face.dir as usize];
        let lat = if face.dir / 2 == 0 {
            KEEL_LATERAL_GAIN
        } else {
            1.0
        };
        let into = v_rel.dot(n);
        if into > 0.0 {
            let cd = face.drag_coeff.max(0.1) * lat;
            let mag = 0.5 * rho_water * wet * cd * into * into + tune.water_damp * wet * into * lat;
            let cap = f.heft(p, n) * into * DRAG_STABILITY_FRACTION / share;
            f.push_drag(n * -(mag * face.area).min(cap), p);
        }
        let v_tan = v_rel - n * into;
        let vt = v_tan.length();
        if vt > 1e-4 {
            let tan_dir = v_tan / vt;
            let mag = 0.5 * rho_water * wet * SKIN_FRICTION_CD * vt * vt
                + tune.water_damp * 0.25 * wet * vt;
            let cap = f.heft(p, tan_dir) * vt * DRAG_STABILITY_FRACTION / share;
            f.push_drag(tan_dir * -(mag * face.area).min(cap), p);
        }
    }
}
