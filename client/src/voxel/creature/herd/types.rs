//! 合批生物的帧数据结构与借用输入类型，从 `herd.rs` 拆分以控制单文件规模。

use super::fill;
use crate::voxel::actor_anim::ActorAnim;
use crate::voxel::actor_mesh::ActorDraw;
use crate::voxel::actor_tip::Tip;
use crate::voxel::actors::ActorRenderInstance;
use crate::voxel::creature::pose::Joints;
use crate::voxel::creature::CreatureSkin;
use crate::voxel::mesh::ChunkMesh;

/// 一只生物这一帧的样子。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CreatureInstance {
    /// 稳定编号，后端据此找到同一只上一帧的姿势。
    pub id: u64,
    /// 脚底，世界坐标。
    pub feet: [f64; 3],
    pub scale: f32,
    /// 整只的转动：先转朝向，再侧倒、前倾，最后跟着地面歪。
    pub turn: [f32; 4],
    /// 只有朝向的转角。明暗按歪倒之前的朝向算，和逐顶点的画法一样。
    pub yaw: f32,
    pub joints: Joints,
    /// 方块光与天光，0..=255。
    pub light: [u8; 2],
    /// 受击变红的级别，0..=4。
    pub hurt: u8,
}

/// 一个 [`CreatureInstance`] 上传时的字节数。
pub const CREATURE_BYTES: usize = 80;

impl CreatureInstance {
    /// 上传布局，全是小端单精度浮点：脚底减去渲染原点 `origin`（x、z）、大小、整只的转动、
    /// 十个关节量、朝向；最后四个字节是两份光照、受击级别和空位。
    pub fn to_bytes(&self, origin: [i64; 2]) -> [u8; CREATURE_BYTES] {
        fill::to_bytes(self, origin)
    }
}

/// 同一造型的一段连续实例。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreatureRun {
    /// 造型编号，即 [`super::Herd::shapes`] 的下标。
    pub shape: u32,
    pub first: u32,
    pub count: u32,
}

/// 一帧里合批画的全部生物。
#[derive(Clone, Debug, Default)]
pub struct CreatureFrame {
    pub instances: Vec<CreatureInstance>,
    pub runs: Vec<CreatureRun>,
    /// 镜头近处几只的网格。逐光线的倒影按面查找，用不上实例。
    pub near: Vec<ChunkMesh>,
}

/// 逐光线的倒影收哪些面：离 `eye` 不到 `reach` 格的，最近的 `faces` 个。
#[derive(Clone, Copy, Debug)]
pub struct MirrorReach {
    pub eye: [f64; 3],
    pub reach: f32,
    pub faces: usize,
}

/// 供 [`super::Herd::pose_inputs`] 使用的借用输入，避免热路径复制字符串和造型引用计数。
#[derive(Clone, Copy)]
pub struct PoseInput<'a> {
    pub actor: &'a ActorRenderInstance,
    pub skin: &'a CreatureSkin,
    pub down: bool,
    pub tip: Tip,
    pub anim: ActorAnim,
    pub block_light: u8,
    pub sky_light: u8,
    pub hurt: f32,
}

impl<'a> PoseInput<'a> {
    pub(super) fn from_draw(draw: &'a ActorDraw, skin: &'a CreatureSkin) -> Self {
        Self {
            actor: &draw.actor,
            skin,
            down: skin.down,
            tip: draw.tip,
            anim: draw.anim,
            block_light: draw.block_light,
            sky_light: draw.sky_light,
            hurt: draw.hurt,
        }
    }
}
