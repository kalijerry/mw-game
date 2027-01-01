//! `Renderer` 的世界体素（64 位 `Coord`、`ChunkMesh`、`TileSet`）、雾效、线框与异步截图公开方法。
use std::path::PathBuf;

use crate::mesh_convert::RawWorldVertex;
use crate::origin::{Coord, RenderOrigin};
use crate::shot_queue::ShotOutcome;
use crate::tiles::TileSet;
use crate::types::FogConfig;
use crate::Renderer;

impl Renderer {
    /// 配置距离雾起止范围与开关。
    pub fn set_fog(&mut self, fog: FogConfig) {
        self.inner.set_fog(fog);
    }

    /// 开关线框填充模式（影响立方体与体素几何通道，便于调试）。
    pub fn set_wireframe(&mut self, on: bool) {
        self.inner.set_wireframe(on);
    }

    /// 返回当前是否开启线框模式。
    pub fn wireframe(&self) -> bool {
        self.inner.wireframe()
    }

    /// 返回当前 64 位对齐的渲染原点。
    pub fn render_origin(&self) -> RenderOrigin {
        self.inner.render_origin()
    }

    /// 上传或替换方块 `TileSet` 2D 纹理数组。
    pub fn set_tiles(&mut self, tiles: &TileSet) -> Result<(), String> {
        self.inner.set_tiles(tiles)
    }

    /// 清空旧世界的区块和附着空间。贴图和管线保留。
    pub fn clear_scene_meshes(&mut self) {
        self.inner.clear_scene_meshes();
    }

    /// 核对指定地形区块是否实际驻留。
    pub fn has_scene_mesh(&self, key: [Coord; 3]) -> bool {
        self.inner.has_scene_mesh(key)
    }

    /// 返回当前绑定的纹理数组层数。
    pub fn tile_count(&self) -> usize {
        self.inner.tile_count()
    }

    /// 按 64 位 [`Coord`] 区块键上传旧版 `VoxelVertex` 区块网格（修订号不高于已存版本时忽略）。
    pub fn upload_chunk_coord(
        &mut self,
        key: [Coord; 3],
        revision: u64,
        vertices: &[crate::types::VoxelVertex],
        indices: &[u32],
    ) -> bool {
        self.inner.upload_chunk(key, revision, vertices, indices)
    }

    /// 按 64 位 [`Coord`] 区块键移除旧版 `VoxelVertex` 区块网格。
    pub fn remove_chunk_coord(&mut self, key: [Coord; 3]) -> bool {
        self.inner.remove_chunk(key)
    }

    /// 上传 `mw_scene::voxel::ChunkMesh`（`opaque` / `translucent` 分层与 64 位区块键）。
    pub fn upload_chunk_mesh(&mut self, mesh: &mw_scene::voxel::ChunkMesh) -> bool {
        self.inner.upload_chunk_mesh(mesh)
    }

    /// 上传对齐 `crates/mw-world/src/mesh.rs::ChunkMesh` 的分层原始顶点网格。
    #[allow(clippy::too_many_arguments)]
    pub fn upload_chunk_layers(
        &mut self,
        key: [Coord; 3],
        revision: u64,
        opaque_verts: &[RawWorldVertex],
        opaque_indices: &[u32],
        trans_verts: &[RawWorldVertex],
        trans_indices: &[u32],
    ) -> bool {
        self.inner.upload_chunk_layers(
            key,
            revision,
            opaque_verts,
            opaque_indices,
            trans_verts,
            trans_indices,
        )
    }

    /// 移除指定 64 位坐标的分层世界体素区块。
    pub fn remove_chunk_mesh(&mut self, key: [Coord; 3]) -> bool {
        self.inner.remove_chunk_mesh(key)
    }

    /// 返回当前常驻显存的分层世界体素区块数。
    pub fn world_chunk_count(&self) -> usize {
        self.inner.world_chunk_count()
    }

    /// 登记异步截图路径：下一帧绘制完成后非阻塞回读并写入 PNG，通过 [`Self::take_shot_outcomes`] 回收。
    pub fn request_screenshot(&mut self, path: PathBuf) {
        self.inner.request_screenshot(path);
    }

    /// 轮询并取走已完成或失败的截图回报（同时包含同步 `snapshot` 与异步队列）。
    pub fn take_shot_outcomes(&mut self) -> Vec<ShotOutcome> {
        self.inner.take_shot_outcomes()
    }
}
