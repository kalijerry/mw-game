//! 手的图层：按窗口尺寸备好多重采样颜色和深度，画一遍，再叠到各个成品画面上。
use super::pipelines::{texture, Draw, Kit, Layer, Layered, LAYER, SAMPLES};
use wgpu::*;

impl Layered {
    fn fit(&mut self, device: &Device, size: [u32; 2]) {
        if self.layer.as_ref().is_some_and(|l| l.size == size) {
            return;
        }
        let draw = TextureUsages::RENDER_ATTACHMENT;
        let samples = texture(device, "hand samples", size, LAYER, SAMPLES, draw);
        let depth = texture(
            device,
            "hand depth",
            size,
            TextureFormat::Depth32Float,
            SAMPLES,
            draw,
        );
        let read = draw | TextureUsages::TEXTURE_BINDING;
        let resolved = texture(device, "hand layer", size, LAYER, 1, read);
        let shown = device.create_bind_group(&BindGroupDescriptor {
            label: Some("hand composite"),
            layout: &self.composite.get_bind_group_layout(0),
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(&resolved),
            }],
        });
        self.layer = Some(Layer {
            size,
            samples,
            depth,
            resolved,
            shown,
        });
    }
}

impl Kit {
    pub fn draw(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        d: Draw<'_>,
    ) {
        if let Some(direct) = &mut self.direct {
            direct.release();
        }
        let layered = self
            .layered
            .get_or_insert_with(|| Layered::new(device, self.window));
        layered.fit(device, d.size);
        let (Some((_, images)), Some(layer)) = (&self.images, &layered.layer) else {
            return;
        };
        queue.write_buffer(&self.uniform, 0, d.uniform);
        // 没有后处理时曝光恒为 1；单通道 8 位贴图清成 1 就是它。
        let exposure = d.exposure.map(|t| t.create_view(&Default::default()));
        if exposure.is_none() {
            encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("hand exposure"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    depth_slice: None,
                    view: &self.one,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::WHITE),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        let entry = |binding, resource| BindGroupEntry { binding, resource };
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("hand"),
            layout: &layered.models.layout,
            entries: &[
                entry(0, self.uniform.as_entire_binding()),
                entry(1, d.globals.as_entire_binding()),
                entry(2, d.day.as_entire_binding()),
                entry(
                    3,
                    BindingResource::TextureView(exposure.as_ref().unwrap_or(&self.one)),
                ),
                entry(4, BindingResource::TextureView(images)),
                entry(5, BindingResource::Sampler(&self.sampler)),
            ],
        });
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("hand"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    depth_slice: None,
                    view: &layer.samples,
                    resolve_target: Some(&layer.resolved),
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: crate::pipeline::depth_attachment(
                    &layer.depth,
                    StoreOp::Discard,
                ),
                ..Default::default()
            });
            pass.set_bind_group(0, &group, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_pipeline(&layered.models.opaque);
            pass.draw(0..d.count, 0..1);
            pass.set_pipeline(&layered.models.translucent);
            pass.draw(0..d.count, 0..1);
        }
        let (target, generated) = d.targets;
        for view in std::iter::once(target).chain(generated) {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("hand composite"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    depth_slice: None,
                    view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Load,
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&layered.composite);
            pass.set_bind_group(0, &layer.shown, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
