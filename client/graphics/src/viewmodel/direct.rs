//! 单采样手部直接写到场景上。深度只在这次绘制里有效，手持物和手臂能彼此遮挡。
use super::model_pipe::{model_pair, ModelPipelines};
use super::pipelines::{texture, Draw, Kit};
use wgpu::*;

pub(super) struct Direct {
    models: ModelPipelines,
    depth: Option<TextureView>,
    bound: Option<(Buffer, TextureView, BindGroup)>,
}

impl Direct {
    /// 切回多重采样时释放窗口大小的贴图和旧场景引用，保留管线。
    pub(super) fn release(&mut self) {
        self.depth = None;
        self.bound = None;
    }
}

impl Kit {
    pub(super) fn draw_direct(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        d: Draw<'_>,
        target: &TextureView,
    ) {
        let Some((_, images)) = &self.images else {
            return;
        };
        if let Some(layered) = &mut self.layered {
            layered.layer = None;
        }
        let direct = self.direct.get_or_insert_with(|| Direct {
            models: model_pair(device, self.window, 1),
            depth: None,
            bound: None,
        });
        let size = |v: &TextureView| [v.texture().width(), v.texture().height()];
        if direct.depth.as_ref().is_some_and(|v| size(v) != d.size) {
            direct.depth = None;
        }
        let depth = direct.depth.get_or_insert_with(|| {
            texture(
                device,
                "hand depth",
                d.size,
                TextureFormat::Depth32Float,
                1,
                TextureUsages::RENDER_ATTACHMENT,
            )
        });

        // 换世界或手持物时绑定会变。顶点和姿势逐帧更新，和绑定组的寿命无关。
        queue.write_buffer(&self.uniform, 0, d.uniform);
        if direct
            .bound
            .as_ref()
            .is_some_and(|(globals, tiles, _)| globals != d.globals || tiles != images)
        {
            direct.bound = None;
        }
        let (_, _, group) = direct.bound.get_or_insert_with(|| {
            let entry = |binding, resource| BindGroupEntry { binding, resource };
            let group = device.create_bind_group(&BindGroupDescriptor {
                label: Some("hand direct"),
                layout: &direct.models.layout,
                entries: &[
                    entry(0, self.uniform.as_entire_binding()),
                    entry(1, d.globals.as_entire_binding()),
                    entry(4, BindingResource::TextureView(images)),
                    entry(5, BindingResource::Sampler(&self.sampler)),
                ],
            });
            (d.globals.clone(), images.clone(), group)
        });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("hand direct"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: target,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: crate::pipeline::depth_attachment(depth, StoreOp::Discard),
            ..Default::default()
        });
        pass.set_bind_group(0, &*group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_pipeline(&direct.models.opaque);
        pass.draw(0..d.count, 0..1);
        pass.set_pipeline(&direct.models.translucent);
        pass.draw(0..d.count, 0..1);
    }
}
