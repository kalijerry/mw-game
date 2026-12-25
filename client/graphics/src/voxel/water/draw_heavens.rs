//! 从 `water` 拆出：`draw_heavens`、`draw_water`。

use super::*;

impl VoxelRenderer {
    /// 天空，画在水面之前。
    pub(crate) fn draw_heavens(&self, pass: &mut RenderPass<'_>, timer: Option<&GpuTimer>) {
        if let Some(t) = timer {
            t.open(pass);
        }
        self.draw_sky(pass);
        if let Some(t) = timer {
            t.mark_pass(pass, "sky");
        }
        self.draw_surface_overlays(pass);
    }

    /// 水面和它前后的冰与玻璃、能量光束和雨。`color`、`depth` 是场景的颜色和深度。
    pub(crate) fn draw_water(
        &self,
        encoder: &mut CommandEncoder,
        [color, depth]: [&Texture; 2],
        timer: Option<&GpuTimer>,
    ) {
        let [color_view, depth_view] = [color, depth].map(|t| t.create_view(&Default::default()));
        let light = self.geometry.as_ref().map(|g| &g.layers[pipelines::LIGHT]);
        let wet = self.wet();
        let queries = wet.and_then(|(water, _)| water.probe.set());
        let begin =
            |encoder: &mut CommandEncoder, write: bool, draw: &dyn Fn(&mut RenderPass<'_>)| {
                let views = [Some(&color_view), light.filter(|_| write)];
                let attachments = views.map(|view| {
                    view.map(|view| RenderPassColorAttachment {
                        depth_slice: None,
                        view,
                        resolve_target: None,
                        ops: Operations {
                            load: LoadOp::Load,
                            store: StoreOp::Store,
                        },
                    })
                });
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("water"),
                    color_attachments: if write {
                        &attachments
                    } else {
                        &attachments[..1]
                    },
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                        view: &depth_view,
                        depth_ops: write.then_some(Operations {
                            load: LoadOp::Load,
                            store: StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    occlusion_query_set: queries.filter(|_| write),
                    ..Default::default()
                });
                if let Some(t) = timer {
                    t.open(&mut pass);
                }
                draw(&mut pass);
                if let Some(t) = timer {
                    t.close(&mut pass);
                }
            };
        self.draw_clear(encoder, [color, depth], Side::BehindWater, timer);
        if let Some((water, p)) = wet {
            if water.occluded {
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("water probe"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                        view: &depth_view,
                        depth_ops: Some(Operations {
                            load: LoadOp::Load,
                            store: StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    occlusion_query_set: queries,
                    ..Default::default()
                });
                if let Some(t) = timer {
                    t.open(&mut pass);
                }
                water.probe.around(&mut pass, |pass| {
                    self.draw_surface(pass, &p.probe, water);
                });
                if let Some(t) = timer {
                    t.close(&mut pass);
                }
            } else {
                water.behind.copy(encoder, color, depth);
                begin(encoder, true, &|pass| {
                    water.probe.around(pass, |pass| {
                        self.draw_surface(pass, &p.surface, water);
                    });
                    self.draw_far_sea(pass, &p.far, water);
                });
            }
            water.probe.resolve(encoder);
            if let Some(t) = timer {
                t.mark(encoder, "water");
            }
        }
        if self.sheets().wet || self.water.far.is_some() {
            self.draw_clear(encoder, [color, depth], Side::BeforeWater, timer);
        }
        begin(encoder, false, &|pass| {
            self.draw_plumes(pass);
            self.draw_energy(pass);
            self.draw_rain(pass);
        });
        // 光束、水汽和雨要按冰后面的深度画，冰的深度最后才写。
        self.settle_clear(encoder, depth);
        if let Some(t) = timer {
            t.mark(encoder, "translucent");
        }
    }
}
