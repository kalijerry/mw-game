//! 已经做完色调映射、不走后处理的画面，单独乘一遍暗角。
use super::parts::fill;
use wgpu::*;

pub(crate) struct Shade {
    values: Buffer,
    pipeline: RenderPipeline,
    group: BindGroup,
}

impl Shade {
    pub fn new(device: &Device, window: TextureFormat) -> Self {
        let module = device.create_shader_module(include_wgsl!("../post.wgsl"));
        let constants = [("to_linear", f64::from(u8::from(window.is_srgb())))];
        let options = || PipelineCompilationOptions {
            constants: &constants,
            ..Default::default()
        };
        // 只乘颜色：结果 = 窗口已有颜色 × 输出。
        let multiply = BlendComponent {
            src_factor: BlendFactor::Zero,
            dst_factor: BlendFactor::Src,
            operation: BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("vignette"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: options(),
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("frame_edge"),
                targets: &[Some(ColorTargetState {
                    format: window,
                    blend: Some(BlendState {
                        color: multiply,
                        alpha: BlendComponent::REPLACE,
                    }),
                    write_mask: ColorWrites::COLOR,
                })],
                compilation_options: options(),
            }),
            cache: None,
            multiview_mask: None,
        });
        let values = device.create_buffer(&BufferDescriptor {
            label: Some("vignette"),
            size: 64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("vignette"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[BindGroupEntry {
                binding: 2,
                resource: values.as_entire_binding(),
            }],
        });
        Self {
            values,
            pipeline,
            group,
        }
    }

    pub fn draw(
        &self,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        to: &TextureView,
        strength: f32,
    ) {
        // 布局同 `post.wgsl` 的 `Look`，这里只有暗角一项有用。
        let values = [
            0.,
            0.,
            0.,
            0.,
            1.,
            strength.clamp(0., 1.),
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0f32,
        ];
        queue.write_buffer(&self.values, 0, bytemuck::cast_slice(&values));
        fill(encoder, &self.pipeline, &self.group, to, LoadOp::Load);
    }
}
