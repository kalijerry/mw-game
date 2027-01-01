//! 一次交付的地形、光源和附着空间增量。
use super::Stamp;
use crate::voxel::{ChunkMesh, Placement, RingBend, SpaceId};
use serde::{Deserialize, Serialize};

/// 一个空间这一帧的画面。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpaceFrame {
    pub id: SpaceId,
    pub place: Placement,
    /// 和上一帧接不上，这一帧不算运动。
    pub cut: bool,
    /// 太远或融进雾里，这一帧不画；网格留在渲染器上。
    pub hidden: bool,
    /// 弯成大环的空间给出尺寸，平直的为 `None`。
    pub bend: Option<RingBend>,
    #[serde(with = "super::codec::meshes")]
    pub meshes: Vec<ChunkMesh>,
    pub removed: Vec<[i32; 3]>,
}

/// 全部空间这一帧的画面。先去掉 `gone`，再处理 `frames`。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpaceDraws {
    pub gone: Vec<SpaceId>,
    pub frames: Vec<SpaceFrame>,
}

/// 一次流式提交。先删后加，同键重载也必须重新分配加载代次。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Changes {
    pub removed: Vec<[i64; 3]>,
    #[serde(with = "super::codec::meshes")]
    pub meshes: Vec<ChunkMesh>,
    pub spaces: SpaceDraws,
    /// None 沿用上一份，Some(empty) 清除。
    pub liquids: Option<Vec<u16>>,
    /// 每次交付均为当前集合。空集合表示全部干船舱已消失。
    pub hulls: Vec<crate::voxel::PlacedHull>,
}

/// 按地形、再按各空间的网格顺序排列。加载代次为首次出现的资源提交序号。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeshVersion {
    pub space: Option<SpaceId>,
    pub key: [i64; 3],
    pub load: u64,
    pub revision: u64,
    /// 三角形位置或索引变化。只改光照和材质时为 false。
    pub geometry: bool,
    pub lamps: bool,
}

/// 调用期间只读借用。full 必须先清空旧世界，再应用当前批次。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Batch {
    pub stamp: Stamp,
    pub full: bool,
    pub changes: Changes,
    pub versions: Vec<MeshVersion>,
}
