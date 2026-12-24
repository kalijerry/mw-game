//! macOS 原生 Metal 水下与熔岩浸没屏幕后处理通道。
use std::ptr::NonNull;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlitCommandEncoder, MTLCommandBuffer, MTLCommandEncoder, MTLDevice, MTLLoadAction,
    MTLPixelFormat, MTLPrimitiveType, MTLRenderCommandEncoder, MTLRenderPassDescriptor,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLSamplerAddressMode,
    MTLSamplerDescriptor, MTLSamplerMinMagFilter, MTLSamplerState, MTLStorageMode, MTLStoreAction,
    MTLTexture, MTLTextureDescriptor, MTLTextureUsage, MTLViewport,
};

use super::{SubmergedState, WaterPostUniforms};
use crate::device::MetalDevice;
use crate::shader::{compile_library, BindingSlot, ResourceMapEntry};
use crate::targets::{Targets, NEAR};

const WATER_POST_WGSL: &str = include_str!("../shaders/water_post.wgsl");

/// 水下/熔岩浸没全屏后处理通道（未浸没时零拷贝零绘制）。
pub(crate) struct WaterFxPass {
    pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    sampler: Retained<ProtocolObject<dyn MTLSamplerState>>,
    scratch: Option<Retained<ProtocolObject<dyn MTLTexture>>>,
    scratch_size: [u32; 2],
    state: SubmergedState,
}

impl WaterFxPass {
    /// 编译水下/熔岩后处理着色器与采样器。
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
                slot: BindingSlot::Texture(1),
            },
            ResourceMapEntry {
                group: 0,
                binding: 3,
                slot: BindingSlot::Sampler(0),
            },
        ];
        let lib = compile_library(&device.raw, WATER_POST_WGSL, &bindings)?;
        let vs = lib.function("vs_water_post")?;
        let fs = lib.function("fs_water_post")?;
        let desc = MTLRenderPipelineDescriptor::new();
        desc.setVertexFunction(Some(&vs));
        desc.setFragmentFunction(Some(&fs));
        // SAFETY: 附件 0 为主 HDR 场景颜色目标。
        unsafe {
            desc.colorAttachments()
                .objectAtIndexedSubscript(0)
                .setPixelFormat(MTLPixelFormat::RGBA16Float);
        }
        let pso = device.create_render_pipeline(&desc)?;

        let sdesc = MTLSamplerDescriptor::new();
        sdesc.setMinFilter(MTLSamplerMinMagFilter::Linear);
        sdesc.setMagFilter(MTLSamplerMinMagFilter::Linear);
        sdesc.setSAddressMode(MTLSamplerAddressMode::ClampToEdge);
        sdesc.setTAddressMode(MTLSamplerAddressMode::ClampToEdge);
        let sampler = device
            .raw
            .newSamplerStateWithDescriptor(&sdesc)
            .ok_or_else(|| "创建水下后处理采样器失败".to_string())?;

        Ok(Self {
            pso,
            sampler,
            scratch: None,
            scratch_size: [0, 0],
            state: SubmergedState::default(),
        })
    }

    pub(crate) fn set_state(&mut self, state: SubmergedState) {
        self.state = state;
    }

    pub(crate) fn state(&self) -> SubmergedState {
        self.state
    }

    /// 当处于水下或熔岩中时，对 `targets.scene_color` 原地应用浸没后处理。
    /// 返回是否实际执行了后处理通道。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn encode(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        cmd: &ProtocolObject<dyn MTLCommandBuffer>,
        targets: &Targets,
        seconds: f32,
        eye_world_y: f32,
        far: f32,
        aspect: f32,
        daylight: f32,
    ) -> Result<bool, String> {
        if !self.state.is_active() {
            return Ok(false);
        }
        let size = targets.render_size;
        self.ensure_scratch(device, size)?;
        let Some(scratch) = &self.scratch else {
            return Ok(false);
        };

        // 1) 复制场景颜色到 scratch，避免同通道读写别名。
        let blit = cmd
            .blitCommandEncoder()
            .ok_or_else(|| "创建水下后处理拷贝 BlitCommandEncoder 失败".to_string())?;
        // SAFETY: `scene_color` 与 `scratch` 尺寸、格式完全一致。
        unsafe {
            blit.copyFromTexture_toTexture(&targets.scene_color, scratch);
        }
        blit.endEncoding();

        // 2) 全屏后处理写回 `scene_color`。
        let pass = MTLRenderPassDescriptor::new();
        // SAFETY: 附件 0 在有效范围内。
        let att = unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) };
        att.setTexture(Some(&targets.scene_color));
        att.setLoadAction(MTLLoadAction::DontCare);
        att.setStoreAction(MTLStoreAction::Store);
        let encoder = cmd
            .renderCommandEncoderWithDescriptor(&pass)
            .ok_or_else(|| "创建水下后处理 RenderCommandEncoder 失败".to_string())?;
        encoder.setViewport(MTLViewport {
            originX: 0.0,
            originY: 0.0,
            width: size[0] as f64,
            height: size[1] as f64,
            znear: 0.0,
            zfar: 1.0,
        });
        let u = WaterPostUniforms::build(
            self.state,
            seconds,
            eye_world_y,
            NEAR,
            far,
            aspect,
            daylight,
        );
        let bytes = bytemuck::bytes_of(&u);
        encoder.setRenderPipelineState(&self.pso);
        // SAFETY: `scratch` 与 `scene_depth` 来自同一设备并匹配编译槽位。
        unsafe {
            encoder.setFragmentBytes_length_atIndex(
                NonNull::new_unchecked(bytes.as_ptr() as *mut std::ffi::c_void),
                bytes.len(),
                0,
            );
            encoder.setFragmentTexture_atIndex(Some(scratch), 0);
            encoder.setFragmentTexture_atIndex(Some(&targets.scene_depth), 1);
            encoder.setFragmentSamplerState_atIndex(Some(&self.sampler), 0);
            encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3);
        }
        encoder.endEncoding();
        Ok(true)
    }

    fn ensure_scratch(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        size: [u32; 2],
    ) -> Result<(), String> {
        let w = size[0].max(1);
        let h = size[1].max(1);
        if self.scratch.is_some() && self.scratch_size == [w, h] {
            return Ok(());
        }
        // SAFETY: 尺寸 >= 1，像素格式有效。
        let desc = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                MTLPixelFormat::RGBA16Float,
                w as usize,
                h as usize,
                false,
            )
        };
        desc.setStorageMode(MTLStorageMode::Private);
        desc.setUsage(MTLTextureUsage::ShaderRead | MTLTextureUsage::RenderTarget);
        self.scratch = Some(
            device
                .newTextureWithDescriptor(&desc)
                .ok_or_else(|| format!("分配水下后处理纹理失败 ({w}x{h})"))?,
        );
        self.scratch_size = [w, h];
        Ok(())
    }
}
