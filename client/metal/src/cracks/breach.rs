//! 原生 Metal 厂房洁净室漏风高亮叠加层（`#[repr(C)]` 顶点与 `f64` 相对原点换算）。

use bytemuck::{Pod, Zeroable};

use crate::origin::{Coord, RenderOrigin};

/// 略微抬出格面，避免与相邻实体方块深度竞争。
const SURFACE_OFFSET: f64 = 0.004;

/// 漏风高亮顶点（20 字节）。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct BreachGpuVertex {
    pub(crate) pos: [f32; 3],
    pub(crate) uv: [f32; 2],
}

const QUADS: [[[f64; 3]; 4]; 6] = [
    [[1., 0., 1.], [1., 0., 0.], [1., 1., 0.], [1., 1., 1.]],
    [[0., 0., 0.], [0., 0., 1.], [0., 1., 1.], [0., 1., 0.]],
    [[0., 1., 1.], [1., 1., 1.], [1., 1., 0.], [0., 1., 0.]],
    [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
    [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]],
    [[1., 0., 0.], [0., 0., 0.], [0., 1., 0.], [1., 1., 0.]],
];
const NORMALS: [[f64; 3]; 6] = [
    [1., 0., 0.],
    [-1., 0., 0.],
    [0., 1., 0.],
    [0., -1., 0.],
    [0., 0., 1.],
    [0., 0., -1.],
];
const UVS: [[f32; 2]; 4] = [[0., 1.], [1., 1.], [1., 0.], [0., 0.]];

