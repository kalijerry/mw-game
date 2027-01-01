//! 拍照亮度辅助。一个工作组直接写实例缓冲，统计与绘图之间无需 CPU 回读。
use crate::Renderer;
use wgpu::*;

#[derive(Default)]
pub(super) struct Meter {
    pub enabled: bool,
    plot: Option<Plot>,
}

struct Plot {
    gather: [ComputePipeline; 2],
    bars: RenderPipeline,
    heights: Buffer,
    bound: Option<(TextureView, bool, BindGroup)>,
}

impl Renderer {
    pub fn set_photo_histogram(&mut self, enabled: bool) -> Result<(), String> {
        if enabled && self.photo.plot.is_none() {
            let screen = &self.screen;
            self.photo.plot = Some(crate::guarded(&screen.device, || {
                Plot::new(&screen.device, screen.format)
            })?);
        }
        self.photo.enabled = enabled;
        if !enabled {
            if let Some(plot) = &mut self.photo.plot {
                plot.bound = None;
            }
        }
        Ok(())
    }

    pub(super) fn draw_histogram(&mut self, enc: &mut CommandEncoder, target: &TextureView) {
        if !self.photo.enabled {
            return;
        }
        let Some(scene) = &self.stage.targets.scene else {
            return;
        };
        if let Some(plot) = &mut self.photo.plot {
            plot.draw(
                &self.screen.device,
                enc,
                &scene.view,
                !self.stage.linear(),
                target,
            );
        }
    }
}

impl Plot {
    fn new(device: &Device, format: TextureFormat) -> Self {
        let label = Some("photo histogram");
        let module = device.create_shader_module(include_wgsl!("photo.wgsl"));
        let gather = [0., 1.].map(|encoded| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label,
                layout: None,
                module: &module,
                entry_point: Some("meter"),
                compilation_options: PipelineCompilationOptions {
                    constants: &[("encoded", encoded)],
                    ..Default::default()
                },
                cache: None,
            })
        });
        let bars = device.create_render_pipeline(&RenderPipelineDescriptor {
            label,
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[VertexBufferLayout {
                    array_stride: 4,
                    step_mode: VertexStepMode::Instance,
                    attributes: &vertex_attr_array![0=>Float32],
                }],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        });
        let heights = device.create_buffer(&BufferDescriptor {
            label,
            size: 32 * 4,
            usage: BufferUsages::VERTEX | BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        Self {
            gather,
            bars,
            heights,
            bound: None,
        }
    }

    fn draw(
        &mut self,
        device: &Device,
        enc: &mut CommandEncoder,
        source: &TextureView,
        encoded: bool,
        target: &TextureView,
    ) {
        let pipeline = &self.gather[usize::from(encoded)];
        if self
            .bound
            .as_ref()
            .is_none_or(|(v, e, _)| v != source || *e != encoded)
        {
            let group = device.create_bind_group(&BindGroupDescriptor {
                label: Some("photo meter"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::TextureView(source),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: self.heights.as_entire_binding(),
                    },
                ],
            });
            self.bound = Some((source.clone(), encoded, group));
        }
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.bound.as_ref().unwrap().2, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        let size = target.texture().size();
        let w = (size.width as f32 * 0.26).min(280.);
        let h = (w * 0.4).min(size.height as f32 * 0.24);
        let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
            label: Some("photo bars"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_viewport(
            size.width as f32 * 0.98 - w,
            size.height as f32 * 0.04,
            w,
            h,
            0.,
            1.,
        );
        pass.set_pipeline(&self.bars);
        pass.set_vertex_buffer(0, self.heights.slice(..));
        pass.draw(0..6, 0..32);
    }
}
