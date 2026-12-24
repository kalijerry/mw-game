//! 挖掘裂纹叠加层的 macOS Metal GPU 实现。

use std::ptr::NonNull;

use mw_scene::scene::crack::{CrackOverlay, CRACK_STAGES};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlendFactor, MTLBlendOperation, MTLCompareFunction, MTLCullMode, MTLDepthStencilDescriptor,
    MTLDepthStencilState, MTLDevice, MTLIndexType, MTLOrigin, MTLPixelFormat, MTLPrimitiveType,
    MTLRegion, MTLRenderCommandEncoder, MTLRenderPipelineDescriptor, MTLRenderPipelineState,
    MTLResourceOptions, MTLSamplerAddressMode, MTLSamplerDescriptor, MTLSamplerMinMagFilter,
    MTLSamplerState, MTLSize, MTLStorageMode, MTLTexture, MTLTextureDescriptor, MTLTextureType,
    MTLTextureUsage, MTLVertexDescriptor, MTLVertexFormat, MTLVertexStepFunction,
};

use super::breach::BreachLayer;
use super::fallback::{fallback_crack_layers, FALLBACK_SIZE};
use super::{pack_cracks, CrackGpuVertex};
use crate::device::MetalDevice;
use crate::origin::{Coord, RenderOrigin};
use crate::shader::{compile_library, BindingSlot, ResourceMapEntry};

const CRACK_WGSL: &str = include_str!("../shaders/crack.wgsl");

pub(crate) struct CracksPass {
    pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    depth_state: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    sampler: Retained<ProtocolObject<dyn MTLSamplerState>>,
    tex: Retained<ProtocolObject<dyn MTLTexture>>,
    overlays: Vec<CrackOverlay>,
    breach: BreachLayer,
}

impl CracksPass {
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
        ];
        let lib = compile_library(&device.raw, CRACK_WGSL, &bindings)?;
        let vs = lib.function("vs_crack")?;
        let fs = lib.function("fs_crack")?;
        let vd = crack_vertex_descriptor();
        let desc = MTLRenderPipelineDescriptor::new();
        desc.setVertexFunction(Some(&vs));
        desc.setFragmentFunction(Some(&fs));
        desc.setVertexDescriptor(Some(&vd));
        // SAFETY: 附件 0/1 共享 ScenePass 的 MRT 格式。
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
        let pso = device.create_render_pipeline(&desc)?;

        let dd = MTLDepthStencilDescriptor::new();
        dd.setDepthCompareFunction(MTLCompareFunction::LessEqual);
        dd.setDepthWriteEnabled(false);
        let depth_state = device
            .raw
            .newDepthStencilStateWithDescriptor(&dd)
            .ok_or_else(|| "创建裂纹 MTLDepthStencilState 失败".to_string())?;

        let sd = MTLSamplerDescriptor::new();
        sd.setMinFilter(MTLSamplerMinMagFilter::Nearest);
        sd.setMagFilter(MTLSamplerMinMagFilter::Nearest);
        sd.setSAddressMode(MTLSamplerAddressMode::ClampToEdge);
        sd.setTAddressMode(MTLSamplerAddressMode::ClampToEdge);
        let sampler = device
            .raw
            .newSamplerStateWithDescriptor(&sd)
            .ok_or_else(|| "创建裂纹 MTLSamplerState 失败".to_string())?;

        let tex = upload_layers(&device.raw, FALLBACK_SIZE, &fallback_crack_layers())?;
        let breach = BreachLayer::new(device)?;
        Ok(Self {
            pso,
            depth_state,
            sampler,
            tex,
            overlays: Vec::new(),
            breach,
        })
    }

    pub(crate) fn set_crack_textures(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        size: u32,
        layers: &[Vec<u8>],
    ) -> Result<(), String> {
        self.tex = upload_layers(device, size, layers)?;
        Ok(())
    }

    pub(crate) fn set_cracks(&mut self, overlays: &[CrackOverlay]) {
        self.overlays.clear();
        self.overlays.extend(overlays.iter().cloned());
    }

    pub(crate) fn set_breach_texture(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        size: u32,
        pixels: &[u8],
    ) -> Result<(), String> {
        self.breach.set_texture(device, size, pixels)
    }

    pub(crate) fn has_breach_texture(&self) -> bool {
        self.breach.has_texture()
    }

    pub(crate) fn set_breach(&mut self, cells: &[[Coord; 3]]) {
        self.breach.set_cells(cells);
    }

    pub(crate) fn clear_residuals(&mut self) {
        self.overlays.clear();
        self.breach.set_cells(&[]);
    }

    pub(crate) fn encode(
        &self,
        device: &ProtocolObject<dyn MTLDevice>,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        origin: RenderOrigin,
    ) {
        if !self.overlays.is_empty() {
            let (verts, indices) = pack_cracks(&self.overlays, origin);
            if !indices.is_empty() {
                let vb_bytes: &[u8] = bytemuck::cast_slice(&verts);
                let ib_bytes: &[u8] = bytemuck::cast_slice(&indices);
                // SAFETY: 源切片非空且在同步拷贝调用期间有效。
                if let (Some(vb), Some(ib)) = (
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
                ) {
                    encoder.setRenderPipelineState(&self.pso);
                    encoder.setDepthStencilState(Some(&self.depth_state));
                    encoder.setDepthBias_slopeScale_clamp(-2.0, -1.0, 0.0);
                    encoder.setCullMode(MTLCullMode::None);
                    // SAFETY: 槽位与顶点描述符匹配 `crack.wgsl`。
                    unsafe {
                        encoder.setFragmentTexture_atIndex(Some(&self.tex), 0);
                        encoder.setFragmentSamplerState_atIndex(Some(&self.sampler), 0);
                        encoder.setVertexBuffer_offset_atIndex(Some(&vb), 0, 1);
                        encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
                            MTLPrimitiveType::Triangle, indices.len(), MTLIndexType::UInt32, &ib, 0,
                        );
                    }
                    encoder.setDepthBias_slopeScale_clamp(0.0, 0.0, 0.0);
                }
            }
        }
        self.breach.encode(device, encoder, origin);
    }
}

