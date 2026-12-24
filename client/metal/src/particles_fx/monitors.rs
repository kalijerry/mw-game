//! 原生 Metal 监控屏叠加绘制子通道（渲染可见屏面并绑定探头画面纹理或无信号扫描纹）。

use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use mw_scene::voxel::monitor::Monitor;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLCompareFunction, MTLCullMode, MTLDepthStencilDescriptor, MTLDepthStencilState, MTLDevice,
    MTLIndexType, MTLOrigin, MTLPixelFormat, MTLPrimitiveType, MTLRegion, MTLRenderCommandEncoder,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLResourceOptions, MTLSamplerAddressMode,
    MTLSamplerDescriptor, MTLSamplerMinMagFilter, MTLSamplerState, MTLSize, MTLStorageMode,
    MTLTexture, MTLTextureDescriptor, MTLTextureUsage, MTLVertexDescriptor, MTLVertexFormat,
    MTLVertexStepFunction,
};

use crate::device::MetalDevice;
use crate::origin::RenderOrigin;
use crate::shader::{compile_library, BindingSlot, ResourceMapEntry};

const MONITORS_WGSL: &str = include_str!("../shaders/monitors.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MonitorVertex {
    pos: [f32; 3],
    uv: [f32; 2],
    live: f32,
}

pub(super) struct MonitorLayer {
    pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    depth_state: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    sampler: Retained<ProtocolObject<dyn MTLSamplerState>>,
    fallback_tex: Retained<ProtocolObject<dyn MTLTexture>>,
    monitors: Vec<Monitor>,
}

impl MonitorLayer {
    pub(super) fn new(device: &MetalDevice) -> Result<Self, String> {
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
        ];
        let lib = compile_library(&device.raw, MONITORS_WGSL, &bindings)?;
        let vs = lib.function("vs_monitor")?;
        let fs = lib.function("fs_monitor")?;
        let vd = monitor_vertex_descriptor();
        let desc = MTLRenderPipelineDescriptor::new();
        desc.setVertexFunction(Some(&vs));
        desc.setFragmentFunction(Some(&fs));
        desc.setVertexDescriptor(Some(&vd));
        // SAFETY: 附件 0/1 与 ScenePass 的 MRT 格式一致。
        unsafe {
            desc.colorAttachments()
                .objectAtIndexedSubscript(0)
                .setPixelFormat(MTLPixelFormat::RGBA16Float);
            desc.colorAttachments()
                .objectAtIndexedSubscript(1)
                .setPixelFormat(MTLPixelFormat::RG16Float);
        }
        desc.setDepthAttachmentPixelFormat(MTLPixelFormat::Depth32Float);
        let pso = device.create_render_pipeline(&desc)?;

        let dd = MTLDepthStencilDescriptor::new();
        dd.setDepthCompareFunction(MTLCompareFunction::LessEqual);
        dd.setDepthWriteEnabled(true);
        let depth_state = device
            .raw
            .newDepthStencilStateWithDescriptor(&dd)
            .ok_or_else(|| "创建监控屏 MTLDepthStencilState 失败".to_string())?;

        let sd = MTLSamplerDescriptor::new();
        sd.setMinFilter(MTLSamplerMinMagFilter::Linear);
        sd.setMagFilter(MTLSamplerMinMagFilter::Linear);
        sd.setSAddressMode(MTLSamplerAddressMode::ClampToEdge);
        sd.setTAddressMode(MTLSamplerAddressMode::ClampToEdge);
        let sampler = device
            .raw
            .newSamplerStateWithDescriptor(&sd)
            .ok_or_else(|| "创建监控屏 MTLSamplerState 失败".to_string())?;

