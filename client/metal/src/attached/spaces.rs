//! 附着空间 GPU 仓库（64 位 [`Coord`] 区块键与双精度相对原点摆放）。

use std::collections::HashMap;

use glam::DMat4;
use mw_scene::voxel::{ChunkMesh, Placement, RingBend, SpaceId};
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLDepthStencilState, MTLDevice, MTLRenderCommandEncoder, MTLRenderPipelineState,
};

use super::mesh::{draw_mesh_part, upload_chunk, ChunkGpu, SpaceUniform};
use crate::origin::{Coord, RenderOrigin, CHUNK_EDGE};

struct SpaceEntry {
    chunks: HashMap<[Coord; 3], ChunkGpu>,
    place: Option<Placement>,
    ring: Option<RingBend>,
}

#[derive(Default)]
pub(super) struct SpacesLayer {
    spaces: HashMap<SpaceId, SpaceEntry>,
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

    pub(super) fn is_empty(&self) -> bool {
        self.spaces.is_empty()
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

    pub(super) fn encode_layer(
        &self,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        pso: &ProtocolObject<dyn MTLRenderPipelineState>,
        depth_state: &ProtocolObject<dyn MTLDepthStencilState>,
        origin: RenderOrigin,
        translucent: bool,
    ) {
        if self.spaces.is_empty() {
            return;
        }
        encoder.setRenderPipelineState(pso);
        encoder.setDepthStencilState(Some(depth_state));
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
    }

    fn entry(&mut self, id: SpaceId) -> &mut SpaceEntry {
        self.spaces.entry(id).or_insert_with(|| SpaceEntry {
            chunks: HashMap::new(),
            place: None,
            ring: None,
        })
    }
}
