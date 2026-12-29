//! 附着空间与动态实体网格的 GPU 缓冲上传与绘制提交辅助。

use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use mw_scene::voxel::ChunkMesh;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBuffer, MTLDevice, MTLIndexType, MTLPrimitiveType, MTLRenderCommandEncoder,
    MTLResourceOptions, MTLTexture,
};

use crate::mesh_convert::{convert_scene_part, WorldVoxelVertex};
use crate::origin::RenderOrigin;
use crate::shader::{BindingSlot, ResourceMapEntry};
use crate::tiles::{TileArray, TILE_PAGES};

const fn map_entry(binding: u32, slot: BindingSlot) -> ResourceMapEntry {
    ResourceMapEntry {
        group: 0,
        binding,
        slot,
    }
}

/// `attached.wgsl` 到原生 Metal 槽位的显式映射（`shadow_tex`=`Texture(4)`、`hand_lamp`=`Buffer(4)`）。
pub(super) const ATTACHED_BINDINGS: [ResourceMapEntry; 9] = [
    map_entry(0, BindingSlot::Buffer(0)),
    map_entry(1, BindingSlot::Texture(0)),
    map_entry(2, BindingSlot::Sampler(0)),
    map_entry(3, BindingSlot::Buffer(2)),
    map_entry(4, BindingSlot::Texture(1)),
    map_entry(5, BindingSlot::Texture(2)),
    map_entry(6, BindingSlot::Texture(3)),
    map_entry(7, BindingSlot::Texture(4)),
    map_entry(8, BindingSlot::Buffer(4)),
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct SpaceUniform {
    pub(super) model: [f32; 16],
    pub(super) ring: [f32; 4],
}

/// 为共用 `fs_attached_opaque` / `fs_attached_translucent` 的通道统一绑定纹理页、阴影图与手持光。
pub(super) fn bind_attached_fragment_resources(
    encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
    tiles: &TileArray,
    shadow_tex: &ProtocolObject<dyn MTLTexture>,
    origin: RenderOrigin,
    hand_lamp_world: [f64; 4],
) {
    let lamp_local = origin.local_vec3(DVec3::new(
        hand_lamp_world[0],
        hand_lamp_world[1],
        hand_lamp_world[2],
    ));
    let push: [f32; 4] = [
        lamp_local.x,
        lamp_local.y,
        lamp_local.z,
        hand_lamp_world[3] as f32,
    ];
    let bytes = bytemuck::bytes_of(&push);
    // SAFETY: 纹理页 0..4、阴影纹理 4、采样器 0 与手持光缓冲槽 4 精确匹配 `attached.wgsl`。
    unsafe {
        for page in 0..TILE_PAGES {
            encoder.setFragmentTexture_atIndex(Some(tiles.page(page)), page);
        }
        encoder.setFragmentTexture_atIndex(Some(shadow_tex), TILE_PAGES);
        encoder.setFragmentSamplerState_atIndex(Some(&tiles.sampler), 0);
        encoder.setFragmentBytes_length_atIndex(
            NonNull::new_unchecked(bytes.as_ptr() as *mut std::ffi::c_void),
            bytes.len(),
            4,
        );
    }
}

pub(super) struct GpuMeshPart {
    vb: Retained<ProtocolObject<dyn MTLBuffer>>,
    ib: Retained<ProtocolObject<dyn MTLBuffer>>,
    index_count: usize,
}

pub(super) struct ChunkGpu {
    pub(super) revision: u64,
    pub(super) opaque: Option<GpuMeshPart>,
    pub(super) translucent: Option<GpuMeshPart>,
}

pub(super) fn draw_mesh_part(
    encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
    part: &GpuMeshPart,
    u: SpaceUniform,
) {
    let bytes = bytemuck::bytes_of(&u);
    // SAFETY: 统一缓冲与顶点/索引缓冲匹配 `attached.wgsl` 槽位。
    unsafe {
        encoder.setVertexBytes_length_atIndex(
            NonNull::new_unchecked(bytes.as_ptr() as *mut std::ffi::c_void),
            bytes.len(),
            2,
        );
        encoder.setVertexBuffer_offset_atIndex(Some(&part.vb), 0, 1);
        encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
            MTLPrimitiveType::Triangle,
            part.index_count,
            MTLIndexType::UInt32,
            &part.ib,
            0,
        );
    }
}

pub(super) fn upload_chunk(
    device: &ProtocolObject<dyn MTLDevice>,
    mesh: &ChunkMesh,
) -> Option<ChunkGpu> {
    let (ov, oi) = convert_scene_part(&mesh.opaque)?;
    let (tv, ti) = convert_scene_part(&mesh.translucent)?;
    if oi.is_empty() && ti.is_empty() {
        return None;
    }
    let opaque = upload_part(device, &ov, &oi);
    let translucent = upload_part(device, &tv, &ti);
    if opaque.is_none() && translucent.is_none() {
        return None;
    }
    Some(ChunkGpu {
        revision: mesh.revision,
        opaque,
        translucent,
    })
}

fn upload_part(
    dev: &ProtocolObject<dyn MTLDevice>,
    verts: &[WorldVoxelVertex],
    idx: &[u32],
) -> Option<GpuMeshPart> {
    if verts.is_empty() || idx.is_empty() {
        return None;
    }
    let (vb_b, ib_b): (&[u8], &[u8]) = (bytemuck::cast_slice(verts), bytemuck::cast_slice(idx));
    // SAFETY: 源切片非空且在同步拷贝调用期间保持有效。
    let vb = unsafe {
        dev.newBufferWithBytes_length_options(
            NonNull::new_unchecked(vb_b.as_ptr() as *mut std::ffi::c_void),
            vb_b.len(),
            MTLResourceOptions::StorageModeShared,
        )
    }?;
    // SAFETY: 源切片非空且在同步拷贝调用期间保持有效。
    let ib = unsafe {
        dev.newBufferWithBytes_length_options(
            NonNull::new_unchecked(ib_b.as_ptr() as *mut std::ffi::c_void),
            ib_b.len(),
            MTLResourceOptions::StorageModeShared,
        )
    }?;
    Some(GpuMeshPart {
        vb,
        ib,
        index_count: idx.len(),
    })
}
