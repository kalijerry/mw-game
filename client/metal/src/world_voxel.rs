//! macOS 原生世界体素分层存储与绘制（`opaque` / `translucent` + `TileSet` 纹理数组）。
//!
//! 区块键统一为 64 位 [`Coord`]；每帧编码前用双精度减去当前 [`RenderOrigin`] 得到
//! 单精度偏移，半透明网格按到相机的双精度距离由远到近排序后关闭深度写入混合绘制。
mod pipeline;

use std::collections::HashMap;

use glam::DVec3;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLCompareFunction, MTLDepthStencilState, MTLDevice, MTLRenderCommandEncoder,
    MTLRenderPipelineState, MTLTexture, MTLTriangleFillMode,
};

pub(crate) use self::pipeline::world_vertex_descriptor;
use self::pipeline::{
    build_translucent_pipeline, draw_part, draw_shadow_part, make_depth, upload_part, GpuPart,
};
use crate::device::MetalDevice;
use crate::mesh_convert::{convert_raw_part, convert_scene_part, RawWorldVertex, WorldVoxelVertex};
use crate::origin::{Coord, RenderOrigin};
use crate::scene::build_mrt_pipeline;
use crate::shader::{compile_library, BindingSlot, ResourceMapEntry, WORLD_VOXEL_WGSL};
use crate::tiles::{TileArray, TileSet, TILE_PAGES};

struct WorldChunkGpu {
    revision: u64,
    opaque: Option<GpuPart>,
    translucent: Option<GpuPart>,
}

/// 分层世界体素区块仓库与着色器管线。
pub(crate) struct WorldVoxelStore {
    opaque_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    translucent_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    depth_opaque: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    depth_translucent: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    tiles: TileArray,
    chunks: HashMap<[Coord; 3], WorldChunkGpu>,
}

impl WorldVoxelStore {
    /// 编译世界体素着色器，创建不透明/半透明管线与默认占位 `TileArray`。
    pub(crate) fn new(device: &MetalDevice) -> Result<Self, String> {
        let bindings = [
            ResourceMapEntry {
                group: 0,
                binding: 0,
                slot: BindingSlot::Buffer(0),
            },
            ResourceMapEntry {
                group: 0,
                binding: 1,
                slot: BindingSlot::Texture(0),
            },
            ResourceMapEntry {
                group: 0,
                binding: 2,
                slot: BindingSlot::Sampler(0),
            },
            ResourceMapEntry {
                group: 0,
                binding: 3,
                slot: BindingSlot::Buffer(2),
            },
            ResourceMapEntry {
                group: 0,
                binding: 4,
                slot: BindingSlot::Texture(1),
            },
            ResourceMapEntry {
                group: 0,
                binding: 5,
                slot: BindingSlot::Texture(2),
            },
            ResourceMapEntry {
                group: 0,
                binding: 6,
                slot: BindingSlot::Texture(3),
            },
            ResourceMapEntry {
                group: 0,
                binding: 7,
                slot: BindingSlot::Texture(4),
            },
        ];
        let lib = compile_library(&device.raw, WORLD_VOXEL_WGSL, &bindings)?;
        let vd = world_vertex_descriptor();
        let opaque_pso =
            build_mrt_pipeline(device, &lib, "vs_world", "fs_world_opaque", Some(&vd))?;
        let translucent_pso = build_translucent_pipeline(device, &lib, &vd)?;

        let depth_opaque = make_depth(&device.raw, MTLCompareFunction::Less, true)?;
        let depth_translucent = make_depth(&device.raw, MTLCompareFunction::Less, false)?;
        let tiles = TileArray::fallback_white(&device.raw)?;

        Ok(Self {
            opaque_pso,
            translucent_pso,
            depth_opaque,
            depth_translucent,
            tiles,
            chunks: HashMap::new(),
        })
    }

    /// 上传并替换当前方块纹理数组。
    pub(crate) fn set_tiles(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        tiles: &TileSet,
    ) -> Result<(), String> {
        self.tiles = TileArray::upload(device, tiles)?;
        Ok(())
    }

    /// 当前绑定的纹理数组层数。
    pub(crate) fn tile_count(&self) -> usize {
        self.tiles.layer_count
    }

    /// 上传 `mw_scene::voxel::ChunkMesh`（自动校验修订号与索引合法性）。
    pub(crate) fn upload_scene_mesh(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        mesh: &mw_scene::voxel::ChunkMesh,
    ) -> bool {
        if self
            .chunks
            .get(&mesh.key)
            .is_some_and(|c| mesh.revision <= c.revision)
        {
            return false;
        }
        let Some((ov, oi)) = convert_scene_part(&mesh.opaque) else {
            return false;
        };
        let Some((tv, ti)) = convert_scene_part(&mesh.translucent) else {
            return false;
        };
        self.store_parts(device, mesh.key, mesh.revision, &ov, &oi, &tv, &ti)
    }

