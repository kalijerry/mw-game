//! 没人坐的船继续漂、矿车继续滚：位置和朝向用实体台账的整数单位，宿主不必自己换算。

use crate::{
    flip_yaw, Boat, BoatDrive, BoatParams, CartDrive, CartImpact, CartParams, RailView, Wagon,
};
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

/// 一辆空矿车推进 `dt` 秒：给出新位置（毫米）、朝向（毫度）和状态。
///
/// `was` 是上一步给出的状态，没有就按位置和朝向从静止算起；停稳了状态是 `None`。
pub fn drift_cart<V: VoxelView + ?Sized, R: RailView + ?Sized>(
    v: &V,
    rails: &R,
    physics: &PhysicsRegistry,
    pose: ([Coord; 3], i32),
    was: Option<Wagon>,
    dt: f32,
) -> ([Coord; 3], i32, Option<Wagon>) {
    let (next, yaw, cart, _) =
        drift_cart_driven(v, rails, physics, pose, was, CartDrive::default(), dt);
    (next, yaw, cart)
}

/// 按实体台账整数单位（毫米位置、毫度朝向）在铁轨或地面上构造矿车状态。
pub fn wagon_at_mm<R: RailView + ?Sized>(rails: &R, pos_mm: [Coord; 3], yaw_mdeg: i32) -> Wagon {
    let at = DVec3::from(pos_mm.map(|v| v as f64 / 1_000.0));
    Wagon::at(
        rails,
        at,
        flip_yaw((yaw_mdeg as f32 / 1_000.0).to_radians()),
    )
}

/// 同 [`drift_cart`]，但允许传入驱动输入（例如动力炉矿车）并返回本步最大碰撞速度。
pub fn drift_cart_driven<V: VoxelView + ?Sized, R: RailView + ?Sized>(
    v: &V,
    rails: &R,
    physics: &PhysicsRegistry,
    (pos_mm, yaw_mdeg): ([Coord; 3], i32),
    was: Option<Wagon>,
    drive: CartDrive,
    dt: f32,
) -> ([Coord; 3], i32, Option<Wagon>, CartImpact) {
    let mut cart = was.unwrap_or_else(|| {
        let at = DVec3::from(pos_mm.map(|v| v as f64 / 1_000.0));
        Wagon::at(
            rails,
            at,
            flip_yaw((yaw_mdeg as f32 / 1_000.0).to_radians()),
        )
    });
    let p = CartParams::default();
    let impact = cart.step_with_impact(v, rails, &p, physics, drive, dt);
    let next = cart
        .pos()
        .to_array()
        .map(|v| (v * 1_000.0).round() as Coord);
    let yaw = (flip_yaw(cart.yaw()).to_degrees() * 1_000.0).round() as i32 % 360_000;
    let still = next == pos_mm && cart.vel().length() < STILL;
    (next, yaw, (!still).then_some(cart), impact)
}
