//! 大环上的玩家步进：固定 120 Hz 物理子步、体素碰撞、跨越首尾接缝与失重脱离。
//!
//! 接触求解与 `#2453` 的站姿平滑完全分离：这里只更新玩家的物理位置、速度、支撑与接触结果，
//! 不修改站姿平滑器。无支撑时不强制贴地、转向或刹停。
use crate::convert::{d3, f3, p3};
use crate::habitat::{resolve_player_surface, step_ring_point, zone_at, SurfaceContactInput};
use crate::habitat_constraint::{ConstraintKind, HabitatContact, SurfaceConstraint};
use crate::habitat_pose::{floor_gap, lerp_placed, probe_contact};
use glam::{DVec3, Vec2, Vec3};
use mw_physics::{frame_accel, restore_ring_state, FrameSample, MaterialId, FIXED_DT};
use mw_player::cell_at;
use mw_player::collide::{any_solid, supported, sweep, Aabb};
use mw_player::{Carried, MoveInput, Player, VoxelView};
use mw_space::{Mover, Placed};
mod substep_ops;
use substep_ops::substep;

/// 单帧内最多允许补跑的固定物理子步数，防止卡顿引发螺旋。
const MAX_SUBSTEPS: u32 = 12;

/// 环上玩家一步的综合输入与选项。
pub(crate) struct RingWalkContext<'a> {
    pub prev_placed: &'a Placed,
    pub placed: &'a Placed,
    pub sample: &'a FrameSample,
    pub constraint: Option<SurfaceConstraint>,
    pub external_gravity: [f64; 3],
    pub accum: &'a mut f32,
}

/// 在大环参考系中推进玩家 `dt` 秒，使用 `120 Hz` 固定物理子步。
///
/// 返回最后一个物理子步的 [`HabitatContact`]。
pub(crate) fn step_ring_player(
    player: &mut Player,
    view: &dyn VoxelView,
    ctx: &mut RingWalkContext<'_>,
    input: &MoveInput,
    dt: f32,
) -> HabitatContact {
    let dt_sub = FIXED_DT as f32;
    *ctx.accum += dt.max(0.0);
    let planned = (((*ctx.accum + 1e-6) / dt_sub).floor() as u32).min(MAX_SUBSTEPS);
    let mut steps = 0;
    let mut prev_placed = *ctx.prev_placed;
    let mut last_contact = HabitatContact {
        in_volume: true,
        ..HabitatContact::default()
    };
    while *ctx.accum + 1e-6 >= dt_sub && steps < MAX_SUBSTEPS {
        *ctx.accum = (*ctx.accum - dt_sub).max(0.0);
        steps += 1;
        let frac = if planned > 0 {
            f64::from(steps) / f64::from(planned)
        } else {
            1.0
        };
        let cur_placed = lerp_placed(ctx.prev_placed, ctx.placed, frac);
        let prev = player.body.pos;
        last_contact = substep(
            player,
            view,
            &prev_placed,
            &cur_placed,
            ctx.sample,
            ctx.constraint,
            ctx.external_gravity,
            input,
            dt_sub,
        );
        prev_placed = cur_placed;
        let prev_wrapped = p3(cur_placed
            .grid
            .near(prev.to_array(), player.body.pos.to_array()));
        player.carry(Carried {
            pos: player.body.pos,
            previous: prev_wrapped,
            vel: player.body.vel,
            look: player.look,
        });
    }
    if steps == 0 {
        last_contact = probe_contact(player, view, ctx.placed, ctx.sample, ctx.constraint);
    }
    last_contact
}
