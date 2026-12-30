//! 掉落物动画的纯数学曲线、四元数姿态推进与阴影衰减计算。

use super::Track;
use crate::voxel::drops::{bob, spin, DropFxCue, DropPose, DropShape, DropVisualInput};
use glam::{Quat, Vec3};

pub(super) const SQUASH_SETTLE_S: f64 = 0.28;
pub(super) const RIGHTING_S: f64 = 0.25;
pub(super) const MERGE_S: f64 = 0.16;
pub(super) const TRACK_TTL_S: f64 = 10.0;
pub(super) const AGE_RESYNC_S: f64 = 0.25;
pub(super) const TIME_EPS: f64 = 1e-6;

/// 拾取幽灵飞入或原地缩淡的持续时长（秒）。
pub const PICKUP_DURATION_S: f64 = 0.18;

const AIR_BASE_SPIN: f32 = 3.2;
const AIR_SPEED_SPIN: f32 = 0.85;
const AIR_MAX_SPIN: f32 = 12.0;
const SQUASH_DECAY: f32 = 18.0;
const SQUASH_OMEGA: f32 = 26.0;
const FLUID_SPIN_RATE: f32 = 0.35;
const FLUID_SWAY_RAD: f32 = 0.16;
const FLUID_LIFT_BASE: f32 = 0.08;
const FLUID_BOB_AMP: f32 = 0.05;
const PICKUP_ARC_HEIGHT: f32 = 0.28;
const MERGE_AMP: f32 = 0.24;
const SHADOW_BASE_ALPHA: f32 = 0.55;
const SHADOW_MAX_HEIGHT: f64 = 3.0;

pub(super) fn update_rot_and_lift(
    s: &mut Track,
    vel: Vec3,
    on_ground: bool,
    in_fluid: bool,
    first: bool,
    dt: f32,
    dt64: f64,
) {
    let t = s.phase_time as f32;
    if in_fluid {
        if !first && !s.was_in_fluid {
            (s.righting_from, s.righting_age) = (s.rot, 0.0);
        }
        s.righting_age = (s.righting_age + dt64).min(RIGHTING_S);
        let ease = smoothstep((s.righting_age / RIGHTING_S) as f32);
        let ph = unit_f32(s.seed) * std::f32::consts::TAU;
        let sx = (t * 1.4 + ph).sin() * FLUID_SWAY_RAD;
        let sz = (t * 1.1 + ph * 1.7).cos() * FLUID_SWAY_RAD * 0.85;
        let target = Quat::from_rotation_y(spin(t * FLUID_SPIN_RATE))
            * Quat::from_rotation_x(sx)
            * Quat::from_rotation_z(sz);
        s.rot = s.righting_from.slerp(target, ease).normalize();
        s.last_lift = (FLUID_LIFT_BASE + (t * 1.5 + ph).sin() * FLUID_BOB_AMP) * ease;
    } else if on_ground {
        if !first && (!s.was_on_ground || s.was_in_fluid) {
            (s.righting_from, s.righting_age) = (s.rot, 0.0);
        }
        s.righting_age = (s.righting_age + dt64).min(RIGHTING_S);
        let ease = smoothstep((s.righting_age / RIGHTING_S) as f32);
        let target = Quat::from_rotation_y(spin(t));
        s.rot = s.righting_from.slerp(target, ease).normalize();
        s.last_lift = bob(t) * ease;
    } else {
        let axis = det_axis(s.seed);
        let spin_axis = (Vec3::new(vel.z, 0.0, -vel.x) + axis * 1.1).normalize_or(axis);
        let omega =
            (AIR_BASE_SPIN + vel.length() * AIR_SPEED_SPIN).clamp(AIR_BASE_SPIN, AIR_MAX_SPIN);
        s.rot = (Quat::from_scaled_axis(spin_axis * (omega * dt)) * s.rot).normalize();
        s.last_lift = 0.0;
    }
}

