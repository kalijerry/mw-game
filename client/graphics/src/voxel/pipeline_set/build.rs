//! 编译整组管线。管线彼此独立，分到多个线程上一起编。
use super::*;
use std::thread::ScopedJoinHandle;

#[cfg(test)]
mod tests;

impl Layouts {
    /// 编译整组管线。着色器有错时返回原因，不影响正在用的那组。
    pub fn build(
        &self,
        device: &Device,
        pack: &ShaderPack,
        output: Output,
    ) -> Result<PipelineSet, String> {
        crate::guarded(device, || {
            let caps = pack.caps();
            let source = if caps.deferred {
                clear_pipelines::source(device, &pack.source, false).into()
            } else {
                pack.source.as_str().into()
            };
            let module = device.create_shader_module(ShaderModuleDescriptor {
                label: Some("voxel"),
                source: ShaderSource::Wgsl(source),
            });
            let shadowed = pack.tier.shadow_map().is_some();
            let world = if shadowed { &self.shadowed } else { &self.base };
            // 立体云的天空要读云图，它在第 3 组。
            let sky = if caps.cloud_sheet { world } else { &self.sky };
            // 最高档的天空、云和半透明方块有自己的入口，都写线性亮度。
            let (clear, heavens, clouds) = if caps.deferred {
                let clouds = ("lit_clouds_fs", &self.lighting);
                (["clear_vs", "clear_fs"], "heavens_fs", clouds)
            } else {
                (["vs", "translucent"], "sky_fs", ("clouds_fs", world))
            };
            let sheets = &[SHEET, PACE][..1 + usize::from(caps.deferred)];
            let depth_only = |entry, cut, buffers: &[VertexBufferLayout]| {
                let layout = if caps.deferred {
                    &self.cast
                } else {
                    &self.base
                };
                super::super::shadow::pipeline(device, &module, layout, (entry, cut), buffers)
            };
            // 灯影的三条管线只差顶点入口。
            let lamp_caster = |vs, buffers: &[VertexBufferLayout]| {
                let entry = (vs, Some("lamp_shadow_fs"));
                super::super::shadow::pipeline(device, &module, &self.lamps.cast, entry, buffers)
            };
            let has = |entry: &str| pack.source.contains(&format!("fn {entry}("));
            let mesh: &[_] = &[VERTICES];
            let posed: &[_] = &[VERTICES, INSTANCES];
            let herd: &[_] = &[VERTICES, JOINTS, CREATURES];
            let constants = color_constants(caps, output.format);
            let make = |label, layout, (vs, fs), buffers: &[VertexBufferLayout], blend: bool| {
                let sky = buffers.is_empty();
                device.create_render_pipeline(&RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(layout),
                    vertex: VertexState {
                        module: &module,
                        entry_point: Some(vs),
                        buffers,
                        compilation_options: Default::default(),
                    },
                    primitive: PrimitiveState {
                        cull_mode: (!blend && !sky).then_some(Face::Back),
                        ..Default::default()
                    },
                    depth_stencil: Some(DepthStencilState {
                        format: DEPTH,
                        depth_write_enabled: Some(!blend && !sky),
                        // The sky sits at depth 1, so this keeps it behind
                        // everything already drawn.
                        depth_compare: Some(CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: MultisampleState {
                        count: output.samples,
                        ..Default::default()
                    },
                    fragment: Some(FragmentState {
                        module: &module,
                        entry_point: Some(fs),
                        targets: &[Some(ColorTargetState {
                            format: output.format,
                            blend: blend.then_some(BlendState::ALPHA_BLENDING),
                            write_mask: ColorWrites::ALL,
                        })],
                        compilation_options: PipelineCompilationOptions {
                            constants,
                            ..Default::default()
                        },
                    }),
                    cache: None,
                    multiview_mask: None,
                })
            };
            let layers = |entry, buffers| {
                deferred::solid_pipeline(device, &module, &self.solid, entry, buffers)
            };
            let solid = |vs, buffers| layers((vs, "solid_fs"), buffers);
            // 每条管线各占一个线程编译。错误作用域按线程算，所以每个线程自己拦。
            std::thread::scope(|threads| {
                macro_rules! job {
                    ($make:expr) => {
                        threads.spawn(|| crate::guarded(device, || $make))
                    };
                }
                let opaque = job!(if caps.deferred {
                    solid("solid_vs", mesh)
                } else {
                    make("voxel opaque", world, ("vs", "opaque"), mesh, false)
                });
                let light = caps
                    .deferred
                    .then(|| job!(deferred::light_pipeline(device, &module, &self.lit, output)));
                let light_rays = self
                    .light_rays
                    .as_ref()
                    .filter(|_| caps.deferred && pack.is_builtin())
                    .map(|layout| job!(layout.pipeline(device, pack, output)));
                let light_hits =
                    (pack.is_builtin() && pack.tier.top_class() && self.hit_fallback.is_some())
                        .then(|| {
                            job!(super::super::hit_history::pipeline(
                                device, pack, &self.lit, output
                            ))
                        });
                let parts = if caps.deferred {
                    Some(job!(solid("part_solid_vs", posed)))
                } else {
                    has("part_vs").then(|| {
                        job!(make(
                            "voxel parts",
                            world,
                            ("part_vs", "opaque"),
                            posed,
                            false
                        ))
                    })
                };
                let creatures = pack.is_builtin().then(|| {
                    job!(if caps.deferred {
                        solid("creature_solid_vs", herd)
                    } else {
                        make(
                            "voxel creatures",
                            world,
                            ("creature_vs", "opaque"),
                            herd,
                            false,
                        )
                    })
                });
                let translucent = job!(make(
                    "voxel translucent",
                    if caps.lite { &self.wading } else { world },
                    (clear[0], clear[1]),
                    mesh,
                    true
                ));
                let water = caps.deferred.then(|| {
                    job!({
                        water_pipelines::pipelines(
                            device,
                            &module,
                            [&self.solid, &self.wet],
                            output,
                        )
                    })
                });
                let clear = caps.deferred.then(|| {
                    job!(clear_pipelines::pipelines(
                        device,
                        &module,
                        &self.thick,
                        output
                    ))
                });
                let sky = job!(make("voxel sky", sky, ("sky_vs", heavens), &[], false));
                let clouds = caps
                    .cloud_sheet
                    .then(|| job!(cloud_pipeline(device, &module, clouds.1, clouds.0, sheets)));
                let shade = caps
                    .deferred
                    .then(|| job!(cloud_pipeline(device, &module, world, "shade_fs", &[SHADE])));
                let mirror = caps.deferred.then(|| {
                    job!(cloud_pipeline(
                        device,
                        &module,
                        world,
                        "mirror_fs",
                        &[MIRROR]
                    ))
                });
                let air = caps.deferred.then(|| {
                    job!(self
                        .air
                        .pipelines(device, &module, &self.lighting, &self.lit, output))
                });
                let shadow = shadowed.then(|| {
                    job!(match caps.deferred {
                        true => depth_only("block_shadow_vs", Some("leafy_shadow_fs"), mesh),
                        false => depth_only("shadow_vs", None, mesh),
                    })
                });
                let model_shadow = caps
                    .deferred
                    .then(|| job!(depth_only("model_shadow_vs", Some("leafy_shadow_fs"), mesh)));
                let part_shadow = (shadowed && has("part_shadow_vs"))
                    .then(|| job!(depth_only("part_shadow_vs", None, posed)));
                let creature_shadow = (pack.is_builtin() && has("creature_shadow_vs")).then(|| {
                    job!(depth_only(
                        "creature_shadow_vs",
                        caps.deferred.then_some("leafy_shadow_fs"),
                        herd
                    ))
                });
                let far_shadow = caps
                    .far_shadow
                    .then(|| job!(depth_only("far_shadow_vs", None, mesh)));
                let frames = if caps.deferred {
                    Some(job!(layers(("solid_vs", "frame_fs"), mesh)))
                } else {
                    has("rims")
                        .then(|| job!(make("voxel rims", world, ("vs", "rims"), mesh, false)))
                };
                let frame_shadow = caps
                    .deferred
                    .then(|| job!(depth_only("frame_shadow_vs", Some("frame_shadow_fs"), mesh)));
                let stained = caps.deferred.then(|| {
                    job!(super::super::stained::pipeline(
                        device,
                        &module,
                        &self.stained.pipeline
                    ))
                });
                let lamp_shadow = caps
                    .deferred
                    .then(|| job!(lamp_caster("lamp_shadow_vs", mesh)));
                let lamp_creatures = caps
                    .deferred
                    .then(|| job!(lamp_caster("lamp_creature_vs", herd)));
                let lamp_parts = caps
                    .deferred
                    .then(|| job!(lamp_caster("lamp_part_vs", posed)));
                Ok::<_, String>(PipelineSet {
                    opaque: wait(opaque)?,
                    light: light.map(wait).transpose()?,
                    light_rays: light_rays.and_then(|job| {
                        wait(job)
                            .and_then(std::convert::identity)
                            .map_err(|error| {
                                eprintln!("硬件灯光查询管线不可用，沿用体素步进（{error}）");
                            })
                            .ok()
                    }),
                    light_hits: light_hits.and_then(|job| match wait(job) {
                        Ok(pipeline) => Some(pipeline),
                        Err(error) => {
                            eprintln!("反射命中复用管线不可用：{error}");
                            None
                        }
                    }),
                    parts: parts.map(wait).transpose()?,
                    creatures: creatures.map(wait).transpose()?,
                    translucent: wait(translucent)?,
                    water: water.map(wait).transpose()?,
                    clear: clear.map(wait).transpose()?,
                    sky: wait(sky)?,
                    clouds: clouds.map(wait).transpose()?,
                    shade: shade.map(wait).transpose()?,
                    mirror: mirror.map(wait).transpose()?,
                    air: air.map(wait).transpose()?,
                    shadow: shadow.map(wait).transpose()?,
                    model_shadow: model_shadow.map(wait).transpose()?,
                    part_shadow: part_shadow.map(wait).transpose()?,
                    creature_shadow: creature_shadow.map(wait).transpose()?,
                    far_shadow: far_shadow.map(wait).transpose()?,
                    frames: frames.map(wait).transpose()?,
                    frame_shadow: frame_shadow.map(wait).transpose()?,
                    stained: stained.map(wait).transpose()?,
                    lamp_shadow: lamp_shadow.map(wait).transpose()?,
                    lamp_creatures: lamp_creatures.map(wait).transpose()?,
                    lamp_parts: lamp_parts.map(wait).transpose()?,
                })
            })
        })?
    }
}

/// 收一个编译线程的结果；它崩了就照原样崩。
fn wait<T>(job: ScopedJoinHandle<'_, Result<T, String>>) -> Result<T, String> {
    job.join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}
