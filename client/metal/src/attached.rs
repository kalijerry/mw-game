//! 原生 Metal 附着空间、动态实体网格、实例化机器部件与旋转线框通道。
//!
//! 区块键统一为 64 位 [`Coord`]；附着空间摆放矩阵、机器部件姿态及旋转线框坐标均在
//! CPU 侧保留双精度，仅在绘制编码前减去当前 [`RenderOrigin`] 转为 `f32`。

#[cfg(target_os = "macos")]
mod dynamic_ring;
#[cfg(all(test, target_os = "macos"))]
mod dynamic_ring_tests;
#[cfg(target_os = "macos")]
mod gpu;
#[cfg(target_os = "macos")]
mod mesh;
#[cfg(target_os = "macos")]
mod parts;
#[cfg(target_os = "macos")]
mod spaces;
#[cfg(target_os = "macos")]
mod turned;

use glam::Quat;
use mw_scene::scene::Cube;
use mw_scene::voxel::parts::PartFrame;
use mw_scene::voxel::{ChunkMesh, MeshPart, Placement, RingBend, SpaceId};

use crate::origin::Coord;
use crate::Renderer;

impl Renderer {
    /// 移除指定附着空间及其全部显存网格。
    pub fn remove_space(&mut self, id: SpaceId) {
        self.inner.remove_space(id);
    }

    /// 移除指定附着空间内的单个区块（64 位 [`Coord`]）。
    pub fn remove_space_chunk(&mut self, id: SpaceId, key: [Coord; 3]) {
        self.inner.remove_space_chunk(id, key);
    }

    /// 设置附着空间的大环弯曲参数（影响远景雾距倍数等）。
    pub fn bend_space(&mut self, id: SpaceId, ring: RingBend) {
        self.inner.bend_space(id, ring);
    }

    /// 上传附着空间的新区块网格列表。
    pub fn upload_space(&mut self, id: SpaceId, meshes: &[ChunkMesh]) {
        self.inner.upload_space(id, meshes);
    }

    /// 隐藏附着空间（保留已上传网格，仅停止绘制）。
    pub fn hide_space(&mut self, id: SpaceId) {
        self.inner.hide_space(id);
    }

    /// 更新附着空间的世界摆放位姿（`cut` 预留给时域运动切断）。
    pub fn place_space(&mut self, id: SpaceId, place: Placement, cut: bool) {
        self.inner.place_space(id, place, cut);
    }

    /// 当前登记的附着空间数量。
    pub fn space_count(&self) -> usize {
        self.inner.space_count()
    }

    /// 整批替换本帧动态实体网格（掉落物、生物、载具部件、他机玩家与碎片）。
    pub fn set_dynamic_meshes(&mut self, meshes: &[ChunkMesh]) {
        self.inner.set_dynamic_meshes(meshes);
    }

    /// 整批替换第一人称本机模型（目前仅保留计数以备阴影/倒影通道消费）。
    pub fn set_unseen_meshes(&mut self, meshes: &[ChunkMesh]) {
        self.inner.set_unseen_meshes(meshes);
    }

    /// 当前动态实体网格数。
    pub fn dynamic_mesh_count(&self) -> usize {
        self.inner.dynamic_mesh_count()
    }

    /// 是否已上传实例化机器部件静态形状库。
    pub fn has_part_shapes(&self) -> bool {
        self.inner.has_part_shapes()
    }

    /// 上传实例化机器部件形状库（下标对应 [`mw_scene::voxel::parts::PartRun::shape`]）。
    pub fn set_part_shapes(&mut self, meshes: &[MeshPart]) {
        self.inner.set_part_shapes(meshes);
    }

    /// 更新本帧实例化机器部件姿态。
    pub fn set_parts(&mut self, frame: &PartFrame) {
        self.inner.set_parts(frame);
    }

    /// 设置跟随附着空间旋转的线框/标记立方体（如附着空间瞄准框）。
    pub fn set_turned(&mut self, cubes: &[(Cube, Quat)]) {
        self.inner.set_turned(cubes);
    }

    /// 当前待绘制的旋转线框立方体数。
    pub fn turned_count(&self) -> usize {
        self.inner.turned_count()
    }
}

#[cfg(target_os = "macos")]
pub(crate) use self::gpu::AttachedPass;
