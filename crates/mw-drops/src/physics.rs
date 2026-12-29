//! 掉落物的一步物理：复用 `mw-physics` 重力场、参考系动力学与库仑接触摩擦求解。
//!
//! 水流与浮力作为显式介质作用处理；非真空大气下仅施加温和水平阻尼，真空/运动参考系
//! 保持零空气阻力。沿轴连续扫掠在撞面瞬间求解弹性回弹，静止满 18 步进入休眠。

mod bounce;
mod sleep;

pub(crate) use bounce::{face_probe_bounds, move_swept};

use crate::drops::ItemDrop;
use crate::env::{DropEnv, DEFAULT_SURFACE_MATERIAL, DEFAULT_SURFACE_MATERIAL_ID};
use crate::motion_state::{DropMotionState, FLAG_ON_GROUND, FLAG_SLEEPING};
use crate::shape::CellBox;
use bounce::{find_compressed_contacts, move_swept_bounce, snap_to_contacts, FaceContact};
use mw_coord::Coord;
use mw_physics::contact::{solve_contact, ContactInput};
use mw_physics::{MaterialDef, MaterialId, MaterialPairOverride};

/// 掉落物半径（格）。
pub const RADIUS: f32 = 0.125;

/// 正向贴面防嵌入微小退让（格）。
pub(crate) const FACE_EPS: f32 = 1e-4;

/// 非真空大气下的温和水平阻尼系数（1/秒）；真空参考系下禁用。
const AIR_DRAG_HORIZONTAL: f64 = 0.6;

/// 掉落物脚下的世界（只读采样）。`cell` 是整数格坐标。
pub trait Field {
    /// 该格是否实心，会挡住掉落物。
    fn solid(&self, cell: [Coord; 3]) -> bool;
    /// 该格是否有水（任何液体）。
    fn wet(&self, cell: [Coord; 3]) -> bool;
    /// 该格水平水流（x、z 方向，格每秒）；静水为零。
    fn flow(&self, cell: [Coord; 3]) -> [f32; 2];
    /// 该格阻挡掉落物的局部盒子列表（坐标相对该格最小角，单位为格）。
    ///
    /// 返回 `None` 表示按整格处理并回退 [`Self::solid`]；
    /// 返回 `Some(vec![])` 表示该格完全不阻挡掉落物。
    fn boxes(&self, _cell: [Coord; 3]) -> Option<Vec<CellBox>> {
        None
    }
    /// 该格表面稳定材质标识；未覆盖时返回 `"base:plain"`。
    fn material_id(&self, _cell: [Coord; 3]) -> MaterialId {
        MaterialId(DEFAULT_SURFACE_MATERIAL_ID.to_owned())
    }
    /// 该格表面物理材质参数；未覆盖时返回默认普通地面材质。
    fn material(&self, _cell: [Coord; 3]) -> MaterialDef {
        DEFAULT_SURFACE_MATERIAL
    }
    /// 该格顶层液面的世界 `y` 高度（格）；无液面或回退整格液体时返回 `None`。
    fn fluid_surface_y(&self, _cell: [Coord; 3]) -> Option<f64> {
        None
    }
    /// 宿主提供的材质配对覆盖表；默认为空。
    fn material_overrides(&self) -> Vec<MaterialPairOverride> {
        Vec::new()
    }
}

fn cell_of(p: [f64; 3]) -> [Coord; 3] {
    p.map(|v| v.floor() as Coord)
}

