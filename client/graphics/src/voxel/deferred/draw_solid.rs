//! 从 `deferred` 拆出：`draw_solid`、`daylight`、`geometry_inputs` 等。

use super::*;

impl VoxelRenderer {
    pub(crate) fn diagnostic_pipeline(&self, format: TextureFormat) -> Option<&RenderPipeline> {
        self.diagnostic_light
            .as_ref()
            .filter(|test| test.format == format)
            .map(|test| &test.pipeline)
    }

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
            grid,
            sky_mirror: &self.shadow.as_ref()?.clouds.mirror()?.whole,
        })
    }

    /// 清空 `color` 并给所有画了东西的像素打光。深度只读。
    /// `indirect` 是附加通道备好的间接受光贴图，`grid` 是给倒影步进的体素网格。
    pub(crate) fn draw_light(
        &self,
        device: &Device,
        (indirect, grid): (Option<&TextureView>, Option<&VoxelGrid>),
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
        let test = self.diagnostic_pipeline(color.texture().format());
        let path = self
            .active()
            .paths
            .as_ref()
            .zip(self.path_frames.views())
            .filter(|_| test.is_none());
        let fresh = if let Some((paths, (before, _))) = path {
            let traced = grid.map(|g| self.surfaces.traced(g, self.movers.buffer()));
            Some(geometry_group::group(
                device,
                &paths.geometry,
                &geometry.views,
                indirect,
                traced.as_ref(),
                geometry.reflection_depth_view(&self.layouts),
                Some(before),
            ))
        } else {
            self.read_geometry(device, indirect, grid)
        };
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
        let mut attachments = [target(color), None, None];
        if let Some((_, (_, current))) = path {
            attachments[1] = target(&current[0]);
            attachments[2] = target(&current[1]);
        }
        let count = if path.is_some() { 3 } else { 1 };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("light"),
            color_attachments: &attachments[..count],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let pipeline = path
            .map(|(paths, _)| &paths.pipeline)
            .or(test)
            .unwrap_or(pipeline);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.set_bind_group(1, fresh.as_ref().unwrap_or(&geometry.group), &[]);
        if let Some(lamps) = &shadow.lamps {
            pass.set_bind_group(2, &lamps.group, &[]);
        }
        pass.set_bind_group(3, &shadow.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