        let fallback_tex = make_standby_texture(&device.raw)?;
        Ok(Self {
            pso,
            depth_state,
            sampler,
            fallback_tex,
            monitors: Vec::new(),
        })
    }

    pub(super) fn set_monitors(&mut self, monitors: Vec<Monitor>) {
        self.monitors = monitors;
    }

    pub(super) fn clear(&mut self) {
        self.monitors.clear();
    }

    pub(super) fn count(&self) -> usize {
        self.monitors.len()
    }

    pub(super) fn encode(
        &self,
        device: &ProtocolObject<dyn MTLDevice>,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        origin: RenderOrigin,
        eye_world: glam::DVec3,
    ) {
        if self.monitors.is_empty() {
            return;
        }
        let origin_blocks = origin.blocks();
        let eye_local = origin.local_vec3(eye_world);
        let mut verts = Vec::new();
        let mut indices = Vec::new();
        for m in &self.monitors {
            if !m.seen_from(eye_local, origin_blocks) {
                continue;
            }
            let corners = m.corners(origin_blocks);
            let base = verts.len() as u32;
            let live = if m.live { 1.0 } else { 0.0 };
            let uvs = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
            for (c, uv) in corners.into_iter().zip(uvs) {
                verts.push(MonitorVertex {
                    pos: c.to_array(),
                    uv,
                    live,
                });
            }
            indices.extend([base, base + 2, base + 1, base + 1, base + 2, base + 3]);
        }
        if indices.is_empty() {
            return;
        }
        let vb_bytes: &[u8] = bytemuck::cast_slice(&verts);
        let ib_bytes: &[u8] = bytemuck::cast_slice(&indices);
        // SAFETY: 源切片非空且在同步拷贝调用期间保持有效。
        let (Some(vb), Some(ib)) = (
            unsafe {
                device.newBufferWithBytes_length_options(
                    NonNull::new_unchecked(vb_bytes.as_ptr() as *mut std::ffi::c_void),
                    vb_bytes.len(),
                    MTLResourceOptions::StorageModeShared,
                )
            },
            unsafe {
                device.newBufferWithBytes_length_options(
                    NonNull::new_unchecked(ib_bytes.as_ptr() as *mut std::ffi::c_void),
                    ib_bytes.len(),
                    MTLResourceOptions::StorageModeShared,
                )
            },
        ) else {
            return;
        };
        encoder.setRenderPipelineState(&self.pso);
        encoder.setDepthStencilState(Some(&self.depth_state));
        encoder.setCullMode(MTLCullMode::None);
        // SAFETY: 纹理、采样器与顶点/索引缓冲匹配 `monitors.wgsl`。
        unsafe {
            encoder.setFragmentTexture_atIndex(Some(&self.fallback_tex), 0);
            encoder.setFragmentSamplerState_atIndex(Some(&self.sampler), 0);
            encoder.setVertexBuffer_offset_atIndex(Some(&vb), 0, 1);
            encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
                MTLPrimitiveType::Triangle,
                indices.len(),
                MTLIndexType::UInt32,
                &ib,
                0,
            );
        }
    }
}

fn make_standby_texture(
    device: &ProtocolObject<dyn MTLDevice>,
) -> Result<Retained<ProtocolObject<dyn MTLTexture>>, String> {
    const W: usize = 32;
    const H: usize = 18;
    // SAFETY: 宽高 >= 1。
    let desc = unsafe {
        MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
            MTLPixelFormat::RGBA8Unorm,
            W,
            H,
            false,
        )
    };
    desc.setStorageMode(MTLStorageMode::Shared);
    desc.setUsage(MTLTextureUsage::ShaderRead);
    let tex = device
        .newTextureWithDescriptor(&desc)
        .ok_or_else(|| "创建监控屏基础纹理失败".to_string())?;
    let mut px = vec![0u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let idx = (y * W + x) * 4;
            let grid = x % 8 == 0 || y % 6 == 0;
            px[idx] = if grid { 42 } else { 18 };
            px[idx + 1] = if grid { 96 } else { 44 };
            px[idx + 2] = if grid { 118 } else { 58 };
            px[idx + 3] = 255;
        }
    }
    let region = MTLRegion {
        origin: MTLOrigin { x: 0, y: 0, z: 0 },
        size: MTLSize {
            width: W,
            height: H,
            depth: 1,
        },
    };
    // SAFETY: `px` 长度等于 `W * H * 4`。
    unsafe {
        tex.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
            region,
            0,
            NonNull::new_unchecked(px.as_ptr() as *mut std::ffi::c_void),
            W * 4,
        );
    }
    Ok(tex)
}

fn monitor_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 属性索引 0..3 对齐 24 字节 `MonitorVertex`。
    unsafe {
        for (idx, fmt, offset) in [
            (0, MTLVertexFormat::Float3, 0),
            (1, MTLVertexFormat::Float2, 12),
            (2, MTLVertexFormat::Float, 20),
        ] {
            let a = vd.attributes().objectAtIndexedSubscript(idx);
            a.setFormat(fmt);
            a.setOffset(offset);
            a.setBufferIndex(1);
        }
        let l = vd.layouts().objectAtIndexedSubscript(1);
        l.setStride(std::mem::size_of::<MonitorVertex>());
        l.setStepFunction(MTLVertexStepFunction::PerVertex);
    }
    vd
}