fn upload_layers(
    device: &ProtocolObject<dyn MTLDevice>,
    size: u32,
    layers: &[Vec<u8>],
) -> Result<Retained<ProtocolObject<dyn MTLTexture>>, String> {
    let want = (size as usize)
        .saturating_mul(size as usize)
        .saturating_mul(4);
    if size == 0 || layers.len() != CRACK_STAGES || layers.iter().any(|l| l.len() != want) {
        return Err("裂纹贴图须为 10 张同尺寸非空 RGBA 图像".into());
    }
    let desc = MTLTextureDescriptor::new();
    desc.setTextureType(MTLTextureType::Type2DArray);
    desc.setPixelFormat(MTLPixelFormat::RGBA8Unorm);
    // SAFETY: 宽高 >= 1、层数 = 10。
    unsafe {
        desc.setWidth(size as usize);
        desc.setHeight(size as usize);
        desc.setArrayLength(CRACK_STAGES);
        desc.setMipmapLevelCount(1);
    }
    desc.setStorageMode(MTLStorageMode::Shared);
    desc.setUsage(MTLTextureUsage::ShaderRead);
    let tex = device
        .newTextureWithDescriptor(&desc)
        .ok_or_else(|| "创建裂纹纹理数组失败".to_string())?;
    let region = MTLRegion {
        origin: MTLOrigin { x: 0, y: 0, z: 0 },
        size: MTLSize {
            width: size as usize,
            height: size as usize,
            depth: 1,
        },
    };
    let bpr = (size * 4) as usize;
    for (idx, layer) in layers.iter().enumerate() {
        // SAFETY: 每层字节数经校验等于 `size * size * 4`。
        unsafe {
            tex.replaceRegion_mipmapLevel_slice_withBytes_bytesPerRow_bytesPerImage(
                region,
                0,
                idx,
                NonNull::new_unchecked(layer.as_ptr() as *mut std::ffi::c_void),
                bpr,
                0,
            );
        }
    }
    Ok(tex)
}

fn crack_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 属性索引 0..4 对齐 32 字节 `CrackGpuVertex`。
    unsafe {
        for (idx, fmt, offset) in [
            (0, MTLVertexFormat::Float3, 0),
            (1, MTLVertexFormat::Float2, 12),
            (2, MTLVertexFormat::Float2, 20),
            (3, MTLVertexFormat::UInt, 28),
        ] {
            let a = vd.attributes().objectAtIndexedSubscript(idx);
            a.setFormat(fmt);
            a.setOffset(offset);
            a.setBufferIndex(1);
        }
        let l = vd.layouts().objectAtIndexedSubscript(1);
        l.setStride(std::mem::size_of::<CrackGpuVertex>());
        l.setStepFunction(MTLVertexStepFunction::PerVertex);
    }
    vd
}
