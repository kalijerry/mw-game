//! 两种曝光都只写一张半精度浮点图。长曝光由混合单元在线更新加权均值。
use super::{LensGpu, Shutter, SOURCE};
use crate::pipeline::Output;
use crate::targets::{self, WIDE};
use wgpu::*;

pub(super) struct Pass {
    pub mode: Shutter,
    pub output: TextureView,
    size: [u32; 2],
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    sampler: Sampler,
    param: Buffer,
}

fn output(device: &Device, size: [u32; 2]) -> TextureView {
    let target = Output {
        format: WIDE,
        samples: 1,
    };
    let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC;
    targets::texture(device, "shutter", size, target, usage).create_view(&Default::default())
}

impl Pass {
    pub fn new(device: &Device, mode: Shutter, size: [u32; 2]) -> Self {
        let long = mode == Shutter::Long;
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("shutter"),
            source: ShaderSource::Wgsl(SOURCE.into()),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("shutter"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some(if long { "accumulate" } else { "motion" }),
                targets: &[Some(ColorTargetState {
                    format: WIDE,
                    blend: long.then_some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        });
        Self {
            mode,
            size,
            output: output(device, size),
            layout: pipeline.get_bind_group_layout(0),
            pipeline,
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            param: device.create_buffer(&BufferDescriptor {
                label: Some("exposure duration"),
                size: 16,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    pub fn record(
        &mut self,
        gpu: &mut LensGpu<'_>,
        size: [u32; 2],
        color: &TextureView,
        guides: Option<(&TextureView, &TextureView)>,
        param: f32,
    ) {
        if size != self.size {
            self.output = output(gpu.device, size);
            self.size = size;
        }
        gpu.queue
            .write_buffer(&self.param, 0, bytemuck::bytes_of(&param));
        let tex = |binding, view| BindGroupEntry {
            binding,
            resource: BindingResource::TextureView(view),
        };
        let (velocity, depth) = guides.unwrap_or((color, color));
        let entries = [
            tex(0, color),
            BindGroupEntry {
                binding: 1,
                resource: self.param.as_entire_binding(),
            },
            tex(2, velocity),
            tex(3, depth),
            BindGroupEntry {
                binding: 4,
                resource: BindingResource::Sampler(&self.sampler),
            },
        ];
        let group = gpu.device.create_bind_group(&BindGroupDescriptor {
            label: Some("shutter"),
            layout: &self.layout,
            entries: if guides.is_some() {
                &entries
            } else {
                &entries[..2]
            },
        });
        let load = if self.mode == Shutter::Long && param < 1. {
            LoadOp::Load
        } else {
            LoadOp::Clear(Color::BLACK)
        };
        super::super::parts::fill(gpu.encoder, &self.pipeline, &group, &self.output, load);
    }
}
