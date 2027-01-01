//! Backend-independent scenery in world units, shared by the renderer and its callers.
pub mod armor_overlay;
mod cargo;
pub mod crack;
pub mod outline;

use glam::{DVec3, Vec3};

/// 垂直视野（弧度）：设置里给了角度就用它（限制在 30 到 120 度），
/// 没给（0）沿用旧的按宽高比取的默认值。
pub fn fovy(fov_degrees: f32, aspect: f32) -> f32 {
    if fov_degrees > 0. {
        fov_degrees.clamp(30., 120.).to_radians()
    } else {
        2.0 * (0.87 / aspect).clamp(0.54, 0.97).atan()
    }
}

/// 沿用两个桌面后端的传送判据，单位为格。
pub const CAMERA_JUMP: f64 = 8.0;
/// 相机未指定远平面时的距离，单位为格。
pub const DEFAULT_FAR: f32 = 220.0;

/// Immutable scene data, independent of the scheduler and GPU.
pub struct Frame<'a> {
    pub eye: DVec3,
    pub forward: Vec3,
    /// 镜头的上方，不必与 `forward` 垂直。平时是 `Vec3::Y`，在大环上会歪甚至倒过来。
    pub up: Vec3,
    pub seconds: f32,
    pub landscape: &'a [Cube],
    pub structures: &'a [Cube],
    pub revision: u64,
    pub moving: &'a [Cube],
    /// 垂直视野（度）；0 表示沿用旧的按宽高比取的默认值。
    pub fov: f32,
    /// 远裁剪面（方块）；0 表示默认 220。视距拉远后要跟着加大，否则远景被裁掉。
    pub far: f32,
}

pub use cargo::{cargo_cubes, flow_cubes, CargoMark, FluidMark};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cube {
    pub center: [f64; 3],
    pub size: [f32; 3],
    pub color: u32,
    pub glow: f32,
}
