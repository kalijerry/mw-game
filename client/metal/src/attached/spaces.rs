//! 附着空间与动态实体网格 GPU 仓库（64 位 [`Coord`] 区块键与双精度相对原点摆放）。

use std::collections::HashMap;

use glam::DMat4;
use mw_scene::voxel::{ChunkMesh, Placement, RingBend, SpaceId};
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLDepthStencilState, MTLDevice, MTLRenderCommandEncoder, MTLRenderPipelineState,
};

use super::mesh::{draw_mesh_part, upload_chunk, ChunkGpu, SpaceUniform};
use crate::origin::{Coord, RenderOrigin, CHUNK_EDGE};
use crate::tiles::{TileArray, TILE_PAGES};

struct SpaceEntry {
    chunks: HashMap<[Coord; 3], ChunkGpu>,
    place: Option<Placement>,
    ring: Option<RingBend>,
}

#[derive(Default)]
pub(super) struct SpacesLayer {
    spaces: HashMap<SpaceId, SpaceEntry>,
    dynamic: Vec<([Coord; 3], ChunkGpu)>,
    unseen_count: usize,
}

impl SpacesLayer {
    pub(super) fn remove_space(&mut self, id: SpaceId) {
        self.spaces.remove(&id);
    }

    pub(super) fn remove_space_chunk(&mut self, id: SpaceId, key: [Coord; 3]) {
        if let Some(s) = self.spaces.get_mut(&id) {
            s.chunks.remove(&key);
        }
    }

    pub(super) fn bend_space(&mut self, id: SpaceId, ring: RingBend) {
        self.entry(id).ring = Some(ring);
    }

    pub(super) fn hide_space(&mut self, id: SpaceId) {
        if let Some(s) = self.spaces.get_mut(&id) {
            s.place = None;
        }
    }

    pub(super) fn place_space(&mut self, id: SpaceId, place: Placement, _cut: bool) {
        self.entry(id).place = Some(place);
    }

    pub(super) fn space_count(&self) -> usize {
        self.spaces.len()
    }

    pub(super) fn upload_space(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        id: SpaceId,
        meshes: &[ChunkMesh],
    ) {
        let entry = self.entry(id);
        for mesh in meshes {
            if entry
                .chunks
                .get(&mesh.key)
                .is_some_and(|c| mesh.revision <= c.revision)
            {
                continue;
            }
            if let Some(gpu) = upload_chunk(device, mesh) {
                entry.chunks.insert(mesh.key, gpu);
            } else {
                entry.chunks.remove(&mesh.key);
            }
        }
    }

    pub(super) fn set_dynamic(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        meshes: &[ChunkMesh],
    ) {
        self.dynamic.clear();
        for mesh in meshes {
            if let Some(gpu) = upload_chunk(device, mesh) {
                self.dynamic.push((mesh.key, gpu));
            }
        }
    }

    pub(super) fn set_unseen_count(&mut self, count: usize) {
        self.unseen_count = count;
    }

    pub(super) fn dynamic_count(&self) -> usize {
        self.dynamic.len() + self.unseen_count
    }

    pub(super) fn clear_dynamic(&mut self) {
        self.dynamic.clear();
        self.unseen_count = 0;
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn encode(
        &self,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        tiles: &TileArray,
        opaque_pso: &ProtocolObject<dyn MTLRenderPipelineState>,
        trans_pso: &ProtocolObject<dyn MTLRenderPipelineState>,
        depth_opaque: &ProtocolObject<dyn MTLDepthStencilState>,
        depth_trans: &ProtocolObject<dyn MTLDepthStencilState>,
        origin: RenderOrigin,
    ) {
        if self.spaces.is_empty() && self.dynamic.is_empty() {
            return;
        }
        // SAFETY: 纹理页与采样器归属当前设备，匹配着色器槽位 0..4。
        unsafe {
            for page in 0..TILE_PAGES {
                encoder.setFragmentTexture_atIndex(Some(tiles.page(page)), page);
            }
            encoder.setFragmentSamplerState_atIndex(Some(&tiles.sampler), 0);
        }

        encoder.setRenderPipelineState(opaque_pso);
        encoder.setDepthStencilState(Some(depth_opaque));
        self.draw_pass(encoder, origin, false);

        encoder.setRenderPipelineState(trans_pso);
        encoder.setDepthStencilState(Some(depth_trans));
        self.draw_pass(encoder, origin, true);
    }

    fn draw_pass(
        &self,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        origin: RenderOrigin,
        translucent: bool,
    ) {
        for space in self.spaces.values() {
            let Some(place) = space.place else {
                continue;
            };
            let local_at = origin.local_dvec3(place.at);
            let model = DMat4::from_rotation_translation(place.turn, local_at).as_mat4();
            let fog_scale = if space.ring.is_some_and(|r| r.lofty) {
                RingBend::CLEAR
            } else {
                1.0
            };
            let cols = model.to_cols_array();
            for (&key, chunk) in &space.chunks {
                let part = if translucent {
                    &chunk.translucent
                } else {
                    &chunk.opaque
                };
                let Some(part) = part else {
                    continue;
                };
                let off = [
                    (i128::from(key[0]) * i128::from(CHUNK_EDGE)) as f32,
                    (i128::from(key[1]) * i128::from(CHUNK_EDGE)) as f32,
                    (i128::from(key[2]) * i128::from(CHUNK_EDGE)) as f32,
                    fog_scale,
                ];
                draw_mesh_part(
                    encoder,
                    part,
                    SpaceUniform {
                        model: cols,
                        ring: off,
                    },
                );
            }
        }

        let ident = glam::Mat4::IDENTITY.to_cols_array();
        for (key, chunk) in &self.dynamic {
            let part = if translucent {
                &chunk.translucent
            } else {
                &chunk.opaque
            };
            let Some(part) = part else {
                continue;
            };
            let Some(off3) = origin.chunk_local_offset(*key) else {
                continue;
            };
            draw_mesh_part(
                encoder,
                part,
                SpaceUniform {
                    model: ident,
                    ring: [off3[0], off3[1], off3[2], 1.0],
                },
            );
        }
    }

    fn entry(&mut self, id: SpaceId) -> &mut SpaceEntry {
        self.spaces.entry(id).or_insert_with(|| SpaceEntry {
            chunks: HashMap::new(),
            place: None,
            ring: None,
        })
    }
}
