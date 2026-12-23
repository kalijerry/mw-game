//! 一个身体在某个参考系里走一个固定物理步。
use crate::stage::{Frame, Stage};
use glam::{DVec3, Vec2};
use mw_physics::{restore_ring_state, MaterialId, FIXED_DT};
use mw_player::cell_at;
use mw_player::collide::{supported, sweep, Aabb};
use mw_player::VoxelView;
use mw_space::{Grid, Mover, Placed};
use mw_space_walk::{step_ring_point, step_rotating_point, zone_at, SurfaceContactInput};

/// 脚底离地面这么近算踩着，格。
const TOUCH: f64 = 0.005;
/// 腿能给出的加速度，格每二次方秒，与主世界里闲逛的起停一致。
const LEGS: f32 = mw_behavior::PACE_MM_S2 as f32 / 1_000.0;

/// 身体的大小。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    /// 水平半宽，格。
    pub radius: f32,
    /// 高，格。
    pub height: f32,
}

/// 走一个固定物理步，返回脚下的支持力除以质量，格每二次方秒；悬空是 0。
///
/// `from`、`to` 是空间在这一小步前后的姿态，`want` 是想以多快的速度相对脚下走。
pub(crate) fn tick(
    m: &mut Mover,
    build: Build,
    view: &dyn VoxelView,
    (from, to, frame): (&Placed, &Placed, &Frame),
    stage: &Stage<'_>,
    want: [f64; 2],
) -> f64 {
    let dt = FIXED_DT;
    let sample = &frame.sample;
    let before = m.at;
    let grid = to.grid;
    let hull = |at: [f64; 3]| Aabb::from_feet(DVec3::from(at), build.radius, build.height);
    let mut next = *m;
    let mut load = 0.0;
    if supported(view, &hull(before), TOUCH) {
        let contact = contact(m, view, &grid, stage, want);
        load = match grid {
            Grid::Ring(_) => step_ring_point(to, sample, &mut next, &contact, dt).0,
            Grid::Straight => {
                let up = [0.0, 1.0, 0.0];
                let (at, vel) = (&mut next.at, &mut next.velocity);
                step_rotating_point(sample, at, vel, up, 0.0, &contact, dt).0
            }
        }
        .normal_load_per_mass;
    } else {
        // 悬空时只受外层重力，在外层走完再换回来：空间怎么加速、急停都带不动它。
        let mut outer = from.leave(*m);
        for a in 0..3 {
            outer.velocity[a] += frame.gravity[a] * dt;
            outer.at[a] += outer.velocity[a] * dt;
        }
        next = to.enter(outer);
    }
    let goal = grid.near(next.at, before);
    let mut at = before;
    for axis in [1, 0, 2] {
        let by = goal[axis] - before[axis];
        let moved = sweep(view, &hull(at), axis, by);
        at[axis] += moved;
        if (moved - by).abs() > 1e-6 {
            next.velocity[axis] = 0.0;
        }
    }
    m.velocity = next.velocity;
    m.at = grid.unwind(at);
    load
}

fn contact(
    m: &Mover,
    view: &dyn VoxelView,
    grid: &Grid,
    stage: &Stage<'_>,
    want: [f64; 2],
) -> SurfaceContactInput {
    let shoe = MaterialId("base:player".to_owned());
    let ground = view.material(cell_at(DVec3::from(m.at) - DVec3::Y * 0.05));
    let effective = stage
        .materials
        .resolve_pair(&shoe, &ground)
        .unwrap_or_else(|_| stage.materials.material_or_default(&ground));
    let now = Vec2::new(m.velocity[0] as f32, m.velocity[2] as f32);
    let want = Vec2::from(want.map(|v| v as f32));
    // 比自己走路快得多时迈不开腿，只能靠摩擦刹住。
    let walking = want != Vec2::ZERO && now.length() <= want.length() + 0.1;
    let wish_vel_local = walking.then(|| {
        let v = now + (want - now).clamp_length_max(LEGS * FIXED_DT as f32);
        let axes = restore_ring_state(grid, *m).axes;
        [0, 1, 2].map(|c| axes[0][c] * f64::from(v.x) + axes[2][c] * f64::from(v.y))
    });
    SurfaceContactInput {
        mass: 1.0,
        feet_touching: true,
        gap: 0.0,
        zone: zone_at(grid, m.at),
        material_a: shoe,
        material_b: ground,
        effective,
        constraint: None,
        wish_vel_local,
    }
}
