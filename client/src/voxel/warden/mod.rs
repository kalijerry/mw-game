//! 界核守卫首领的造型与动作：象牙石甲、靛蓝身子，长颈长尾和一对晶刃翼的飞兽。
//! 部件能各自歪斜、骨架多节，超出了通用生物表，单独成模块。
//!
//! 纯函数：给出脚底位置、朝向和 [`WardenPose`]，往网格里添盒子。单位 1/40 格，正面朝 -Z。

mod motion;
#[cfg(test)]
mod tests;
mod track;
mod wyrm;

pub use motion::WardenAction;
pub use track::{WardenSight, WardenTracker};

use crate::voxel::boxes::Rig;
use crate::voxel::mesh::{ChunkMesh, MeshPart};
use crate::voxel::CHUNK;

/// 整只放大的倍数：首领要比玩家高出一大截。
const SIZE: f32 = 1.35;

/// 走这套造型的生物种类名。
pub const WARDEN_KIND: &str = "base:sanctum_warden";

/// 贴图位的名字后缀，下标即 [`WardenDraw::tiles`]。
pub const WARDEN_TILE_SLOTS: [&str; 6] = ["plate", "body", "gold", "deep", "blade", "core"];

/// 这一刻的样子。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WardenPose {
    /// 正在做什么。
    pub action: WardenAction,
    /// 动作开始后的秒数。
    pub time: f32,
    /// 护盾是否还在。
    pub shield: bool,
}

/// 画一只守卫要的东西。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WardenDraw {
    /// 脚底的世界坐标。
    pub feet: [f64; 3],
    /// 朝向，弧度，约定同生物。
    pub yaw: f32,
    /// 姿势。
    pub pose: WardenPose,
    /// 正从哪个姿势过渡过来，以及新姿势已占几成。
    pub from: Option<(WardenPose, f32)>,
    /// 一直走着的钟，秒；护盾和尾巴按它转，换动作不跳。
    pub clock: f32,
    /// 挨打变红的强度，0..=1。
    pub hurt: f32,
    /// 按 [`WARDEN_TILE_SLOTS`] 顺序的驻留贴图槽。
    pub tiles: [u16; 6],
    /// 方块光与天光。
    pub light: [u8; 2],
}

/// 一只守卫的网格。
pub fn warden_mesh(draw: &WardenDraw, revision: u64) -> ChunkMesh {
    let key = draw.feet.map(|v| (v / f64::from(CHUNK)).floor() as i64);
    let feet: [f32; 3] =
        std::array::from_fn(|i| (draw.feet[i] - (key[i] * i64::from(CHUNK)) as f64) as f32);
    let mut mesh = ChunkMesh {
        key,
        revision,
        ..ChunkMesh::default()
    };
    push_warden(&mut mesh.opaque, feet, draw);
    mesh
}

fn push_warden(out: &mut MeshPart, feet: [f32; 3], draw: &WardenDraw) {
    let mut motion = motion::of(&draw.pose, draw.clock);
    if let Some((old, k)) = draw.from {
        motion = motion::of(&old, draw.clock).toward(motion, k);
    }
    let first = out.vertices.len();
    let mut rig = Rig::new(out, feet, draw.yaw, draw.tiles, draw.light, SIZE);
    wyrm::build(&mut rig, &motion);
    if draw.hurt > 0. {
        for v in &mut out.vertices[first..] {
            crate::voxel::vertex::flags::apply_hurt(&mut v.ao, &mut v.flags, draw.hurt);
        }
    }
}
