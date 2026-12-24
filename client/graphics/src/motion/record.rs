//! 从 `motion` 拆出：`record`、`loaded_image`。

use super::*;

/// 按像素读、不采样的贴图。
pub(super) fn loaded_image(binding: u32) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: false },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

impl Motion {
    /// 记录整个通道。在主通道写完深度之后调用。
    pub fn record(
        &self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        (depth, images): (&TextureView, &TemporalImages),
        step: &Reprojection,
        scene: &Movers<'_>,
    ) {
        let clouds = scene.voxels.and_then(|v| v.cloud_pace());
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(step));
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("motion"),
            layout: &self.layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: self.globals.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(depth),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(clouds.unwrap_or(&self.no_clouds)),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::TextureView(
                        scene.mirrors.unwrap_or(&self.no_clouds),
                    ),
                },
            ],
        });
        let target = |view| {
            Some(RenderPassColorAttachment {
                depth_slice: None,
                view,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: StoreOp::Store,
                },
            })
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("motion"),
            color_attachments: &[target(&images.motion.view), target(&images.reactive.view)],
            // 深度既要比较又要读取，所以只读挂载。
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &group, &[]);
        pass.set_pipeline(&self.still);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.cubes);
        pass.set_vertex_buffer(0, scene.mesh.slice(..));
        scene.cubes.draw_moved(&mut pass);
        if let Some(v) = scene.voxels {
            pass.set_pipeline(&self.models);
            v.draw_moved_models(&mut pass);
            pass.set_pipeline(&self.spaces);
            v.draw_moved_spaces(&mut pass);
            pass.set_pipeline(&self.parts);
            v.draw_moved_parts(&mut pass);
            pass.set_pipeline(&self.creatures);
            v.draw_moved_creatures(&mut pass);
            pass.set_pipeline(&self.plants);
            v.draw_opaque_shapes(&mut pass);
            pass.set_pipeline(&self.sheets);
            v.draw_translucent_shapes(&mut pass);
            v.draw_rain_mask(&mut pass);
            v.draw_particles_mask(&mut pass);
        }
    }
}
