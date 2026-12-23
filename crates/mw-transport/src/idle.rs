//! 没人坐的船继续漂：位置和朝向用实体台账的整数单位，宿主不必认识 [`Boat`] 的内部状态。

use crate::{flip_yaw, Boat, BoatDrive, BoatParams};
use glam::{DVec3, Vec3};
use mw_coord::Coord;
use mw_physics::PhysicsRegistry;
use mw_player::VoxelView;

/// 慢到这样就当它停住了，格/秒。
const STILL: f32 = 0.01;

/// 一条空船推进 `dt` 秒：给出新位置（毫米）和速度（格/秒），停稳了速度是 `None`。
pub fn drift_boat<V: VoxelView + ?Sized>(
    v: &V,
    physics: &PhysicsRegistry,
    pos_mm: [Coord; 3],
    yaw_mdeg: i32,
    vel: [f32; 3],
    dt: f32,
) -> ([Coord; 3], Option<[f32; 3]>) {
    let p = BoatParams::default();
    let at = DVec3::from(pos_mm.map(|v| v as f64 / 1_000.0));
    let yaw = flip_yaw((yaw_mdeg as f32 / 1_000.0).to_radians());
    let mut boat = Boat::resume(v, &p, at, yaw, Vec3::from(vel));
    boat.step(v, &p, physics, BoatDrive::default(), dt);
    let next = boat.pos.to_array().map(|v| (v * 1_000.0).round() as Coord);
    let still = next == pos_mm && boat.vel.length() < STILL;
    (next, (!still).then(|| boat.vel.to_array()))
}
