//! macOS 原生 Metal 天气云层与雨雪粒子绘制通道。
use std::ptr::NonNull;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlendFactor, MTLBlendOperation, MTLBuffer, MTLColorWriteMask, MTLCompareFunction,
    MTLDepthStencilDescriptor, MTLDepthStencilState, MTLDevice, MTLPixelFormat, MTLPrimitiveType,
    MTLRenderCommandEncoder, MTLRenderPipelineDescriptor, MTLRenderPipelineState,
    MTLResourceOptions,
};

use super::{
    cloud_uniform_params, weather_uniform_params, RainUniforms, WeatherState,
    DEFAULT_RAIN_INSTANCES, RAIN_COVER_CELLS, RAIN_COVER_SIDE,
};
use crate::device::MetalDevice;
use crate::scene::SceneUniforms;
use crate::shader::{compile_library, BindingSlot, ResourceMapEntry};

const WEATHER_WGSL: &str = include_str!("../shaders/weather.wgsl");

/// 天气渲染通道（云层背景 + 雨丝/水花/雪花粒子）。
pub(crate) struct WeatherPass {
    cloud_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    rain_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    depth_cloud: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    depth_rain: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    rain_buf: Retained<ProtocolObject<dyn MTLBuffer>>,
    state: WeatherState,
    cover_heights: Vec<f32>,
    snow_bits: [u32; RAIN_COVER_SIDE],
    clouds_enabled: bool,
    dirty: bool,
}

impl WeatherPass {
    /// 编译天气着色器并初始化雨雪统一缓冲。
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
                slot: BindingSlot::Buffer(1),
            },
        ];
        let lib = compile_library(&device.raw, WEATHER_WGSL, &bindings)?;
        let cloud_pso = build_blend_mrt_pso(device, &lib, "vs_cloud", "fs_cloud")?;
        let rain_pso = build_blend_mrt_pso(device, &lib, "vs_rain", "fs_rain")?;

        let depth_cloud = make_depth(&device.raw, MTLCompareFunction::LessEqual, false)?;
        let depth_rain = make_depth(&device.raw, MTLCompareFunction::Less, false)?;

        let initial = RainUniforms::default();
        let bytes = bytemuck::bytes_of(&initial);
        // SAFETY: `bytes` 非空且在同步拷贝调用期间有效。
        let rain_buf = unsafe {
            device.raw.newBufferWithBytes_length_options(
                NonNull::new_unchecked(bytes.as_ptr() as *mut std::ffi::c_void),
                bytes.len(),
                MTLResourceOptions::StorageModeShared,
            )
        }
        .ok_or_else(|| "创建 RainUniforms MTLBuffer 失败".to_string())?;

        Ok(Self {
            cloud_pso,
            rain_pso,
            depth_cloud,
            depth_rain,
            rain_buf,
            state: WeatherState::default(),
            cover_heights: vec![-1024.0; RAIN_COVER_CELLS],
            snow_bits: [0; RAIN_COVER_SIDE],
            clouds_enabled: true,
            dirty: true,
        })
    }

    pub(crate) fn set_state(&mut self, state: WeatherState) {
        if self.state != state {
            self.state = state;
            self.dirty = true;
        }
    }

    pub(crate) fn set_cover(&mut self, heights: &[f32], snow_bits: &[u32]) {
        let n = heights.len().min(RAIN_COVER_CELLS);
        self.cover_heights[..n].copy_from_slice(&heights[..n]);
        let s = snow_bits.len().min(RAIN_COVER_SIDE);
        self.snow_bits[..s].copy_from_slice(&snow_bits[..s]);
        self.dirty = true;
    }

    pub(crate) fn set_clouds_enabled(&mut self, on: bool) {
        self.clouds_enabled = on;
    }

    pub(crate) fn weather_params(&self) -> [f32; 4] {
        weather_uniform_params(&self.state)
    }

    pub(crate) fn cloud_params(&self, daylight: f32) -> [f32; 4] {
        cloud_uniform_params(&self.state, daylight)
    }

    /// 将当前天气的云层（天空之上、地形之后被深度遮挡）绘制到活跃场景编码器。
    pub(crate) fn encode_clouds(
        &self,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        uniforms: &SceneUniforms,
    ) {
        if !self.clouds_enabled {
            return;
        }
        let u_bytes = bytemuck::bytes_of(uniforms);
        encoder.setRenderPipelineState(&self.cloud_pso);
        encoder.setDepthStencilState(Some(&self.depth_cloud));
        // SAFETY: `u_bytes` < 4 KiB，Metal 按值拷贝到命令缓冲。
        unsafe {
            let ptr = NonNull::new_unchecked(u_bytes.as_ptr() as *mut std::ffi::c_void);
            encoder.setVertexBytes_length_atIndex(ptr, u_bytes.len(), 0);
            encoder.setFragmentBytes_length_atIndex(ptr, u_bytes.len(), 0);
            encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3);
        }
    }

    /// 将当前帧雨丝、地面水花和雪花粒子绘制到活跃场景编码器。
    pub(crate) fn encode_rain(
        &mut self,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        uniforms: &SceneUniforms,
    ) {
        if self.state.rain <= 0.001 && !self.state.force_snow {
            return;
        }
        if self.dirty {
            let packed = RainUniforms::pack(
                &self.state,
                Some(&self.cover_heights),
                Some(&self.snow_bits),
            );
            let bytes = bytemuck::bytes_of(&packed);
            // SAFETY: `StorageModeShared` 缓冲长度精确等于 `RainUniforms`。
            unsafe {
                let dst = self.rain_buf.contents().as_ptr() as *mut u8;
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
            }
            self.dirty = false;
        }
        let count =
            ((DEFAULT_RAIN_INSTANCES as f32) * self.state.rain.clamp(0.15, 1.0)).round() as usize;
        let u_bytes = bytemuck::bytes_of(uniforms);
        encoder.setRenderPipelineState(&self.rain_pso);
        encoder.setDepthStencilState(Some(&self.depth_rain));
        // SAFETY: `rain_buf` 归属当前设备，尺寸匹配 `RainUniforms`；无顶点缓冲由 shader 生成。
        unsafe {
            let ptr = NonNull::new_unchecked(u_bytes.as_ptr() as *mut std::ffi::c_void);
            encoder.setVertexBytes_length_atIndex(ptr, u_bytes.len(), 0);
            encoder.setFragmentBytes_length_atIndex(ptr, u_bytes.len(), 0);
            encoder.setVertexBuffer_offset_atIndex(Some(&self.rain_buf), 0, 1);
            encoder.setFragmentBuffer_offset_atIndex(Some(&self.rain_buf), 0, 1);
            encoder.drawPrimitives_vertexStart_vertexCount_instanceCount(
                MTLPrimitiveType::Triangle,
                0,
                6,
                count.max(1),
            );
        }
    }
}

