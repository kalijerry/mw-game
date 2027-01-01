//! 用正式键盘方向、跳跃输入和玩家固定时钟驱动角色。
use super::plan::{Edge, Path};
use super::Stop;
use glam::{DVec3, Vec2};
use mw_player::collide::cell_boxes;
use mw_player::{cell_at, CellVec, FrameInput, MoveInput, Player, PlayerConfig, VoxelView};
use mw_world::Coord;
use serde_json::{json, Value};

const ARRIVAL: f64 = 0.14;
const MIN_WALK_BUDGET_SECONDS: f32 = 600.0;
const WALK_BUDGET_SECONDS_PER_STEP: f32 = 1.5;

fn blocked_cells(view: &impl VoxelView, player: &Player, offset: DVec3) -> Vec<[Coord; 3]> {
    let ahead = player.body.aabb(&player.cfg).translated(offset);
    let (lo, hi) = (cell_at(ahead.min - DVec3::Y * 0.5), cell_at(ahead.max));
    let mut hits = Vec::new();
    for x in lo.x..=hi.x {
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                let cell = CellVec::new(x, y, z);
                let clips = cell_boxes(view, cell).iter().any(|b| {
                    let block = b.translated(cell.as_dvec3());
                    (0..3).all(|axis| {
                        ahead.min[axis] < block.max[axis] && ahead.max[axis] > block.min[axis]
                    })
                });
                if clips {
                    hits.push([x, y, z]);
                }
            }
        }
    }
    hits
}

pub(super) fn walk(
    view: &impl VoxelView,
    cfg: &PlayerConfig,
    spawn: Stop,
    path: &Path,
) -> Result<Value, (Edge, Value)> {
    let mut player = Player::new(spawn.feet(), cfg.clone());
    let dt = 1.0 / cfg.tick_hz;
    let waypoint_budget = (cfg.tick_hz * 2.5) as usize;
    let route_seconds =
        (path.stops.len() as f32 * WALK_BUDGET_SECONDS_PER_STEP).max(MIN_WALK_BUDGET_SECONDS);
    let tick_budget = (cfg.tick_hz * route_seconds) as usize;
    let mut ticks = 0;
    let mut jumps = 0;
    let mut distance = 0.0;
    let mut checkpoints = Vec::new();
    for (index, pair) in path.stops.windows(2).enumerate() {
        let (from, to) = (pair[0], pair[1]);
        let target = to.feet();
        let final_stop = index + 2 == path.stops.len();
        let mut arrived = false;
        let mut jumped = false;
        let mut ceiling = Vec::new();
        let mut reason = "waypoint_timeout";
        if index == 0 && path.stops.len() == 3 {
            checkpoints.push(json!({"tick": ticks, "feet": player.body.pos.to_array()}));
        }
        for _ in 0..waypoint_budget {
            let feet = player.body.pos;
            let delta = target - feet;
            let speed = Vec2::new(player.body.vel.x, player.body.vel.z).length();
            if delta.with_y(0.0).length() <= ARRIVAL
                && delta.y.abs() <= 0.065
                && player.body.on_ground
                && (!final_stop || speed < 0.15)
            {
                arrived = true;
                break;
            }
            let mut input = FrameInput::default();
            let edge = target - from.feet();
            let yaw = (edge.x as f32).atan2(-edge.z as f32);
            input.mouse_delta.x = (yaw - player.look.yaw) / cfg.sensitivity;
            let (s, c) = yaw.sin_cos();
            let gain = if final_stop { 2.0 } else { 2.8 };
            let steer = Vec2::new(delta.x as f32, delta.z as f32) * gain;
            let steer = steer.clamp_length_max(1.0);
            input.movement = MoveInput {
                forward: s * steer.x - c * steer.y,
                right: c * steer.x + s * steer.y,
                jump: !jumped && player.body.on_ground && delta.y > f64::from(cfg.step_height),
                ..MoveInput::default()
            };
            let ascending = player.body.vel.y > 0.0;
            let step = player.update(view, &input, dt).report;
            if (step.jumped || ascending)
                && player.body.vel.y <= 0.0
                && ceiling.is_empty()
                && player.body.pos.y < target.y - 0.05
                && player.body.pos.y > from.feet().y + 0.02
            {
                ceiling = blocked_cells(view, &player, DVec3::Y * 0.25);
            }
            jumped |= step.jumped;
            jumps += usize::from(step.jumped);
            ticks += 1;
            distance += (player.body.pos - feet).with_y(0.0).length();
            if player.body.in_liquid || player.body.head_in_liquid {
                reason = "liquid";
                break;
            }
            if player.body.pos.y < from.feet().y.min(target.y) - 0.5 {
                reason = "lost_footing";
                break;
            }
            if ticks >= tick_budget {
                reason = "walk_tick_limit";
                break;
            }
        }
        let feet = player.body.pos.to_array();
        if !arrived {
            let forward = (target - player.body.pos).with_y(0.0).normalize_or_zero() * 0.25;
            let mut blockers = blocked_cells(view, &player, forward);
            blockers.extend(ceiling);
            blockers.sort_unstable();
            blockers.dedup();
            return Err((
                (from, to),
                json!({"door_index": path.door.index, "reason": reason,
                "ticks": ticks, "from": from.feet().to_array(), "target": target.to_array(),
                "feet": feet, "blockers": blockers}),
            ));
        }
        if index + 4 >= path.stops.len() {
            checkpoints.push(json!({"tick": ticks, "feet": feet}));
        }
    }
    Ok(
        json!({"ok": true, "door_index": path.door.index, "tick_hz": cfg.tick_hz, "ticks": ticks,
        "seconds": ticks as f64 / f64::from(cfg.tick_hz), "spawn": spawn.feet().to_array(),
        "feet": player.body.pos.to_array(), "target": path.door.inside.feet().to_array(),
        "checkpoints": checkpoints, "steps": path.stops.len() - 1, "distance": distance,
        "jumps": jumps}),
    )
}