    /// 上传分层原始网格（对齐 `crates/mw-world/src/mesh.rs::ChunkMesh`）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn upload_raw_layers(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        key: [Coord; 3],
        revision: u64,
        opaque_verts: &[RawWorldVertex],
        opaque_indices: &[u32],
        trans_verts: &[RawWorldVertex],
        trans_indices: &[u32],
    ) -> bool {
        if self
            .chunks
            .get(&key)
            .is_some_and(|c| revision <= c.revision)
        {
            return false;
        }
        let Some((ov, oi)) = convert_raw_part(opaque_verts, opaque_indices) else {
            return false;
        };
        let Some((tv, ti)) = convert_raw_part(trans_verts, trans_indices) else {
            return false;
        };
        self.store_parts(device, key, revision, &ov, &oi, &tv, &ti)
    }

    /// 移除指定 64 位坐标的世界区块网格。
    pub(crate) fn remove_chunk(&mut self, key: [Coord; 3]) -> bool {
        self.chunks.remove(&key).is_some()
    }

    /// 当前常驻显存的世界区块数。
    pub(crate) fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// 在阴影深度编码器内绘制所有不透明世界体素区块。
    pub(crate) fn encode_shadow(
        &self,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        origin: RenderOrigin,
        light_vp: &[f32; 16],
    ) {
        for (&key, chunk) in &self.chunks {
            let Some(offset) = origin.chunk_local_offset(key) else {
                continue;
            };
            if let Some(op) = &chunk.opaque {
                draw_shadow_part(encoder, op, light_vp, offset);
            }
        }
    }

    /// 在活跃的场景编码器内先画不透明、再由远到近画半透明。
    /// 返回 `(drawn_chunks, opaque_triangles, translucent_triangles)`。
    pub(crate) fn encode(
        &self,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        origin: RenderOrigin,
        eye_world: DVec3,
        shadow_tex: &ProtocolObject<dyn MTLTexture>,
        wireframe: bool,
    ) -> (u32, u32, u32) {
        if self.chunks.is_empty() {
            return (0, 0, 0);
        }
        encoder.setTriangleFillMode(if wireframe {
            MTLTriangleFillMode::Lines
        } else {
            MTLTriangleFillMode::Fill
        });
        // SAFETY: 纹理页、阴影纹理与采样器归属当前设备，匹配着色器绑定槽位 0..=4。
        unsafe {
            for page in 0..TILE_PAGES {
                encoder.setFragmentTexture_atIndex(Some(self.tiles.page(page)), page);
            }
            encoder.setFragmentTexture_atIndex(Some(shadow_tex), TILE_PAGES);
            encoder.setFragmentSamplerState_atIndex(Some(&self.tiles.sampler), 0);
        }

        let mut drawn_chunks = 0u32;
        let mut opaque_tris = 0u32;
        let mut trans_queue: Vec<(f64, [f32; 3], &GpuPart)> = Vec::new();

        encoder.setRenderPipelineState(&self.opaque_pso);
        encoder.setDepthStencilState(Some(&self.depth_opaque));
        for (&key, chunk) in &self.chunks {
            let Some(offset) = origin.chunk_local_offset(key) else {
                continue;
            };
            let mut any_drawn = false;
            if let Some(op) = &chunk.opaque {
                draw_part(encoder, op, offset);
                opaque_tris += (op.index_count / 3) as u32;
                any_drawn = true;
            }
            if let Some(tr) = &chunk.translucent {
                trans_queue.push((origin.chunk_distance_sq(key, eye_world), offset, tr));
                any_drawn = true;
            }
            if any_drawn {
                drawn_chunks += 1;
            }
        }

        let mut trans_tris = 0u32;
        if !trans_queue.is_empty() {
            trans_queue.sort_by(|a, b| b.0.total_cmp(&a.0));
            encoder.setRenderPipelineState(&self.translucent_pso);
            encoder.setDepthStencilState(Some(&self.depth_translucent));
            for (_, offset, tr) in trans_queue {
                draw_part(encoder, tr, offset);
                trans_tris += (tr.index_count / 3) as u32;
            }
        }
        encoder.setTriangleFillMode(MTLTriangleFillMode::Fill);
        (drawn_chunks, opaque_tris, trans_tris)
    }

    #[allow(clippy::too_many_arguments)]
    fn store_parts(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        key: [Coord; 3],
        revision: u64,
        ov: &[WorldVoxelVertex],
        oi: &[u32],
        tv: &[WorldVoxelVertex],
        ti: &[u32],
    ) -> bool {
        if oi.is_empty() && ti.is_empty() {
            self.chunks.remove(&key);
            return true;
        }
        let opaque = upload_part(device, ov, oi);
        let translucent = upload_part(device, tv, ti);
        if (!oi.is_empty() && opaque.is_none()) || (!ti.is_empty() && translucent.is_none()) {
            return false;
        }
        self.chunks.insert(
            key,
            WorldChunkGpu {
                revision,
                opaque,
                translucent,
            },
        );
        true
    }
}
