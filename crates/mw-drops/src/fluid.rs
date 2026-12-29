//! 掉落物在流体介质中的推进逻辑（当前保持既有行为不变）。

use crate::drops::ItemDrop;
use crate::motion_state::DropMotionState;
use crate::physics::{move_swept, Field};
use mw_coord::Coord;

/// 在液体格内推进掉落物 `dt` 秒，保持既有水流拖拽与上浮行为。
pub(crate) fn step_fluid(
    d: &mut ItemDrop,
    dt: f32,
    field: &dyn Field,
    here: [Coord; 3],
    float_speed: f32,
    _state: &mut DropMotionState,
) {
    let f = field.flow(here);
    let rate = (3.0 * dt).min(1.0);
    d.vel[0] += (f[0] - d.vel[0]) * rate;
    d.vel[2] += (f[1] - d.vel[2]) * rate;
    // 水里由显式浮力与水阻缓慢上浮。
    d.vel[1] += (float_speed - d.vel[1]) * rate;
    move_swept(d, dt, field, 0.0);
}