/// 将 64 位 [`Coord`] 漏风单元转换为相对 `origin` 的 6 面网格。
pub(crate) fn build_breach_mesh(
    cells: &[[Coord; 3]],
    origin: RenderOrigin,
) -> (Vec<BreachGpuVertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(cells.len() * 24);
    let mut indices = Vec::with_capacity(cells.len() * 36);
    for &cell in cells {
        for (quad, n) in QUADS.iter().zip(NORMALS) {
            let base = verts.len() as u32;
            for (corner, uv) in quad.iter().copied().zip(UVS) {
                let world = glam::DVec3::new(
                    cell[0] as f64 + corner[0] + n[0] * SURFACE_OFFSET,
                    cell[1] as f64 + corner[1] + n[1] * SURFACE_OFFSET,
                    cell[2] as f64 + corner[2] + n[2] * SURFACE_OFFSET,
                );
                verts.push(BreachGpuVertex {
                    pos: origin.local_vec3(world).to_array(),
                    uv,
                });
            }
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    (verts, indices)
}

#[cfg(target_os = "macos")]
mod gpu {
    use std::ptr::NonNull;

    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{
        MTLBlendFactor, MTLBlendOperation, MTLCompareFunction, MTLCullMode,
        MTLDepthStencilDescriptor, MTLDepthStencilState, MTLDevice, MTLIndexType, MTLOrigin,
        MTLPixelFormat, MTLPrimitiveType, MTLRegion, MTLRenderCommandEncoder,
        MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLResourceOptions,
        MTLSamplerAddressMode, MTLSamplerDescriptor, MTLSamplerMinMagFilter, MTLSamplerState,
        MTLSize, MTLStorageMode, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
        MTLVertexDescriptor, MTLVertexFormat, MTLVertexStepFunction,
    };

    use super::{build_breach_mesh, BreachGpuVertex};
    use crate::device::MetalDevice;
    use crate::origin::{Coord, RenderOrigin};
    use crate::shader::{compile_library, BindingSlot, ResourceMapEntry};

    const BREACH_WGSL: &str = include_str!("../shaders/breach.wgsl");

    pub(crate) struct BreachLayer {
        pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
        depth_state: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
        sampler: Retained<ProtocolObject<dyn MTLSamplerState>>,
        tex: Option<Retained<ProtocolObject<dyn MTLTexture>>>,
        cells: Vec<[Coord; 3]>,
    }

    impl BreachLayer {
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
            let lib = compile_library(&device.raw, BREACH_WGSL, &bindings)?;
            let vs = lib.function("vs_breach")?;
            let fs = lib.function("fs_breach")?;
            let vd = breach_vertex_descriptor();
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
                .ok_or_else(|| "创建漏风高亮 MTLDepthStencilState 失败".to_string())?;

            let sd = MTLSamplerDescriptor::new();
            sd.setMinFilter(MTLSamplerMinMagFilter::Nearest);
            sd.setMagFilter(MTLSamplerMinMagFilter::Nearest);
            sd.setSAddressMode(MTLSamplerAddressMode::ClampToEdge);
            sd.setTAddressMode(MTLSamplerAddressMode::ClampToEdge);
            let sampler = device
                .raw
                .newSamplerStateWithDescriptor(&sd)
                .ok_or_else(|| "创建漏风高亮 MTLSamplerState 失败".to_string())?;

            Ok(Self {
                pso,
                depth_state,
                sampler,
                tex: None,
                cells: Vec::new(),
            })
        }

        pub(crate) fn set_texture(
            &mut self,
            device: &ProtocolObject<dyn MTLDevice>,
            size: u32,
            pixels: &[u8],
        ) -> Result<(), String> {
            let want = (size as usize)
                .saturating_mul(size as usize)
                .saturating_mul(4);
            if size == 0 || pixels.len() != want {
                return Err("漏风高亮贴图须为非空正方形 RGBA 图像".into());
            }
            // SAFETY: `size >= 1`，像素格式有效。
            let desc = unsafe {
                MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                    MTLPixelFormat::RGBA8Unorm,
                    size as usize,
                    size as usize,
                    false,
                )
            };
            desc.setStorageMode(MTLStorageMode::Shared);
            desc.setUsage(MTLTextureUsage::ShaderRead);
            let tex = device
                .newTextureWithDescriptor(&desc)
                .ok_or_else(|| "创建漏风高亮纹理失败".to_string())?;
            let region = MTLRegion {
                origin: MTLOrigin { x: 0, y: 0, z: 0 },
                size: MTLSize {
                    width: size as usize,
                    height: size as usize,
                    depth: 1,
                },
            };
            // SAFETY: `pixels` 长度等于 `size * size * 4`。
            unsafe {
                tex.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
                    region,
                    0,
                    NonNull::new_unchecked(pixels.as_ptr() as *mut std::ffi::c_void),
                    (size * 4) as usize,
                );
            }
            self.tex = Some(tex);
            Ok(())
        }

        pub(crate) fn has_texture(&self) -> bool {
            self.tex.is_some()
        }

        pub(crate) fn set_cells(&mut self, cells: &[[Coord; 3]]) {
            self.cells.clear();
            if self.tex.is_some() {
                self.cells.extend_from_slice(cells);
            }
        }

        pub(crate) fn encode(
            &self,
            device: &ProtocolObject<dyn MTLDevice>,
            encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
            origin: RenderOrigin,
        ) {
            let (Some(tex), false) = (&self.tex, self.cells.is_empty()) else {
                return;
            };
            let (verts, indices) = build_breach_mesh(&self.cells, origin);
            if indices.is_empty() {
                return;
            }
            let vb_bytes: &[u8] = bytemuck::cast_slice(&verts);
            let ib_bytes: &[u8] = bytemuck::cast_slice(&indices);
            // SAFETY: 切片非空且在同步拷贝调用期间保持有效。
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
            // SAFETY: 缓冲与索引数量一致，绑定槽位匹配 `breach.wgsl`。
            unsafe {
                encoder.setFragmentTexture_atIndex(Some(tex), 0);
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

    fn breach_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
        let vd = MTLVertexDescriptor::new();
        // SAFETY: 属性 0..2 对齐 20 字节 `BreachGpuVertex`。
        unsafe {
            for (idx, fmt, offset) in [
                (0, MTLVertexFormat::Float3, 0),
                (1, MTLVertexFormat::Float2, 12),
            ] {
                let a = vd.attributes().objectAtIndexedSubscript(idx);
                a.setFormat(fmt);
                a.setOffset(offset);
                a.setBufferIndex(1);
            }
            let l = vd.layouts().objectAtIndexedSubscript(1);
            l.setStride(std::mem::size_of::<BreachGpuVertex>());
            l.setStepFunction(MTLVertexStepFunction::PerVertex);
        }
        vd
    }
}

#[cfg(target_os = "macos")]
pub(crate) use self::gpu::BreachLayer;
