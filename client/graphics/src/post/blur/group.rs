//! 从 `blur` 拆出：`group`、`sheet`、`layout` 等。

use super::*;

pub(super) fn sheet(
    device: &Device,
    label: &str,
    size: [u32; 2],
    format: TextureFormat,
) -> TextureView {
    let output = Output { format, samples: 1 };
    let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC;
    targets::texture(device, label, size, output, usage).create_view(&Default::default())
}

pub(super) fn layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, ty| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let image = |sample_type| BindingType::Texture {
        sample_type,
        view_dimension: TextureViewDimension::D2,
        multisampled: false,
    };
    let color = image(TextureSampleType::Float { filterable: true });
    let values = BindingType::Buffer {
        ty: BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("depth blur"),
        entries: &[
            entry(0, color),
            entry(1, BindingType::Sampler(SamplerBindingType::Filtering)),
            entry(2, values),
            entry(3, image(TextureSampleType::Depth)),
            entry(4, color),
            entry(5, color),
            entry(6, color),
        ],
    })
}

pub(super) fn pass(
    encoder: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    group: &BindGroup,
    to: &[&TextureView],
    load: LoadOp<Color>,
) {
    let targets: Vec<_> = to
        .iter()
        .map(|view| {
            Some(RenderPassColorAttachment {
                depth_slice: None,
                view,
                resolve_target: None,
                ops: Operations {
                    load,
                    store: StoreOp::Store,
                },
            })
        })
        .collect();
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("depth blur"),
        color_attachments: &targets,
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

impl Blur {
    pub(super) fn group(
        &self,
        device: &Device,
        (image, depth): (&TextureView, &TextureView),
        focus: &TextureView,
        [behind, front]: [&TextureView; 2],
    ) -> BindGroup {
        let entry = |binding, resource| BindGroupEntry { binding, resource };
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("depth blur"),
            layout: &self.layout,
            entries: &[
                entry(0, BindingResource::TextureView(image)),
                entry(1, BindingResource::Sampler(&self.sampler)),
                entry(2, self.values.as_entire_binding()),
                entry(3, BindingResource::TextureView(depth)),
                entry(4, BindingResource::TextureView(focus)),
                entry(5, BindingResource::TextureView(behind)),
                entry(6, BindingResource::TextureView(front)),
            ],
        })
    }
}
