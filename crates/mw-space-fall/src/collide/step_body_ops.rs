//! 从 `collide` 拆出：`step_body`、`clamp_speed`、`is_outside_space`。

use super::*;

/// 推进单个下落体一个 120 Hz 固定物理步，返回其状态结论。
pub(crate) fn step_body(
    body: &mut FallingBody,
    space: &Space,
    reg: &dyn BlockRegistry,
    env: &SpaceEnv<'_>,
    dt: f64,
) -> BodyStep {
    let grid = &env.placed.grid;
    let com = body.center_of_mass();
    let (mut dp, v_free, a_local) = free_step(grid, &env.sample, com, body.vel, dt);
    body.vel = clamp_speed(v_free);
    let order = sweep_order(a_local, dp);
    let mass = body.mass();
    let block_mat_id = MaterialId("base:falling_block".to_owned());

    let mut pressing_normal: Option<[i32; 3]> = None;
    let mut locked_static = false;

    for (idx, &axis) in order.iter().enumerate() {
        let hit = sweep_axis(body, space, grid, reg, axis, dp[axis]);
        body.pos[axis] += hit.moved;

        let Some(n_i32) = hit.normal else {
            continue;
        };
        let n = [
            f64::from(n_i32[0]),
            f64::from(n_i32[1]),
            f64::from(n_i32[2]),
        ];
        let (surf_id, surf_def) = hit.hit_cell.map_or_else(
            || (MaterialId("base:plain".to_owned()), env.surface_material),
            |c| surface_material_at(space, reg, env, c),
        );
        let eff = resolve_material_pair(&block_mat_id, env.block_material, &surf_id, surf_def, &[])
            .unwrap_or(env.block_material);

        let impact_vn = dot(body.vel, n);
        if impact_vn < -RESTITUTION_MIN_SPEED && eff.restitution > 0.0 {
            body.vel[axis] = -body.vel[axis] * f64::from(eff.restitution);
        } else {
            body.vel[axis] = 0.0;
        }

        let normal_load = mass * (-dot(a_local, n)).max(0.0);
        if normal_load > 0.0 {
            if pressing_normal.is_none() {
                pressing_normal = Some(n_i32);
            }
            // `body.vel` 已在 `free_step` 中计入本步 `a_local * dt`，外部切向冲量传零避免重复计数。
            let input = ContactInput {
                contacting: true,
                mass: mass as f32,
                dt: dt as f32,
                normal_local: [n[0] as f32, n[1] as f32, n[2] as f32],
                normal_load: normal_load as f32,
                rel_vel_local: [body.vel[0] as f32, body.vel[1] as f32, body.vel[2] as f32],
                external_tangent_impulse: [0.0; 3],
                material_a: block_mat_id.clone(),
                material_b: surf_id,
                effective: eff,
            };
            if let Ok(res) = solve_contact(&input) {
                if res.state == ContactState::Static {
                    locked_static = true;
                    for &rem in &order[idx + 1..] {
                        body.vel[rem] = 0.0;
                        dp[rem] = 0.0;
                    }
                } else {
                    for &rem in &order[idx + 1..] {
                        body.vel[rem] += f64::from(res.friction_impulse[rem]) / mass;
                    }
                    let pace = grid.pace(body.center_of_mass(), body.vel);
                    for &rem in &order[idx + 1..] {
                        dp[rem] = pace[rem] * dt;
                    }
                }
            }
        }
    }

    body.pos = grid.unwind(body.pos);
    body.vel = clamp_speed(body.vel);

    if is_outside_space(body, env) {
        return BodyStep::Exited;
    }

    if let Some(n_i32) = pressing_normal {
        let speed = len(body.vel);
        if locked_static || speed < STILL_SPEED {
            body.rest_steps = body.rest_steps.saturating_add(1);
            body.last_normal = Some(n_i32);
            if body.rest_steps >= REST_STEPS_TO_SETTLE {
                return BodyStep::ReadyToSettle;
            }
            return BodyStep::Active;
        }
    }

    body.rest_steps = 0;
    body.last_normal = None;
    BodyStep::Active
}

pub(super) fn clamp_speed(v: [f64; 3]) -> [f64; 3] {
    let s = len(v);
    if !s.is_finite() {
        return [0.0; 3];
    }
    if s > MAX_SPEED {
        scale(v, MAX_SPEED / s)
    } else {
        v
    }
}

pub(super) fn is_outside_space(body: &FallingBody, env: &SpaceEnv<'_>) -> bool {
    let com = body.center_of_mass();
    match env.placed.grid {
        Grid::Ring(shape) => com[1] > shape.field_leave(),
        Grid::Straight => {
            let Some((lo, hi)) = env.bounds else {
                return false;
            };
            let margin = env.exit_margin.max(0.0);
            (0..3).any(|i| {
                com[i] < f64::from(lo[i]) - margin || com[i] > f64::from(hi[i] + 1) + margin
            })
        }
    }
}
