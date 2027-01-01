//! 光学镜头畸变、鱼眼与 TAA 抖动重建通道。仅在启用光学镜头效果时按需创建，关闭时零开销。

use super::parts::fill;
use crate::optics::lenses::{radial_fit_scale, FisheyeCrop, FisheyeKind, OpticalLens, WarpRecon};
use wgpu::*;

/// 供 `shader_catalog_tests` 校验的着色器源码。
pub(crate) const SOURCE: &str = include_str!("warp/warp.wgsl");

struct WarpTargets {
    size: [u32; 2],
    staged: TextureView,
    history: [TextureView; 2],
}

pub(crate) struct Warp {
    format: TextureFormat,
    layout: BindGroupLayout,
    sampler: Sampler,
    params: Buffer,
    pipeline: RenderPipeline,
    copy_pipeline: RenderPipeline,
    blank: TextureView,
    targets: Option<WarpTargets>,
    turn: usize,
    has_history: bool,
    settled_frames: u32,
}

impl Warp {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("warp"),
            source: ShaderSource::Wgsl(SOURCE.into()),
        });
        let tex = |binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("warp"),
            entries: &[
                tex(0),
                tex(1),
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 3,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipe_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("warp"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |entry| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipe_layout),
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
                    entry_point: Some(entry),
                    targets: &[Some(ColorTargetState {
                        format,
                        blend: None,
                        write_mask: ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        let blank_tex = device.create_texture(&TextureDescriptor {
            label: Some("warp_blank"),
            size: Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        Self {
            format,
            layout,
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            params: device.create_buffer(&BufferDescriptor {
                label: Some("warp_params"),
                size: 64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            pipeline: make("fs"),
            copy_pipeline: make("fs_copy"),
            blank: blank_tex.create_view(&Default::default()),
            targets: None,
            turn: 0,
            has_history: false,
            settled_frames: 0,
        }
    }

    pub fn reset(&mut self) {
        self.has_history = false;
        self.settled_frames = 0;
        self.turn = 0;
    }

    pub fn fit(&mut self, device: &Device, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let make = |label| {
            device
                .create_texture(&TextureDescriptor {
                    label: Some(label),
                    size: Extent3d {
                        width: size[0].max(1),
                        height: size[1].max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: self.format,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        self.targets = Some(WarpTargets {
            size,
            staged: make("warp_staged"),
            history: [make("warp_hist_a"), make("warp_hist_b")],
        });
        self.reset();
    }

    pub fn staged_view(&self) -> Option<&TextureView> {
        self.targets.as_ref().map(|t| &t.staged)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        target: &TextureView,
        size: [u32; 2],
        fovy: f32,
        jitter_px: [f32; 2],
        moving: bool,
        optical: &OpticalLens,
    ) {
        self.fit(device, size);
        let Some(t) = &self.targets else { return };
        let res = optical.resolved();
        let aspect = size[0].max(1) as f32 / size[1].max(1) as f32;
        let tan_half = (fovy * 0.5).tan().max(1e-3);
        let fit_scale = if res.fisheye == FisheyeKind::None {
            radial_fit_scale(aspect, res.k1, res.k2, res.k3)
        } else {
            1.0
        };
        let wants_taa = matches!(optical.recon, WarpRecon::Auto | WarpRecon::TaaJitter);
        let blend = if wants_taa && !moving && self.has_history {
            self.settled_frames = (self.settled_frames + 1).min(15);
            (self.settled_frames as f32 / (self.settled_frames as f32 + 1.0)).min(0.875)
        } else {
            self.settled_frames = 0;
            0.0
        };
        let crop = f32::from(u8::from(optical.fisheye_crop == FisheyeCrop::MatchWidth));
        let values = [
            aspect,
            tan_half,
            res.k1,
            res.k2,
            res.k3,
            fit_scale,
            res.lateral_ca,
            res.fisheye.as_f32(),
            crop,
            blend,
            jitter_px[0],
            jitter_px[1],
            res.soft_focus,
            size[0].max(1) as f32,
            size[1].max(1) as f32,
            0.0,
        ];
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&values));
        let prev = if blend > 0.0 {
            &t.history[self.turn]
        } else {
            &self.blank
        };
        let group = self.group(device, &t.staged, prev);
        let clear = LoadOp::Clear(Color::BLACK);
        if wants_taa {
            let next = 1 - self.turn;
            fill(encoder, &self.pipeline, &group, &t.history[next], clear);
            let copy_group = self.group(device, &t.history[next], &self.blank);
            fill(encoder, &self.copy_pipeline, &copy_group, target, clear);
            self.turn = next;
            self.has_history = true;
        } else {
            fill(encoder, &self.pipeline, &group, target, clear);
            self.has_history = false;
            self.settled_frames = 0;
        }
    }

    fn group(&self, device: &Device, src: &TextureView, hist: &TextureView) -> BindGroup {
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("warp"),
            layout: &self.layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(src),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(hist),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(&self.sampler),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: self.params.as_entire_binding(),
                },
            ],
        })
    }
}

#[cfg(test)]
mod tests;
