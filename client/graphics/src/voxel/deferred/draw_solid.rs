//! 从 `deferred` 拆出：`draw_solid`、`daylight`、`geometry_inputs` 等。

use super::*;

impl VoxelRenderer {
    /// 把不透明区块画进几何贴图。`clear` 为假时接着上一遍画；`models` 表示连动态模型一起画。
    pub(crate) fn draw_solid(
        &self,
        encoder: &mut CommandEncoder,
        depth: &TextureView,
        clear: bool,
        indirect: Option<&Buffer>,
        models: bool,
        timer: Option<&GpuTimer>,
    ) {
        let Some(mut pass) = self.begin_solid(encoder, depth, clear) else {
            return;
        };
        if let Some(t) = timer {
            t.open(&mut pass);
        }
        self.draw_opaque(&mut pass, indirect);
        if models {
            self.draw_models(&mut pass);
        }
        if let Some(t) = timer {
            t.close(&mut pass);
        }
    }

    /// 这一刻的光。只有最高档按大气计算，其余档没有。
    pub(crate) fn daylight(&self) -> Option<&Daylight> {
        self.heavens.daylight().filter(|_| self.caps().deferred)
    }

    /// 几何贴图画完后，给附加通道看的部分。
    pub(crate) fn geometry_inputs<'a>(
        &'a self,
        frame: crate::effect::FrameInputs,
        depth: &'a TextureView,
        grid: Option<&'a VoxelGrid>,
    ) -> Option<GeometryInputs<'a>> {
        let [albedo, shape, light, material] = self.geometry.as_ref()?.layers.each_ref();
        Some(GeometryInputs {
            frame,
            depth,
            albedo,
            shape,
            light,
            material,
            daylight: self.daylight()?,
            gi: self.gi_sampling(),
            grid,
            sky_mirror: &self.shadow.as_ref()?.clouds.mirror()?.whole,
        })
    }

    /// 清空 `color` 并给所有画了东西的像素打光。深度只读。
    /// `indirect` 是附加通道备好的间接受光贴图，`grid` 是给倒影步进的体素网格。
    pub(crate) fn draw_light(
        &self,
        device: &Device,
        (indirect, mut grid, timer): (
            Option<&TextureView>,
            Option<&mut VoxelGrid>,
            Option<&GpuTimer>,
        ),
        mut rays: crate::view::Rays,
        encoder: &mut CommandEncoder,
        color: &TextureView,
        depth: &TextureView,
    ) {
        // 同一提交里的主视图通道共用这次写入。平面倒影有独立镜头，始终不读主视图间接光。
        rays.planes[3] = f32::from(indirect.is_some());
        self.queue
            .write_buffer(&self.lens, 0, bytemuck::bytes_of(&rays));
        let (Some(geometry), Some(pipeline), Some(shadow)) =
            (&self.geometry, &self.active().light, &self.shadow)
        else {
            return;
        };
        let hit_stamp = self.reflection_history.hit_stamp();
        let test = self
            .diagnostic_light
            .as_ref()
            .filter(|test| test.format == color.texture().format());
        let hits = self
            .active()
            .light_hits
            .as_ref()
            .zip(geometry.hit_history.as_ref())
            .filter(|_| hit_stamp != 0 && test.is_none() && grid.is_some());
        let count_hits = hits.is_some_and(|(_, buffer)| {
            super::super::hit_history::begin(&self.queue, buffer, hit_stamp)
        });
        let ray = self
            .active()
            .light_rays
            .as_ref()
            .filter(|_| hits.is_none() && test.is_none())
            .and_then(|pending| {
                let lamps = shadow.lamps.as_ref()?;
                let heights = lamps.ray_heights?;
                let rays = grid.as_deref_mut()?.ray_lamps.as_mut()?;
                let [x, y, z, _] = self.globals_now.eye_time;
                let eye = glam::Vec3::new(x, y, z);
                if pending.cached() && !rays.worth_caching(eye, lamps.ray_lights) {
                    return None;
                }
                if !rays.eligible(eye, heights) {
                    return None;
                }
                let ready = pending.get_or_start(device)?;
                let layout = &ready.layout;
                rays.use_layout(&layout.group);
                if layout
                    .cube
                    .as_ref()
                    .is_some_and(|cube| !rays.prepare_cache(device, cube))
                {
                    return None;
                }
                let (group, submitted) = rays.group(device, encoder)?;
                let scene = group.clone();
                if let Some(t) = timer.filter(|_| submitted) {
                    t.mark(encoder, "lamp ray build");
                }
                let group = if let Some(layout) = &layout.cube {
                    let cache = rays.lamp_cache.as_mut()?;
                    let recorded = cache.update(
                        &self.queue,
                        encoder,
                        layout,
                        &scene,
                        lamps.ray_lights,
                        submitted,
                    );
                    if let Some(t) = timer.filter(|_| recorded) {
                        t.mark(encoder, "lamp ray cache");
                    }
                    cache.sample.clone()
                } else {
                    scene
                };
                Some((ready, group))
            });
        let fresh = self.read_geometry(device, indirect, grid.as_deref());
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("light"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: color,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let ordinary = test.map_or(pipeline, |test| &test.pipeline);
        pass.set_pipeline(if let Some((ready, _)) = &ray {
            &ready.pipeline
        } else {
            hits.map_or(ordinary, |(pipeline, _)| pipeline)
        });
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.set_bind_group(1, fresh.as_ref().unwrap_or(&geometry.group), &[]);
        if let Some(lamps) = &shadow.lamps {
            pass.set_bind_group(2, &lamps.group, &[]);
        }
        pass.set_bind_group(3, &shadow.group, &[]);
        if let Some((_, group)) = &ray {
            pass.set_bind_group(4, group, &[]);
        }
        pass.draw(0..3, 0..1);
        drop(pass);
        if let Some((_, buffer)) = hits.filter(|_| count_hits) {
            super::super::hit_history::count(device, encoder, buffer, hit_stamp);
        }
    }
}
