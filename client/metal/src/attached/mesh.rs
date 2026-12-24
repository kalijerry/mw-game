//! 附着空间与动态实体网格的 GPU 缓冲上传与绘制提交辅助。

use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use mw_scene::voxel::ChunkMesh;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBuffer, MTLDevice, MTLIndexType, MTLPrimitiveType, MTLRenderCommandEncoder,
    MTLResourceOptions,
};

use crate::mesh_convert::{convert_scene_part, WorldVoxelVertex};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct SpaceUniform {
    pub(super) model: [f32; 16],
    pub(super) ring: [f32; 4],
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
