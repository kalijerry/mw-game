//! Plain actor interpolation and AABB slab raycast helpers without GPU dependencies.

use crate::voxel::arrow_mesh::{lean_of, ARROW_KIND};
use glam::{Quat, Vec3};
use std::f32::consts::TAU;

const FULL_TURN_MDEG: f32 = 360_000.0;
const HALF_TURN_MDEG: f32 = 180_000.0;

/// Previous and current integer actor poses sampled for render interpolation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorMotion {
    /// Monotonic world-unique actor identifier.
    pub id: u64,
    /// Stable kind name (e.g. `"base:wanderer"`).
    pub kind_name: String,
    /// Previous tick world position in millimeters `(x, y, z)`.
    pub prev_pos_mm: [i64; 3],
    /// Current tick world position in millimeters `(x, y, z)`.
    pub curr_pos_mm: [i64; 3],
    /// Previous tick yaw angle in millidegrees.
    pub prev_yaw_mdeg: i32,
    /// Current tick yaw angle in millidegrees.
    pub curr_yaw_mdeg: i32,
    /// Current velocity in millimeters per second; only arrows point along it.
    pub vel_mm_s: [i32; 3],
    /// Horizontal half-width in millimeters.
    pub half_width_mm: i32,
    /// Total height in millimeters.
    pub height_mm: i32,
}

/// Interpolated actor transform and collision box ready for rendering or picking.
#[derive(Clone, Debug, PartialEq)]
pub struct ActorRenderInstance {
    /// Monotonic world-unique actor identifier.
    pub id: u64,
    /// Stable kind name (e.g. `"base:wanderer"`).
    pub kind_name: String,
    /// Interpolated feet-center world position in meters `(x, y, z)`.
    pub pos: [f64; 3],
    /// Interpolated yaw angle in radians within `[0, TAU)`.
    pub yaw: f32,
    /// Lean forward then roll about the facing direction, in radians: zero
    /// stands upright, a deck or station wall tips the whole body with it.
    pub tilt: [f32; 2],
    /// Horizontal half-width in meters.
    pub half_width: f32,
    /// Total height in meters.
    pub height: f32,
}

/// Closest actor hit returned by [`raycast_actors`].
#[derive(Clone, Debug, PartialEq)]
pub struct ActorHit {
    /// Hit actor identifier.
    pub id: u64,
    /// Hit actor kind name.
    pub kind_name: String,
    /// Distance from ray origin to the intersection point in meters.
    pub distance: f32,
    /// World-space intersection point in meters.
    pub point: [f64; 3],
}

fn lerp_yaw_radians(prev_mdeg: i32, curr_mdeg: i32, alpha: f32) -> f32 {
    let mut delta = (curr_mdeg - prev_mdeg) as f32;
    delta = (delta + HALF_TURN_MDEG).rem_euclid(FULL_TURN_MDEG) - HALF_TURN_MDEG;
    let mdeg = (prev_mdeg as f32 + delta * alpha).rem_euclid(FULL_TURN_MDEG);
    mdeg / FULL_TURN_MDEG * TAU
}

/// Interpolate integer actor motions into world-space render instances.
pub fn interpolate_actors(actors: &[ActorMotion], alpha: f32) -> Vec<ActorRenderInstance> {
    let t = alpha.clamp(0.0, 1.0);
    actors
        .iter()
        .map(|a| {
            let pos = std::array::from_fn(|i| {
                let p0 = a.prev_pos_mm[i] as f64;
                let p1 = a.curr_pos_mm[i] as f64;
                (p0 + (p1 - p0) * f64::from(t)) / 1_000.0
            });
            ActorRenderInstance {
                id: a.id,
                kind_name: a.kind_name.clone(),
                pos,
                yaw: lerp_yaw_radians(a.prev_yaw_mdeg, a.curr_yaw_mdeg, t),
                tilt: if a.kind_name == ARROW_KIND {
                    [lean_of(a.vel_mm_s), 0.0]
                } else {
                    [0.0; 2]
                },
                half_width: (a.half_width_mm.max(0) as f32) / 1_000.0,
                height: (a.height_mm.max(0) as f32) / 1_000.0,
            }
        })
        .collect()
}

