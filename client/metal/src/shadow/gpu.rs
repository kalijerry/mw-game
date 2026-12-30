//! macOS 原生 Metal 方向光阴影深度通道（支持体素区块与实例化立方体）。
use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBuffer, MTLCommandBuffer, MTLCommandEncoder, MTLCompareFunction, MTLCullMode,
    MTLDepthStencilDescriptor, MTLDepthStencilState, MTLDevice, MTLIndexType, MTLLoadAction,
    MTLPixelFormat, MTLPrimitiveType, MTLRenderCommandEncoder, MTLRenderPassDescriptor,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLStorageMode, MTLStoreAction,
    MTLTexture, MTLTextureDescriptor, MTLTextureUsage, MTLViewport, MTLWinding,
};

use super::dynamic::{encode_dynamic_shadow, DynamicShadowBatch};
use super::{build_light_vp, shadow_uniform_params, ShadowConfig, ShadowQuality, ShadowStats};
use crate::device::MetalDevice;
use crate::origin::RenderOrigin;
use crate::shader::{compile_library, BindingSlot, ResourceMapEntry};

const SHADOW_WGSL: &str = include_str!("../shaders/shadow.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ShadowUniforms {
    light_vp: [f32; 16],
    offset: [f32; 4],
}

type ShadowCubes<'a> = (
    &'a ProtocolObject<dyn MTLBuffer>,
    &'a ProtocolObject<dyn MTLBuffer>,
    &'a ProtocolObject<dyn MTLBuffer>,
    usize,
);

/// 方向光阴影深度渲染器与回退纹理。
pub(crate) struct ShadowPass {
    world_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    cube_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    depth_state: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    config: ShadowConfig,
    shadow_map: Option<Retained<ProtocolObject<dyn MTLTexture>>>,
    fallback_map: Retained<ProtocolObject<dyn MTLTexture>>,
    allocated_size: u32,
    light_vp: Mat4,
    redraws: u64,
}

impl ShadowPass {
    /// 编译阴影深度着色器并创建回退 `1×1` 深度纹理。
    pub(crate) fn new(device: &MetalDevice) -> Result<Self, String> {
        let bindings = [ResourceMapEntry {
            group: 0,
            binding: 0,
            slot: BindingSlot::Buffer(0),
        }];
        let lib = compile_library(&device.raw, SHADOW_WGSL, &bindings)?;
        let world_vd = crate::world_voxel::world_vertex_descriptor();
        let cube_vd = crate::scene::cube_vertex_descriptor();

        let world_pso = build_depth_pso(device, &lib, "vs_shadow_world", &world_vd)?;
        let cube_pso = build_depth_pso(device, &lib, "vs_shadow_cube", &cube_vd)?;

        let ds = MTLDepthStencilDescriptor::new();
        ds.setDepthCompareFunction(MTLCompareFunction::Less);
        ds.setDepthWriteEnabled(true);
        let depth_state = device
            .raw
            .newDepthStencilStateWithDescriptor(&ds)
            .ok_or_else(|| "创建阴影 MTLDepthStencilState 失败".to_string())?;

        let fallback_map = alloc_depth_tex(&device.raw, 1)?;
        let config = ShadowConfig::default();
        let mut pass = Self {
            world_pso,
            cube_pso,
            depth_state,
            config,
            shadow_map: None,
            fallback_map,
            allocated_size: 0,
            light_vp: Mat4::IDENTITY,
            redraws: 0,
        };
        if config.quality.is_enabled() {
            pass.ensure_map(&device.raw)?;
        }
        Ok(pass)
    }

    pub(crate) fn set_quality(&mut self, device: &ProtocolObject<dyn MTLDevice>, q: ShadowQuality) {
        self.config.quality = q;
        if q.is_enabled() {
            let _ = self.ensure_map(device);
        } else {
            self.shadow_map = None;
            self.allocated_size = 0;
        }
    }

    pub(crate) fn set_config(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        config: ShadowConfig,
    ) {
        self.config = config;
        if config.quality.is_enabled() {
            let _ = self.ensure_map(device);
        } else {
            self.shadow_map = None;
            self.allocated_size = 0;
        }
    }

    pub(crate) fn stats(&self) -> ShadowStats {
        ShadowStats {
            map_size: if self.config.quality.is_enabled() {
                self.allocated_size
            } else {
                0
            },
            redraws: self.redraws,
        }
    }

    /// 返回供主场景/世界体素采样绑定的阴影深度纹理（关闭时返回 `1×1` 回退纹理）。
    pub(crate) fn texture(&self) -> &ProtocolObject<dyn MTLTexture> {
        self.shadow_map
            .as_deref()
            .unwrap_or(self.fallback_map.as_ref())
    }

    pub(crate) fn light_vp(&self) -> Mat4 {
        self.light_vp
    }

    pub(crate) fn uniform_params(&self, sun_y: f32, overcast: f32) -> [f32; 4] {
        shadow_uniform_params(self.config, sun_y, overcast)
    }

