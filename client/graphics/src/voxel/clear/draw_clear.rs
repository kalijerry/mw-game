//! 从 `clear` 拆出：`draw_clear`、`settle_clear`、`begin`。

use super::*;

pub(super) fn begin<'e>(
    encoder: &'e mut CommandEncoder,
    view: &TextureView,
    load: LoadOp<Color>,
    depth: &TextureView,
    write: bool,
    queries: Option<&QuerySet>,
) -> RenderPass<'e> {
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("clear"),
        color_attachments: &[Some(RenderPassColorAttachment {
            depth_slice: None,
            view,
            resolve_target: None,
            ops: Operations {
                load,
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: write.then_some(Operations {
                load: LoadOp::Load,
                store: StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        occlusion_query_set: queries,
        ..Default::default()
    })
}

impl VoxelRenderer {
    /// 画水后面或水前面的冰和玻璃。
    pub(in super::super) fn draw_clear(
        &self,
        encoder: &mut CommandEncoder,
        [color, depth]: [&Texture; 2],
        side: Side,
        timer: Option<&GpuTimer>,
    ) {
        let Some((clear, p, sheets)) = self.thick() else {
            return;
        };
        let beyond = matches!(side, Side::BehindWater);
        // 冰和玻璃都在水前面时，水后面这一遍一个像素也画不出来，不必备底图。照样画，露出来马上看得见，
        // 头两三帧的底图是上一帧的。远海的记号写在底图里，有远海时照常复制。
        let idle = beyond && clear.beyond_hidden;
        // 玻璃仍读原图和深度，只有冰的折射需要缩小的各级。
        let copy_behind = |encoder: &mut CommandEncoder| {
            if idle && self.water.far.is_none() {
                return;
            }
            clear.behind.copy(encoder, color, depth);
            if sheets.ice && !idle {
                clear.soften.run(encoder, &clear.steps);
            }
        };
        copy_behind(encoder);
        let [color, depth] = [color, depth].map(|t| t.create_view(&Default::default()));
        if beyond {
            let far = Color {
                r: NOTHING,
                g: NOTHING,
                ..Color::BLACK
            };
            let load = LoadOp::Clear(far);
            let marks = clear.marks.create_view(&TextureViewDescriptor {
                mip_level_count: Some(1),
                ..Default::default()
            });
            let mut pass = begin(encoder, &marks, load, &depth, false, None);
            self.draw_thick(&mut pass, &p.marks, clear, 0);
        }
        if !idle {
            clear.nearest.run(encoder, &clear.nearest_steps);
        }
        // 能按颜色留光时两遍在同一个通道里画完，才能用一次遮挡查询数清楚。
        let probe = clear.beyond.set().filter(|_| beyond && p.dual);
        // 一块冰后面还有一块时，后面的先画。不能按颜色留光时，最近的那块要读到后面那块，再复制一次。
        let drawn = &p.drawn[side as usize];
        for (k, pipelines) in drawn.chunks(if p.dual { 2 } else { 1 }).enumerate() {
            if k > 0 {
                copy_behind(encoder);
            }
            let mut pass = begin(encoder, &color, LoadOp::Load, &depth, false, probe);
            if let Some(t) = timer {
                t.open(&mut pass);
            }
            let draw = |pass: &mut RenderPass<'_>| {
                for pipeline in pipelines {
                    self.draw_thick(pass, pipeline, clear, 1);
                }
            };
            if probe.is_some() {
                clear.beyond.around(&mut pass, draw);
            } else {
                draw(&mut pass);
            }
            if let Some(t) = timer {
                t.close(&mut pass);
            }
        }
        if probe.is_some() {
            clear.beyond.resolve(encoder);
        }
        if let Some(t) = timer {
            t.mark(encoder, "glass");
        }
    }

    /// 冰的表面写进深度和受光的那一层，雾、景深和运动信息才按冰算，不按冰后面的东西算。
    /// 镜头在水里时水下的通道靠深度认水面，不能改。
    pub(in super::super) fn settle_clear(&self, encoder: &mut CommandEncoder, depth: &Texture) {
        let light = self.geometry.as_ref().map(|g| &g.layers[pipelines::LIGHT]);
        let Some(((clear, p, sheets), light)) = self.thick().zip(light) else {
            return;
        };
        if !sheets.ice || self.is_sunk() {
            return;
        }
        let depth = depth.create_view(&Default::default());
        let mut pass = begin(encoder, light, LoadOp::Load, &depth, true, None);
        self.draw_thick(&mut pass, &p.settle, clear, 1);
    }
}