impl ActorRenderInstance {
    /// The ray, with `eye` measured from the feet, as seen by an actor that
    /// stands upright: turned back about its feet.
    fn upright(&self, eye: [f32; 3], dir: [f32; 3]) -> ([f32; 3], [f32; 3]) {
        if self.tilt == [0.0; 2] {
            return (eye, dir);
        }
        let face = Quat::from_rotation_y(self.yaw);
        let [lean, roll] = self.tilt;
        let tilt = Quat::from_rotation_x(lean) * Quat::from_rotation_z(roll);
        let back = (face * tilt * face.inverse()).inverse();
        let eye = back * Vec3::from(eye);
        (eye.to_array(), (back * Vec3::from(dir)).to_array())
    }
}

fn slab_hit(eye: [f32; 3], dir: [f32; 3], min: [f32; 3], max: [f32; 3]) -> Option<f32> {
    let mut t_min = 0.0_f32;
    let mut t_max = f32::INFINITY;
    for i in 0..3 {
        if dir[i].abs() <= 1e-8 {
            if eye[i] < min[i] || eye[i] > max[i] {
                return None;
            }
            continue;
        }
        let inv = 1.0 / dir[i];
        let mut t0 = (min[i] - eye[i]) * inv;
        let mut t1 = (max[i] - eye[i]) * inv;
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
        }
        t_min = t_min.max(t0);
        t_max = t_max.min(t1);
        if t_min > t_max {
            return None;
        }
    }
    (t_min >= 0.0).then_some(t_min)
}