    /// 计算光空间矩阵并（在阴影启用且太阳在地平线上方时）记录阴影深度通道。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn encode(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        cmd: &ProtocolObject<dyn MTLCommandBuffer>,
        eye_local: Vec3,
        sun_dir: Vec3,
        origin: RenderOrigin,
        world_voxels: &crate::world_voxel::WorldVoxelStore,
        cubes: Option<ShadowCubes<'_>>,
        dynamic: Option<DynamicShadowBatch<'_>>,
    ) -> Result<bool, String> {
        if !self.config.quality.is_enabled() || sun_dir.y <= -0.02 {
            self.light_vp = Mat4::IDENTITY;
            return Ok(false);
        }
        self.ensure_map(device)?;
        let Some(map) = &self.shadow_map else {
            return Ok(false);
        };
        let size = self.allocated_size;
        let light_vp = build_light_vp(eye_local, sun_dir, self.config.quality.radius(), size);
        self.light_vp = light_vp;

        let pass = MTLRenderPassDescriptor::new();
        let depth = pass.depthAttachment();
        depth.setTexture(Some(map));
        depth.setLoadAction(MTLLoadAction::Clear);
        depth.setStoreAction(MTLStoreAction::Store);
        depth.setClearDepth(1.0);

        let encoder = cmd
            .renderCommandEncoderWithDescriptor(&pass)
            .ok_or_else(|| "创建阴影 RenderCommandEncoder 失败".to_string())?;
        encoder.setViewport(MTLViewport {
            originX: 0.0,
            originY: 0.0,
            width: size as f64,
            height: size as f64,
            znear: 0.0,
            zfar: 1.0,
        });
        encoder.setFrontFacingWinding(MTLWinding::CounterClockwise);
        encoder.setCullMode(MTLCullMode::None);
        encoder.setDepthStencilState(Some(&self.depth_state));
        encoder.setDepthBias_slopeScale_clamp(1.5, 2.0, 0.0);

        // 1) 世界体素不透明层与动态合并网格复用 `world_pso` 投射阴影。
        encoder.setRenderPipelineState(&self.world_pso);
        let light_cols = light_vp.to_cols_array();
        world_voxels.encode_shadow(&encoder, origin, &light_cols);
        encode_dynamic_shadow(&encoder, &light_cols, dynamic);

        // 2) 场景与移动立方体投射阴影。
        if let Some((unit_vb, unit_ib, inst_buf, count)) = cubes {
            if count > 0 {
                let u = ShadowUniforms {
                    light_vp: light_cols,
                    offset: [0.0; 4],
                };
                let bytes = bytemuck::bytes_of(&u);
                encoder.setRenderPipelineState(&self.cube_pso);
                // SAFETY: 顶点/索引/实例缓冲均归属同一设备且长度匹配。
                unsafe {
                    encoder.setVertexBytes_length_atIndex(
                        NonNull::new_unchecked(bytes.as_ptr() as *mut std::ffi::c_void),
                        bytes.len(),
                        0,
                    );
                    encoder.setVertexBuffer_offset_atIndex(Some(unit_vb), 0, 1);
                    encoder.setVertexBuffer_offset_atIndex(Some(inst_buf), 0, 2);
                    encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset_instanceCount(
                        MTLPrimitiveType::Triangle,
                        36,
                        MTLIndexType::UInt32,
                        unit_ib,
                        0,
                        count,
                    );
                }
            }
        }

        encoder.endEncoding();
        self.redraws = self.redraws.saturating_add(1);
        Ok(true)
    }

    fn ensure_map(&mut self, device: &ProtocolObject<dyn MTLDevice>) -> Result<(), String> {
        let want = self.config.quality.map_size();
        if want == 0 {
            return Ok(());
        }
        if self.shadow_map.is_some() && self.allocated_size == want {
            return Ok(());
        }
        self.shadow_map = Some(alloc_depth_tex(device, want)?);
        self.allocated_size = want;
        Ok(())
    }
}

fn build_depth_pso(
    device: &MetalDevice,
    lib: &crate::shader::CompiledLibrary,
    vs_name: &str,
    vd: &objc2_metal::MTLVertexDescriptor,
) -> Result<Retained<ProtocolObject<dyn MTLRenderPipelineState>>, String> {
    let vs = lib.function(vs_name)?;
    let desc = MTLRenderPipelineDescriptor::new();
    desc.setVertexFunction(Some(&vs));
    desc.setFragmentFunction(None);
    desc.setVertexDescriptor(Some(vd));
    desc.setDepthAttachmentPixelFormat(MTLPixelFormat::Depth32Float);
    device.create_render_pipeline(&desc)
}

fn alloc_depth_tex(
    device: &ProtocolObject<dyn MTLDevice>,
    size: u32,
) -> Result<Retained<ProtocolObject<dyn MTLTexture>>, String> {
    let s = size.max(1) as usize;
    // SAFETY: 尺寸 >= 1，像素格式有效。
    let desc = unsafe {
        MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
            MTLPixelFormat::Depth32Float,
            s,
            s,
            false,
        )
    };
    desc.setStorageMode(MTLStorageMode::Private);
    desc.setUsage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
    device
        .newTextureWithDescriptor(&desc)
        .ok_or_else(|| format!("分配阴影深度纹理失败 ({s}x{s})"))
}
