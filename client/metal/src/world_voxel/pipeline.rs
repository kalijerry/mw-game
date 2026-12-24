//! 世界体素管线、缓冲上传、绘制提交与 64 字节顶点描述符辅助。
use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlendFactor, MTLBlendOperation, MTLBuffer, MTLCompareFunction, MTLDepthStencilDescriptor,
    MTLDepthStencilState, MTLDevice, MTLIndexType, MTLPixelFormat, MTLPrimitiveType,
    MTLRenderCommandEncoder, MTLRenderPipelineDescriptor, MTLRenderPipelineState,
    MTLResourceOptions, MTLVertexDescriptor, MTLVertexFormat, MTLVertexStepFunction,
};

use crate::device::MetalDevice;
use crate::mesh_convert::WorldVoxelVertex;
use crate::shader::{BindingSlot, CompiledLibrary, ResourceMapEntry};

pub(super) const WORLD_BINDINGS: [ResourceMapEntry; 9] = [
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
    ResourceMapEntry {
        group: 0,
        binding: 8,
        slot: BindingSlot::Buffer(3),
    },
];

pub(super) fn bind_hand_lamp(
    encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
    origin: crate::origin::RenderOrigin,
    hand_lamp_world: [f64; 4],
) {
    let lamp_local = origin.local_vec3(glam::DVec3::new(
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
    // SAFETY: `bytes` 有效（16 字节），对应片段缓冲槽 3。
    unsafe {
        encoder.setFragmentBytes_length_atIndex(
            NonNull::new_unchecked(bytes.as_ptr() as *mut std::ffi::c_void),
            bytes.len(),
            3,
        );
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ChunkPush {
    offset: [f32; 4],
}

pub(super) struct GpuPart {
    pub(super) vertex_buf: Retained<ProtocolObject<dyn MTLBuffer>>,
    pub(super) index_buf: Retained<ProtocolObject<dyn MTLBuffer>>,
    pub(super) index_count: usize,
}

pub(super) fn upload_part(
    device: &ProtocolObject<dyn MTLDevice>,
    verts: &[WorldVoxelVertex],
    indices: &[u32],
) -> Option<GpuPart> {
    if verts.is_empty() || indices.is_empty() {
        return None;
    }
    let vb_bytes: &[u8] = bytemuck::cast_slice(verts);
    let ib_bytes: &[u8] = bytemuck::cast_slice(indices);
    // SAFETY: 源切片非空且在同步拷贝调用期间保持有效。
    let vertex_buf = unsafe {
        device.newBufferWithBytes_length_options(
            NonNull::new_unchecked(vb_bytes.as_ptr() as *mut std::ffi::c_void),
            vb_bytes.len(),
            MTLResourceOptions::StorageModeShared,
        )
    }?;
    // SAFETY: 源切片非空且在同步拷贝调用期间保持有效。
    let index_buf = unsafe {
        device.newBufferWithBytes_length_options(
            NonNull::new_unchecked(ib_bytes.as_ptr() as *mut std::ffi::c_void),
            ib_bytes.len(),
            MTLResourceOptions::StorageModeShared,
        )
    }?;
    Some(GpuPart {
        vertex_buf,
        index_buf,
        index_count: indices.len(),
    })
}

pub(super) fn draw_part(
    encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
    part: &GpuPart,
    offset: [f32; 3],
) {
    let push = ChunkPush {
        offset: [offset[0], offset[1], offset[2], 0.0],
    };
    let bytes = bytemuck::bytes_of(&push);
    // SAFETY: `bytes` 有效（16 字节），缓冲槽 1/2 与顶点描述符和 WGSL 绑定一致。
    unsafe {
        encoder.setVertexBytes_length_atIndex(
            NonNull::new_unchecked(bytes.as_ptr() as *mut std::ffi::c_void),
            bytes.len(),
            2,
        );
        encoder.setVertexBuffer_offset_atIndex(Some(&part.vertex_buf), 0, 1);
        encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
            MTLPrimitiveType::Triangle,
            part.index_count,
            MTLIndexType::UInt32,
            &part.index_buf,
            0,
        );
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ShadowPush {
    light_vp: [f32; 16],
    offset: [f32; 4],
}

pub(super) fn draw_shadow_part(
    encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
    part: &GpuPart,
    light_vp: &[f32; 16],
    offset: [f32; 3],
) {
    let push = ShadowPush {
        light_vp: *light_vp,
        offset: [offset[0], offset[1], offset[2], 0.0],
    };
    let bytes = bytemuck::bytes_of(&push);
    // SAFETY: `bytes` 有效（80 字节），缓冲槽 0/1 与 `shadow.wgsl` 匹配。
    unsafe {
        encoder.setVertexBytes_length_atIndex(
            NonNull::new_unchecked(bytes.as_ptr() as *mut std::ffi::c_void),
            bytes.len(),
            0,
        );
        encoder.setVertexBuffer_offset_atIndex(Some(&part.vertex_buf), 0, 1);
        encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
            MTLPrimitiveType::Triangle,
            part.index_count,
            MTLIndexType::UInt32,
            &part.index_buf,
            0,
        );
    }
}

pub(super) fn build_translucent_pipeline(
    device: &MetalDevice,
    lib: &CompiledLibrary,
    vd: &MTLVertexDescriptor,
) -> Result<Retained<ProtocolObject<dyn MTLRenderPipelineState>>, String> {
    let vs = lib.function("vs_world")?;
    let fs = lib.function("fs_world_translucent")?;
    let desc = MTLRenderPipelineDescriptor::new();
    desc.setVertexFunction(Some(&vs));
    desc.setFragmentFunction(Some(&fs));
    desc.setVertexDescriptor(Some(vd));
    // SAFETY: 附件 0/1 与 ScenePass 共享同一套 MRT 描述符。
    unsafe {
        let c0 = desc.colorAttachments().objectAtIndexedSubscript(0);
        c0.setPixelFormat(MTLPixelFormat::RGBA16Float);
        c0.setBlendingEnabled(true);
        c0.setSourceRGBBlendFactor(MTLBlendFactor::SourceAlpha);
        c0.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
        c0.setRgbBlendOperation(MTLBlendOperation::Add);
        c0.setSourceAlphaBlendFactor(MTLBlendFactor::One);
        c0.setDestinationAlphaBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
        c0.setAlphaBlendOperation(MTLBlendOperation::Add);

        desc.colorAttachments()
            .objectAtIndexedSubscript(1)
            .setPixelFormat(MTLPixelFormat::RG16Float);
    }
    desc.setDepthAttachmentPixelFormat(MTLPixelFormat::Depth32Float);
    device.create_render_pipeline(&desc)
}

pub(super) fn make_depth(
    device: &ProtocolObject<dyn MTLDevice>,
    compare: MTLCompareFunction,
    write: bool,
) -> Result<Retained<ProtocolObject<dyn MTLDepthStencilState>>, String> {
    let desc = MTLDepthStencilDescriptor::new();
    desc.setDepthCompareFunction(compare);
    desc.setDepthWriteEnabled(write);
    device
        .newDepthStencilStateWithDescriptor(&desc)
        .ok_or_else(|| "创建世界体素 MTLDepthStencilState 失败".to_string())
}

pub(crate) fn world_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 属性索引 0..8 与缓冲槽 1 精确匹配 64 字节 `WorldVoxelVertex`。
    unsafe {
        let attrs = [
            (0, MTLVertexFormat::Float3, 0),
            (1, MTLVertexFormat::Float3, 12),
            (2, MTLVertexFormat::Float2, 24),
            (3, MTLVertexFormat::UInt, 32),
            (4, MTLVertexFormat::Float, 36),
            (5, MTLVertexFormat::Float2, 40),
            (6, MTLVertexFormat::Float3, 48),
            (7, MTLVertexFormat::UInt, 60),
        ];
        for (idx, fmt, offset) in attrs {
            let a = vd.attributes().objectAtIndexedSubscript(idx);
            a.setFormat(fmt);
            a.setOffset(offset);
            a.setBufferIndex(1);
        }
        let layout = vd.layouts().objectAtIndexedSubscript(1);
        layout.setStride(std::mem::size_of::<WorldVoxelVertex>());
        layout.setStepFunction(MTLVertexStepFunction::PerVertex);
    }
    vd
}