pub(super) fn combined_scale(
    squash_amp: f32,
    squash_age: f64,
    merge_active: bool,
    merge_age: f64,
) -> [f32; 3] {
    let mut scale = squash_scale(squash_amp, squash_age);
    if merge_active {
        let p = (merge_age / MERGE_S).clamp(0.0, 1.0) as f32;
        let m = 1.0 + (p * std::f32::consts::PI).sin() * (1.0 - 0.35 * p) * MERGE_AMP;
        scale = scale.map(|v| v * m);
    }
    scale
}

pub(super) fn ghost_pose(
    base: DropPose,
    start_pos: [f64; 3],
    start_lift: f32,
    start_rot: Quat,
    elapsed: f64,
    target: Option<[f64; 3]>,
) -> DropPose {
    let u = (elapsed / PICKUP_DURATION_S).clamp(0.0, 1.0) as f32;
    let ease = u * u;
    let (pos, lift, scale, rot) = match target {
        Some(t) => {
            let e64 = f64::from(ease);
            let arc = f64::from(4.0 * u * (1.0 - u) * PICKUP_ARC_HEIGHT);
            let pos = [
                start_pos[0] + (t[0] - start_pos[0]) * e64,
                start_pos[1] + (t[1] - start_pos[1]) * e64 + arc,
                start_pos[2] + (t[2] - start_pos[2]) * e64,
            ];
            let s = (1.0 - 0.8 * ease).max(0.0);
            let rot = (Quat::from_rotation_y(ease * 3.5) * start_rot).normalize();
            (pos, start_lift * (1.0 - ease), [s; 3], rot)
        }
        None => {
            let s = (1.0 - ease).max(0.0);
            let rot = (Quat::from_rotation_y(u * 4.0) * start_rot).normalize();
            (start_pos, start_lift + u * 0.12, [s; 3], rot)
        }
    };
    let shadow_alpha = shadow_alpha_at(pos[1] + f64::from(lift), base.ground_y) * (1.0 - u);
    DropPose {
        pos,
        lift,
        rot,
        scale,
        shadow_alpha,
        ..base
    }
}

pub(super) fn squash_scale(amp: f32, age: f64) -> [f32; 3] {
    if amp <= 0.0 {
        return [1.0; 3];
    }
    let t = age as f32;
    let s = amp * (-SQUASH_DECAY * t).exp() * (SQUASH_OMEGA * t).cos();
    [
        (1.0 + s).max(0.4),
        (1.0 - 2.0 * s).max(0.4),
        (1.0 + s).max(0.4),
    ]
}

pub(super) fn shadow_alpha_at(y: f64, ground_y: f64) -> f32 {
    let t = ((y - ground_y).max(0.0) / SHADOW_MAX_HEIGHT).clamp(0.0, 1.0) as f32;
    SHADOW_BASE_ALPHA * (1.0 - t) * (1.0 - t)
}

pub(super) fn initial_rot(seed: u64, on_ground: bool, in_fluid: bool, age: f32) -> Quat {
    if on_ground {
        Quat::from_rotation_y(spin(age))
    } else if in_fluid {
        Quat::from_rotation_y(spin(age * FLUID_SPIN_RATE))
    } else {
        Quat::from_scaled_axis(det_axis(seed) * (unit_f32(seed) * std::f32::consts::TAU))
    }
}

pub(super) fn primary_tile(shape: DropShape) -> u16 {
    match shape {
        DropShape::Cube { tiles } => tiles[2],
        DropShape::Sprite { tile } => tile,
        DropShape::Gear { tiles, .. } => tiles[0],
    }
}