pub(super) fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// 在给定环境中推进一个掉落物 `dt` 秒。
pub(crate) fn step_with_env(
    d: &mut ItemDrop,
    dt: f32,
    field: &dyn Field,
    env: &DropEnv,
    float_speed: f32,
    state: &mut DropMotionState,
) {
    if !dt.is_finite() || dt <= 0.0 {
        return;
    }
    if crate::extrude::depenetrate(d, field) {
        sleep::wake(state);
    }
    let here = cell_of(d.pos);
    if env.allow_medium && field.wet(here) {
        state.flags &= !(FLAG_ON_GROUND | FLAG_SLEEPING);
        state.rest_steps = 0;
        crate::fluid::step_fluid(d, dt, field, here, float_speed, state);
        return;
    }
    if sleep::skip_if_sleeping(d, field, env, state) {
        return;
    }

    let v_rel = d.vel.map(f64::from);
    let dt64 = f64::from(dt);
    let accel = crate::ring_accel::accel_in(env, d.pos, v_rel, dt64);
    let accel_f32 = accel.map(|v| v as f32);
    let mass = env.mass.max(f32::EPSILON);

    let contacts = find_compressed_contacts(d.pos, v_rel, accel_f32, mass, field, env);
    let mut new_vel = v_rel;

    if contacts.is_empty() {
        for (v, a) in new_vel.iter_mut().zip(accel) {
            *v += a * dt64;
        }
        if env.allow_medium {
            let drag = (-AIR_DRAG_HORIZONTAL * dt64).exp();
            new_vel[0] *= drag;
            new_vel[2] *= drag;
        }
        if env.frame.is_stationary() {
            if let Some(term) = env.terminal_speed {
                new_vel[1] = new_vel[1].max(-f64::from(term));
            }
        }
    } else {
        new_vel = solve_grounded_velocity(new_vel, accel, dt64, mass, &contacts, env);
    }

    d.vel = new_vel.map(|v| v as f32);
    let bounced = move_swept_bounce(d, dt, field, env, state);
    if bounced || contacts.is_empty() {
        state.flags &= !FLAG_ON_GROUND;
        sleep::wake(state);
    } else {
        snap_to_contacts(d, field, &contacts);
        state.flags |= FLAG_ON_GROUND;
        sleep::update_rest_state(d, env, state);
    }
}

fn solve_grounded_velocity(
    mut new_vel: [f64; 3],
    accel: [f64; 3],
    dt64: f64,
    mass: f32,
    contacts: &[FaceContact],
    env: &DropEnv,
) -> [f64; 3] {
    // 先去除各受压接触法向的侵入加速度分量，再经库仑圆锥结算切向摩擦冲量。
    let mut constrained = accel;
    for c in contacts {
        let vn = dot3(new_vel, c.normal);
        if vn < 0.0 {
            for (v, n) in new_vel.iter_mut().zip(c.normal) {
                *v -= n * vn;
            }
        }
        let an = dot3(constrained, c.normal);
        if an < 0.0 {
            for (a, n) in constrained.iter_mut().zip(c.normal) {
                *a -= n * an;
            }
        }
    }

    let mut j_fric_total = [0.0f64; 3];
    for c in contacts {
        let an = dot3(accel, c.normal);
        let ext_j = [0, 1, 2].map(|i| {
            let a_t = accel[i] - c.normal[i] * an;
            (f64::from(mass) * a_t * dt64) as f32
        });
        let input = ContactInput {
            contacting: true,
            mass,
            dt: dt64 as f32,
            normal_local: c.normal.map(|v| v as f32),
            normal_load: c.load,
            rel_vel_local: new_vel.map(|v| v as f32),
            external_tangent_impulse: ext_j,
            material_a: env.drop_material_id.clone(),
            material_b: c.mat_id.clone(),
            effective: c.effective,
        };
        if let Ok(res) = solve_contact(&input) {
            for (dst, jf) in j_fric_total.iter_mut().zip(res.friction_impulse) {
                *dst += f64::from(jf);
            }
        }
    }

    let inv_m = 1.0 / f64::from(mass);
    for ((v, a), jf) in new_vel.iter_mut().zip(constrained).zip(j_fric_total) {
        *v += a * dt64 + jf * inv_m;
    }
    for c in contacts {
        let vn = dot3(new_vel, c.normal);
        if vn < 0.0 {
            for (v, n) in new_vel.iter_mut().zip(c.normal) {
                *v -= n * vn;
            }
        }
    }
    new_vel
}