fn build_blend_mrt_pso(
    device: &MetalDevice,
    lib: &crate::shader::CompiledLibrary,
    vs_name: &str,
    fs_name: &str,
) -> Result<Retained<ProtocolObject<dyn MTLRenderPipelineState>>, String> {
    let vs = lib.function(vs_name)?;
    let fs = lib.function(fs_name)?;
    let desc = MTLRenderPipelineDescriptor::new();
    desc.setVertexFunction(Some(&vs));
    desc.setFragmentFunction(Some(&fs));
    // SAFETY: 附件 0 (color) 与 1 (motion) 与 ScenePass 共享 MRT 描述符。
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

        let c1 = desc.colorAttachments().objectAtIndexedSubscript(1);
        c1.setPixelFormat(MTLPixelFormat::RG16Float);
        c1.setWriteMask(MTLColorWriteMask::None);
    }
    desc.setDepthAttachmentPixelFormat(MTLPixelFormat::Depth32Float);
    device.create_render_pipeline(&desc)
}

fn make_depth(
    device: &ProtocolObject<dyn MTLDevice>,
    compare: MTLCompareFunction,
    write: bool,
) -> Result<Retained<ProtocolObject<dyn MTLDepthStencilState>>, String> {
    let desc = MTLDepthStencilDescriptor::new();
    desc.setDepthCompareFunction(compare);
    desc.setDepthWriteEnabled(write);
    device
        .newDepthStencilStateWithDescriptor(&desc)
        .ok_or_else(|| "创建天气 MTLDepthStencilState 失败".to_string())
}
