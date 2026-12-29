//! 掉落物在流体介质中的推进逻辑：水平平滑趋近水流速度，垂直按真实液面施加阻尼弹簧浮力。

use crate::drops::ItemDrop;
use crate::motion_state::{DropMotionState, FLAG_IN_FLUID};
use crate::physics::{move_swept, Field};
use mw_coord::Coord;

/// 源方块顶层水面相对格底的默认高度（与 `mw_world::fluid::SOURCE_HEIGHT` 一致）。
const DEFAULT_SOURCE_HEIGHT: f64 = 0.875;

/// 水平速度趋近水流漂移速度的响应率（1/秒）。
const FLOW_RATE: f32 = 3.0;

/// 液面阻尼弹簧刚度（1/秒²）与阻尼（1/秒），满足 `C² > 4K`（过阻尼，消除 `y = 1.0` 处抖动）。
const SURFACE_SPRING_K: f32 = 32.0;
const SURFACE_SPRING_C: f32 = 12.0;

fn cell_of(pos: [f64; 3]) -> [Coord; 3] {
    pos.map(|v| v.floor() as Coord)
}

/// 在液体格内推进掉落物 `dt` 秒，同步维护 `FLAG_IN_FLUID` 标志位。
pub(crate) fn step_fluid(
    d: &mut ItemDrop,
    dt: f32,
    field: &dyn Field,
    here: [Coord; 3],
    float_speed: f32,
    state: &mut DropMotionState,
) {
    state.flags |= FLAG_IN_FLUID;
    let f = field.flow(here);
    let rate = (FLOW_RATE * dt).min(1.0);
    d.vel[0] += (f[0] - d.vel[0]) * rate;
    d.vel[2] += (f[1] - d.vel[2]) * rate;

    let above = here[1]
        .checked_add(1)
        .is_some_and(|y| field.wet([here[0], y, here[2]]));
    if above {
        // 上方仍有流体格时处于水下深处，沿用平滑上浮速度。
        d.vel[1] += (float_speed - d.vel[1]) * rate;
    } else {
        let target_y = field
            .fluid_surface_y(here)
            .filter(|y| y.is_finite())
            .unwrap_or_else(|| here[1] as f64 + DEFAULT_SOURCE_HEIGHT);
        let error = (target_y - d.pos[1]) as f32;
        let damp = (-SURFACE_SPRING_C * dt).exp();
        let v_eq = (SURFACE_SPRING_K / SURFACE_SPRING_C) * error;
        d.vel[1] = v_eq + (d.vel[1] - v_eq) * damp;
    }

    move_swept(d, dt, field, 0.0);
    if field.wet(cell_of(d.pos)) {
        state.flags |= FLAG_IN_FLUID;
    } else {
        state.flags &= !FLAG_IN_FLUID;
    }
}
