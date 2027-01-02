//! 从 `lib` 拆出：`group`、`scene_effect_horizon`。

use super::*;

impl SceneEffect for Horizon {
    fn terrain_batch(&mut self, frame: &FrameInputs, chunks: &mut dyn Iterator<Item = [i64; 3]>) {
        self.coverage.reset(frame, chunks);
    }

    fn light(
        &mut self,
        device: &Device,
        queue: &Queue,
        _encoder: &mut CommandEncoder,
        geometry: &GeometryInputs<'_>,
    ) {
        let day = geometry.daylight;
        let side = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
            .into_iter()
            .map(|n| day.sky_on(n))
            .sum::<Vec3>()
            / 4.;
        let main = day.main_on_average();
        let light = [day.main.dir, main, day.sky_on(Vec3::Y), side];
        self.ready = self.bind(device, queue, &geometry.frame, Target::Scene, light);
    }

    fn far_sea(&self) -> Option<FarSea> {
        let inbox = self.feed.borrow();
        if inbox.hidden {
            return None;
        }
        // 刚送来、这一帧才上传的也算。
        let area = inbox.field.as_ref().map_or(self.textures.wet, |f| f.wet);
        let height = inbox.sea;
        (area > 0.).then_some(FarSea { height, area })
    }

    fn draw(&self, pass: &mut RenderPass<'_>) {
        if let (Some(p), Some(group)) = (&self.pipeline, &self.ready) {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn mirror(&mut self, device: &Device, queue: &Queue, views: &[MirrorView]) -> bool {
        self.mirror_all(device, queue, views)
    }

    fn draw_mirrored(&self, pass: &mut RenderPass<'_>, index: usize) {
        if let Some((p, group)) = self.pipeline.as_ref().zip(self.mirrors.group(index)) {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn record(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        scene: &SceneInputs<'_>,
    ) {
        if self.ready.take().is_some() {
            return;
        }
        let light = [scene.sun, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO];
        let target = Target::Over(scene.depth);
        let Some(group) = self.bind(device, queue, &scene.frame, target, light) else {
            return;
        };
        let Some(p) = &self.pipeline else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("horizon"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: scene.color,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&p.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl Horizon {
    pub(super) fn group(
        &self,
        device: &Device,
        p: &Pipeline,
        frame: &Buffer,
        target: Target<'_>,
    ) -> BindGroup {
        let entry = |binding, resource| BindGroupEntry { binding, resource };
        let height = BindingResource::TextureView(&self.textures.height_view);
        let color = BindingResource::TextureView(&self.textures.color_view);
        let mut entries = vec![
            entry(0, frame.as_entire_binding()),
            entry(2, height),
            entry(3, color),
            entry(4, BindingResource::TextureView(&self.textures.bed_view)),
            entry(6, BindingResource::TextureView(&self.textures.ground_view)),
            entry(7, BindingResource::TextureView(&self.textures.tree_view)),
            entry(8, BindingResource::TextureView(&self.atlas.view)),
            entry(9, BindingResource::Sampler(&self.atlas.linear)),
            entry(10, BindingResource::TextureView(&self.pages.view)),
            entry(11, self.pages.links.as_entire_binding()),
            entry(12, self.coverage.buffer.as_entire_binding()),
            entry(13, BindingResource::TextureView(&self.textures.tiles_view)),
            entry(14, BindingResource::Sampler(&self.textures.trilinear)),
            entry(
                15,
                BindingResource::TextureView(&self.textures.surface_view),
            ),
        ];
        match target {
            Target::Over(depth) => entries.push(entry(1, BindingResource::TextureView(depth))),
            Target::Scene => {
                let waters = BindingResource::TextureView(&self.textures.water_view);
                entries.push(entry(5, waters));
            }
        }
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("horizon"),
            layout: &p.pipeline.get_bind_group_layout(0),
            entries: &entries,
        })
    }
}