/// Cast a ray against actor AABBs using the slab method, returning the nearest hit within `max_dist`.
///
/// Each actor is tested relative to its own feet, so the answer is the same
/// however far from the world origin the ray starts.
pub fn raycast_actors(
    eye: [f64; 3],
    dir: [f32; 3],
    max_dist: f32,
    instances: &[ActorRenderInstance],
) -> Option<ActorHit> {
    if !max_dist.is_finite() || max_dist < 0.0 {
        return None;
    }
    let len_sq = dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2];
    if !len_sq.is_finite() || len_sq <= 1e-12 {
        return None;
    }
    let inv_len = len_sq.sqrt().recip();
    let unit = [dir[0] * inv_len, dir[1] * inv_len, dir[2] * inv_len];
    let mut best: Option<(f32, u64, &str)> = None;
    for inst in instances {
        let min = [-inst.half_width, 0.0, -inst.half_width];
        let max = [inst.half_width, inst.height, inst.half_width];
        let from_feet = std::array::from_fn(|i| (eye[i] - inst.pos[i]) as f32);
        let (eye, unit) = inst.upright(from_feet, unit);
        let Some(dist) = slab_hit(eye, unit, min, max) else {
            continue;
        };
        if dist > max_dist {
            continue;
        }
        let replace = match best {
            None => true,
            Some((best_dist, best_id, _)) => {
                dist < best_dist || (dist == best_dist && inst.id < best_id)
            }
        };
        if replace {
            best = Some((dist, inst.id, inst.kind_name.as_str()));
        }
    }
    best.map(|(distance, id, kind_name)| ActorHit {
        id,
        kind_name: kind_name.to_owned(),
        distance,
        point: std::array::from_fn(|i| eye[i] + f64::from(unit[i] * distance)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolation_clamps_and_wraps_yaw_shortest_arc() {
        let motion = [ActorMotion {
            id: 7,
            kind_name: "base:wanderer".into(),
            prev_pos_mm: [0, 64_000, 0],
            curr_pos_mm: [2_000, 64_000, -4_000],
            prev_yaw_mdeg: 350_000,
            curr_yaw_mdeg: 10_000,
            vel_mm_s: [0; 3],
            half_width_mm: 350,
            height_mm: 1_200,
        }];
        let mid = &interpolate_actors(&motion, 0.5)[0];
        assert!((mid.pos[0] - 1.0).abs() < 1e-5);
        assert!((mid.pos[2] + 2.0).abs() < 1e-5);
        assert!(mid.yaw < 1e-5 || (TAU - mid.yaw) < 1e-5);
        assert!((mid.half_width - 0.35).abs() < 1e-5);
        assert!((mid.height - 1.2).abs() < 1e-5);

        let clamped_low = &interpolate_actors(&motion, -2.0)[0];
        assert!((clamped_low.pos[0] - 0.0).abs() < 1e-5);
        let clamped_high = &interpolate_actors(&motion, 3.0)[0];
        assert!((clamped_high.pos[0] - 2.0).abs() < 1e-5);
    }

    fn at_three(id: u64) -> ActorRenderInstance {
        ActorRenderInstance {
            id,
            kind_name: "base:wanderer".into(),
            pos: [3.0, 0.0, 0.0],
            yaw: 0.0,
            tilt: [0.0; 2],
            half_width: 0.5,
            height: 1.5,
        }
    }

    #[test]
    fn raycast_selects_closest_hit_and_respects_bounds() {
        let near = at_three(1);
        let far = ActorRenderInstance {
            id: 2,
            pos: [6.0, 0.0, 0.0],
            ..near.clone()
        };
        let hit = raycast_actors([0.0, 1.0, 0.0], [2.0, 0.0, 0.0], 10.0, &[far, near]).unwrap();
        assert_eq!(hit.id, 1);
        assert!((hit.distance - 2.5).abs() < 1e-5);
        assert!((hit.point[0] - 2.5).abs() < 1e-5);

        assert!(raycast_actors([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 2.0, &[at_three(3)]).is_none());
        assert!(raycast_actors([0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 10.0, &[at_three(4)]).is_none());
        assert!(raycast_actors([0.0, 1.0, 0.0], [0.0, 0.0, 0.0], 10.0, &[]).is_none());
        // Origin inside AABB returns distance 0.
        let inside = raycast_actors([3.0, 0.5, 0.0], [1.0, 0.0, 0.0], 5.0, &[at_three(5)]).unwrap();
        assert_eq!(inside.id, 5);
        assert!((inside.distance - 0.0).abs() < 1e-5);
    }

    #[test]
    fn a_tipped_actor_is_hit_where_it_is_drawn() {
        // 躺倒的：头朝 +z，脚还在原处。
        let lying = ActorRenderInstance {
            id: 1,
            kind_name: "base:wanderer".into(),
            pos: [0.0, 5.0, 0.0],
            yaw: 0.0,
            tilt: [std::f32::consts::FRAC_PI_2, 0.0],
            half_width: 0.3,
            height: 1.8,
        };
        let lying = [lying];
        let down = |z| raycast_actors([0.0, 9.0, z], [0.0, -1.0, 0.0], 9.0, &lying);
        assert!(down(1.5).is_some());
        assert!(down(-1.5).is_none());
    }

    /// 准星打生物在世界尽头和原点一样准。
    #[test]
    fn a_ray_hits_the_same_far_from_the_origin() {
        let shot = |far: f64| {
            let mut a = at_three(1);
            a.pos = a.pos.map(|v| v + far);
            a.tilt = [0.3, 0.2];
            let eye = [far + 0.25, far + 0.75, far + 0.125];
            let hit = raycast_actors(eye, [1.0, 0.0, 0.0], 5.0, &[a]).expect("打得中");
            (hit.distance, hit.point.map(|v| v - far))
        };
        let (near, spot) = shot(0.0);
        for far in [99_999_990_000.0, -99_999_990_000.0] {
            let (distance, at) = shot(far);
            assert!((distance - near).abs() < 1e-3, "{distance} {near}");
            assert!((0..3).all(|i| (at[i] - spot[i]).abs() < 1e-3), "{at:?}");
        }
    }
}
