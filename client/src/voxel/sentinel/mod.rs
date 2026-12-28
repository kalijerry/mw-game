//! 炽隙守卫的造型与动作：玄武岩重甲、铜边、缝里透熔光的长戟卫士。
//!
//! [`sentinel_mesh`] 是纯函数：给出脚底位置、朝向和 [`SentinelPose`]，出盒子网格。
//! 单位 1/40 格，正面朝 -Z。动作由 [`SentinelTracker`] 从实体快照推。

mod body;
mod motion;
#[cfg(test)]
mod tests;
mod track;

pub use motion::SentinelAction;
pub use track::{SentinelSight, SentinelTracker};

use crate::voxel::boxes::Rig;
use crate::voxel::mesh::ChunkMesh;
use crate::voxel::CHUNK;

/// 走这套造型的生物种类名。
pub const SENTINEL_KIND: &str = "base:rift_sentinel";

/// 贴图位的名字后缀，下标即 [`SentinelDraw::tiles`]。
pub const SENTINEL_TILE_SLOTS: [&str; 6] = ["basalt", "cloth", "bronze", "dark", "ember", "glow"];

/// 这一刻的样子。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SentinelPose {
    /// 正在做什么。
    pub action: SentinelAction,
    /// 动作开始后的秒数。
    pub time: f32,
}

/// 画一只要的东西。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SentinelDraw {
    /// 脚底的世界坐标。
    pub feet: [f64; 3],
    /// 朝向，弧度，约定同生物。
    pub yaw: f32,
    /// 姿势。
    pub pose: SentinelPose,
    /// 走过的步子，弧度；腿按它摆，停下不滑步。
    pub stride: f32,
    /// 挨打变红的强度，0..=1。
    pub hurt: f32,
    /// 按 [`SENTINEL_TILE_SLOTS`] 顺序的驻留贴图槽。
    pub tiles: [u16; 6],
    /// 方块光与天光。
    pub light: [u8; 2],
}

/// 一只炽隙守卫的网格。
pub fn sentinel_mesh(draw: &SentinelDraw, revision: u64) -> ChunkMesh {
    let key = draw.feet.map(|v| (v / f64::from(CHUNK)).floor() as i64);
    let feet: [f32; 3] =
        std::array::from_fn(|i| (draw.feet[i] - (key[i] * i64::from(CHUNK)) as f64) as f32);
    let mut mesh = ChunkMesh {
        key,
        revision,
        ..ChunkMesh::default()
    };
    let motion = motion::of(&draw.pose, draw.stride);
    let mut rig = Rig::new(&mut mesh.opaque, feet, draw.yaw, draw.tiles, draw.light, 1.);
    body::build(&mut rig, &motion);
    if draw.hurt > 0. {
        for v in &mut mesh.opaque.vertices {
            crate::voxel::vertex::flags::apply_hurt(&mut v.ao, &mut v.flags, draw.hurt);
        }
    }
    mesh
}
