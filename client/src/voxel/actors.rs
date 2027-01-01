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
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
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
    actors.iter().map(|a| a.shown(alpha)).collect()
}

impl ActorMotion {
    /// Where this actor is drawn at `alpha` between its two poses.
    pub fn shown(&self, alpha: f32) -> ActorRenderInstance {
        let t = alpha.clamp(0.0, 1.0);
        let pos = std::array::from_fn(|i| {
            let p0 = self.prev_pos_mm[i] as f64;
            let p1 = self.curr_pos_mm[i] as f64;
            (p0 + (p1 - p0) * f64::from(t)) / 1_000.0
        });
        ActorRenderInstance {
            id: self.id,
            kind_name: self.kind_name.clone(),
            pos,
            yaw: lerp_yaw_radians(self.prev_yaw_mdeg, self.curr_yaw_mdeg, t),
            tilt: if self.kind_name == ARROW_KIND {
                [lean_of(self.vel_mm_s), 0.0]
            } else {
                [0.0; 2]
            },
            half_width: (self.half_width_mm.max(0) as f32) / 1_000.0,
            height: (self.height_mm.max(0) as f32) / 1_000.0,
        }
    }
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
mod tests;