pub(super) fn clean_f32(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

pub(super) fn seed_for(id: u64) -> u64 {
    let mut x = id.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

pub(super) fn init_or_advance_clock(
    s: &mut Track,
    first: bool,
    on_ground: bool,
    in_fluid: bool,
    input_age: f32,
    vel_y: f32,
    dt64: f64,
) {
    if first {
        s.initialized = true;
        s.phase_time = f64::from(input_age) + dt64;
        s.prev_input_age = input_age;
        s.rot = initial_rot(s.seed, on_ground, in_fluid, input_age);
        s.righting_from = s.rot;
        s.righting_age = if on_ground || in_fluid {
            RIGHTING_S
        } else {
            0.0
        };
        (s.was_on_ground, s.was_in_fluid, s.last_vel_y) = (on_ground, in_fluid, vel_y);
    } else {
        s.phase_time += dt64;
        if (input_age - s.prev_input_age).abs() > 1e-5
            && (f64::from(input_age) - s.phase_time).abs() > AGE_RESYNC_S
        {
            s.phase_time = f64::from(input_age);
        }
        s.prev_input_age = input_age;
    }
}

pub(super) fn update_timers(
    s: &mut Track,
    input: &DropVisualInput,
    first: bool,
    dt64: f64,
    cues: &mut Vec<DropFxCue>,
) {
    let on_ground = input.flags & crate::voxel::drops::drop_flags::ON_GROUND != 0;
    let in_fluid = input.flags & crate::voxel::drops::drop_flags::IN_FLUID != 0;
    let bounced = input.flags & crate::voxel::drops::drop_flags::BOUNCED != 0;
    let merged = input.flags & crate::voxel::drops::drop_flags::MERGED != 0;
    let impact = clean_f32(input.impact_speed).max(0.0);
    if on_ground {
        (s.ground_y, s.has_ground) = (input.pos[1], true);
    } else if !s.has_ground || input.pos[1] < s.ground_y {
        (s.ground_y, s.has_ground) = (input.pos[1].floor(), true);
    }
    let just_landed = !first && !s.was_on_ground && on_ground && !in_fluid;
    if (bounced && !s.was_bounced) || just_landed {
        let speed = if impact > 0.0 {
            impact
        } else {
            (-s.last_vel_y).max(0.0)
        };
        (s.squash_amp, s.squash_age) = ((speed * 0.045).clamp(0.06, 0.22), dt64);
        cues.push(DropFxCue::LandingDust {
            pos: [input.pos[0], s.ground_y, input.pos[2]],
            strength: (speed / 8.0).clamp(0.15, 1.0),
            tile: primary_tile(input.shape),
        });
    } else if s.squash_amp > 0.0 {
        s.squash_age += dt64;
        if s.squash_age >= SQUASH_SETTLE_S {
            (s.squash_amp, s.squash_age) = (0.0, 0.0);
        }
    }
    if s.merge_active {
        s.merge_age += dt64;
        if s.merge_age + TIME_EPS >= MERGE_S {
            (s.merge_active, s.merge_age) = (false, 0.0);
        }
    }
    if merged && !s.was_merged && !s.merge_cue_suppressed {
        (s.merge_active, s.merge_age) = (true, dt64);
        cues.push(DropFxCue::MergePop { pos: input.pos });
    }
    s.merge_cue_suppressed = false;
}

pub(super) fn build_drop_pose(input: &DropVisualInput, s: &Track) -> DropPose {
    let scale = combined_scale(s.squash_amp, s.squash_age, s.merge_active, s.merge_age);
    DropPose {
        id: input.id,
        pos: input.pos,
        lift: s.last_lift,
        rot: s.rot,
        scale,
        ground_y: s.ground_y,
        shadow_alpha: shadow_alpha_at(input.pos[1] + f64::from(s.last_lift), s.ground_y),
        shape: input.shape,
        copies: input.copies.clamp(1, 5),
        item_id: input.item_id,
        block_light: input.block_light,
        sky_light: input.sky_light,
        seed: s.seed,
    }
}

fn smoothstep(u: f32) -> f32 {
    let x = u.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn unit_f32(seed: u64) -> f32 {
    ((seed >> 40) as u32) as f32 / ((1u32 << 24) as f32)
}

fn det_axis(seed: u64) -> Vec3 {
    let f = |sh: u32| (((seed >> sh) & 0xffff) as f32 / 65535.0) * 2.0 - 1.0;
    Vec3::new(f(0), f(16), f(32)).normalize_or(Vec3::new(0.7, 0.4, 0.6).normalize())
}
