//! 编译 V2 计算管线并装配双特征池（`A0`/`A1`）+ `latent[now]` 槽位复用结构。

use crate::v2::layout::{load_v2, V2Widths};
use crate::v2::shaders;
use crate::Weights;
use mw_graphics::{General, Upscaler};
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::*;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct FrameV2 {
    pub(crate) render: [u32; 2],
    pub(crate) display: [u32; 2],
    pub(crate) half_size: [u32; 2],
    pub(crate) jitter: [f32; 2],
    pub(crate) near: f32,
    pub(crate) far: f32,
    pub(crate) reset: u32,
    pub(crate) pad: u32,
}

pub(crate) struct GatedPipelines {
    pub(crate) pipeline: ComputePipeline,
    pub(crate) weights: Buffer,
}

pub(crate) struct ConvPipelines {
    pub(crate) pipeline: ComputePipeline,
    pub(crate) weights: Buffer,
}

/// 第二代递归特征神经时域超分网络（支持独立 `scratch` 与修正 `correct` 双模式）。
pub struct TsrV2 {
    pub(crate) device: Device,
    pub(crate) queue: Queue,
    pub(crate) general: Option<Box<dyn Upscaler>>,
    pub(crate) correct: bool,
    pub(crate) widths: V2Widths,
    pub(crate) dilate: ComputePipeline,
    pub(crate) stem: ConvPipelines,
    pub(crate) enc1: Vec<GatedPipelines>,
    pub(crate) pool: ComputePipeline,
    pub(crate) enc2_proj: ConvPipelines,
    pub(crate) enc2: Vec<GatedPipelines>,
    pub(crate) merge2: ConvPipelines,
    pub(crate) dec2: Vec<GatedPipelines>,
    pub(crate) latent: ConvPipelines,
    pub(crate) compose: ConvPipelines,
    pub(crate) frame: Buffer,
    pub(crate) sizes: [Buffer; 2],
    pub(crate) images: Result<crate::v2::buffers::BuffersV2, String>,
    pub(crate) turn: usize,
    pub(crate) primed: bool,
}

fn make_pipeline(device: &Device, source: String) -> ComputePipeline {
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("tsr v2"),
        source: ShaderSource::Wgsl(source.into()),
    });
    device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some("tsr v2"),
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    })
}

impl TsrV2 {
    /// 构建独立 `scratch` 模式 V2 网络（不依赖通用超分，全后端可用）。
    pub fn new_scratch(
        device: &Device,
        queue: &Queue,
        weights: &Weights,
        linear: bool,
    ) -> Result<Self, String> {
        Self::new(device, queue, weights, linear, None)
    }

    /// 构建 `correct` 模式 V2 网络（以通用超分为候选与输入）。
    pub fn new_correct(
        device: &Device,
        queue: &Queue,
        weights: &Weights,
        linear: bool,
        general: General,
    ) -> Result<Self, String> {
        Self::new(device, queue, weights, linear, Some(general))
    }

    /// 通用构造：按权重结构决定是否要求 `general`。
    pub fn new(
        device: &Device,
        queue: &Queue,
        weights: &Weights,
        linear: bool,
        general: Option<General>,
    ) -> Result<Self, String> {
        if !linear {
            return Err("V2 网络要求线性亮度与曝光输入".into());
        }
        let loaded = load_v2(weights)?;
        let general = if loaded.correct {
            let g = general
                .ok_or_else(|| "V2 correct 模式需要通用超分输入".to_string())?
                .map_err(|why| format!("V2 correct 模式无法使用通用超分：{why}"))?;
            Some(g)
        } else {
            None
        };
        let upload = |data: &[f32]| {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some("tsr v2 weights"),
                contents: bytemuck::cast_slice(data),
                usage: BufferUsages::STORAGE,
            })
        };
        let conv = |src: String, data: &[f32]| ConvPipelines {
            pipeline: make_pipeline(device, src),
            weights: upload(data),
        };
        let gated_list = |blocks: &[crate::v2::layout::GatedBlock]| {
            blocks
                .iter()
                .map(|b| GatedPipelines {
                    pipeline: make_pipeline(device, shaders::gated_res(b)),
                    weights: upload(&b.data),
                })
                .collect::<Vec<_>>()
        };
        let uniform = |size| {
            device.create_buffer(&BufferDescriptor {
                label: Some("tsr v2 uniform"),
                size,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let [b, _] = loaded.widths.0;
        Ok(Self {
            device: device.clone(),
            queue: queue.clone(),
            general,
            correct: loaded.correct,
            widths: loaded.widths,
            dilate: make_pipeline(device, shaders::dilate()),
            stem: conv(
                shaders::stem(&loaded.stem, loaded.correct),
                &loaded.stem.data,
            ),
            enc1: gated_list(&loaded.enc1),
            pool: make_pipeline(device, shaders::pool(b)),
            enc2_proj: conv(
                shaders::conv1x1(&loaded.enc2_proj, b),
                &loaded.enc2_proj.data,
            ),
            enc2: gated_list(&loaded.enc2),
            merge2: conv(shaders::conv1x1(&loaded.merge2, b), &loaded.merge2.data),
            dec2: gated_list(&loaded.dec2),
            latent: conv(shaders::latent(b), &loaded.latent.data),
            compose: conv(shaders::compose(b, loaded.correct), &loaded.head.data),
            frame: uniform(size_of::<FrameV2>() as u64),
            sizes: [uniform(16), uniform(16)],
            images: Err("V2 网络还没有设置尺寸".into()),
            turn: 0,
            primed: false,
        })
    }

    /// 返回当前已分配分辨率下的逻辑显存报告。
    pub fn memory_report(&self) -> Option<crate::v2::buffers::MemoryReport> {
        self.images.as_ref().ok().map(|b| b.report)
    }
}
