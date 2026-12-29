//! 掉落物撞面弹性回弹、受压接触探测与脉冲累积。
//!
//! 在扫掠撞面瞬间按命中格材质配对求解法向恢复，并以 `|=` 置 `FLAG_BOUNCED`、以 `.max()`
//! 累积峰值 `impact_speed`；同时复用同一套贴面探测几何供休眠支撑复检与接地求解使用。

use crate::drops::ItemDrop;
use crate::env::DropEnv;
use crate::motion_state::{DropMotionState, FLAG_BOUNCED};
use crate::physics::{dot3, Field, FACE_EPS, RADIUS};
use crate::shape::{probe_hit, sweep_axis, SweepHit};
use mw_coord::Coord;
use mw_physics::contact::{normal_load_from_accel, resolve_material_pair};
use mw_physics::{MaterialDef, MaterialId};

/// 贴面接触探测距离（格）。
const CONTACT_PROBE: f32 = 1e-3;

/// 触发法向弹性回弹的最小法向撞击速率（格/秒），避免贴地微颤反复起跳。
pub(crate) const RESTITUTION_MIN_SPEED: f32 = 0.8;

/// 单轴受压接触面信息。
pub(crate) struct FaceContact {
    pub(crate) normal: [f64; 3],
    pub(crate) load: f32,
    pub(crate) effective: MaterialDef,
    pub(crate) mat_id: MaterialId,
}

fn resolve_cell_material(
    field: &dyn Field,
    cell: [Coord; 3],
    env: &DropEnv,
) -> (MaterialId, MaterialDef) {
    let mat_id = field.material_id(cell);
    let mat_def = field.material(cell);
    let effective = resolve_material_pair(
        &env.drop_material_id,
        env.drop_material,
        &mat_id,
        mat_def,
        &env.overrides,
    )
    .unwrap_or(mat_def);
    (mat_id, effective)
}

/// 构造沿 `axis` 方向、面向 `sign`（`-1.0` 或 `1.0`）的贴面探测盒。
pub(crate) fn face_probe_bounds(pos: [f64; 3], axis: usize, sign: f32) -> ([f64; 3], [f64; 3]) {
    let corner = f64::from(RADIUS - FACE_EPS);
    let reach = f64::from(RADIUS + CONTACT_PROBE);
    let mut p_min = [pos[0] - corner, pos[1] - corner, pos[2] - corner];
    let mut p_max = [pos[0] + corner, pos[1] + corner, pos[2] + corner];
    if sign < 0.0 {
        p_min[axis] = pos[axis] - reach;
        p_max[axis] = pos[axis] - corner;
    } else {
        p_min[axis] = pos[axis] + corner;
        p_max[axis] = pos[axis] + reach;
    }
    (p_min, p_max)
}

/// 收集当前受重力或参考系加速度压向支撑面的接触列表。
pub(crate) fn find_compressed_contacts(
    pos: [f64; 3],
    v_rel: [f64; 3],
    accel: [f32; 3],
    mass: f32,
    field: &dyn Field,
    env: &DropEnv,
) -> Vec<FaceContact> {
    let mut out = Vec::new();
    for axis in 0..3 {
        for sign in [-1.0f32, 1.0f32] {
            let mut normal = [0.0f64; 3];
            normal[axis] = -f64::from(sign);
            if dot3(v_rel, normal) > 1e-5 {
                continue;
            }
            let load = normal_load_from_accel(mass, accel, normal.map(|v| v as f32)).unwrap_or(0.0);
            if load <= 0.0 {
                continue;
            }
            let (p_min, p_max) = face_probe_bounds(pos, axis, sign);
            if let Some(cell) = probe_hit(field, p_min, p_max) {
                let (mat_id, effective) = resolve_cell_material(field, cell, env);
                out.push(FaceContact {
                    normal,
                    load,
                    effective,
                    mat_id,
                });
            }
        }
    }
    out
}

/// 对单次轴向扫掠命中结算弹性回弹；发生回弹时置脉冲位并保留最大撞击速率。
fn apply_hit_bounce(
    d: &mut ItemDrop,
    axis: usize,
    hit: &SweepHit,
    field: &dyn Field,
    env: &DropEnv,
    state: &mut DropMotionState,
) -> bool {
    let (_, effective) = resolve_cell_material(field, hit.cell, env);
    let impact = -(d.vel[axis] * (hit.normal[axis] as f32));
    if impact > RESTITUTION_MIN_SPEED && effective.restitution > 0.0 {
        d.vel[axis] = -d.vel[axis] * effective.restitution;
        state.flags |= FLAG_BOUNCED;
        state.impact_speed = state.impact_speed.max(impact);
        true
    } else {
        d.vel[axis] = 0.0;
        false
    }
}

/// 沿三个坐标轴连续扫掠移动，撞面瞬间按命中格材质求解弹性回弹并防穿模。
///
/// 返回本子步是否至少在一条轴上发生了弹性回弹。
pub(crate) fn move_swept_bounce(
    d: &mut ItemDrop,
    dt: f32,
    field: &dyn Field,
    env: &DropEnv,
    state: &mut DropMotionState,
) -> bool {
    let mut bounced = false;
    for axis in 0..3 {
        let delta = f64::from(d.vel[axis] * dt);
        if delta == 0.0 || !delta.is_finite() {
            continue;
        }
        if let Some(hit) = sweep_axis(field, d.pos, axis, delta) {
            d.pos[axis] = hit.stop;
            if apply_hit_bounce(d, axis, &hit, field, env, state) {
                bounced = true;
            }
        } else {
            d.pos[axis] += delta;
        }
    }
    bounced
}

/// 受压轴法向速度已归零且处于 `CONTACT_PROBE` 悬隙内时，精确贴齐支撑面避免微小悬空。
pub(crate) fn snap_to_contacts(d: &mut ItemDrop, field: &dyn Field, contacts: &[FaceContact]) {
    for c in contacts {
        let Some(axis) = (0..3).find(|&i| c.normal[i] != 0.0) else {
            continue;
        };
        if d.vel[axis] != 0.0 {
            continue;
        }
        let delta = -c.normal[axis] * f64::from(CONTACT_PROBE);
        if let Some(hit) = sweep_axis(field, d.pos, axis, delta) {
            d.pos[axis] = hit.stop;
        }
    }
}

/// 沿三个坐标轴连续扫掠移动（供流体分支复用），碰撞后精确贴齐阻挡盒面。
pub(crate) fn move_swept(d: &mut ItemDrop, dt: f32, field: &dyn Field, restitution: f32) {
    for axis in 0..3 {
        let delta = f64::from(d.vel[axis] * dt);
        if delta == 0.0 || !delta.is_finite() {
            continue;
        }
        if let Some(hit) = sweep_axis(field, d.pos, axis, delta) {
            d.pos[axis] = hit.stop;
            d.vel[axis] = if restitution > 0.0 {
                -d.vel[axis] * restitution
            } else {
                0.0
            };
        } else {
            d.pos[axis] += delta;
        }
    }
}
