//! 从 `post` 拆出：`draw`、`fit`、`group` 等。

use super::*;

/// 各级光晕的尺寸，从大到小逐级减半，最后 [`LEVELS`] 级只由窗口的宽高比决定。
/// 窗口更高时前面多垫几级：一步最多缩到四分之一，细小的亮点才不会漏采而闪烁。
pub(super) fn level_sizes([width, height]: [u32; 2]) -> Vec<[u32; 2]> {
    let wide = GLOW_HEIGHT as f32 * width as f32 / height.max(1) as f32;
    let base = [(wide.round() as u32).clamp(1, WIDEST), GLOW_HEIGHT];
    let mut lead = 0;
    while (GLOW_HEIGHT << lead) * 4 < height {
        lead += 1;
    }
    let before = (1..=lead)
        .rev()
        .map(|k| base.map(|v| (v << k).min(2 * WIDEST)));
    let after = (0..LEVELS).map(|k| base.map(|v| (v >> k).max(1)));
    before.chain(after).collect()
}

impl Post {
    /// 测光后直接合成，没有叠加光。
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        (from, to): (&TextureView, &TextureView),
        size: [u32; 2],
        look: Look,
        delta_ms: f32,
    ) {
        self.meter(device, queue, encoder, from, size, look, delta_ms);
        self.compose(device, encoder, (from, to), None);
    }

    /// 缩出光晕各级并测光。`size` 是窗口尺寸。只读场景颜色，在任何叠加光之前。
    #[allow(clippy::too_many_arguments)]
    pub fn meter(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        from: &TextureView,
        size: [u32; 2],
        look: Look,
        delta_ms: f32,
    ) {
        self.fit(device, size);
        let adapt = if self.adapted {
            1. - (-ADAPT_PER_SECOND * delta_ms.max(0.) / 1000.).exp()
        } else {
            1.
        };
        let flag = |on: bool| f32::from(u8::from(on));
        let cam = look.camera.clamped();
        let ev_comp = look.exposure.clamp(-8., 8.);
        let filter_stops = cam.filter_stops();
        let manual_fixed = cam.mode == crate::camera_opt::ExposureMode::Manual && !cam.auto_iso;
        let gain = if cam.mode == crate::camera_opt::ExposureMode::Auto {
            (ev_comp - filter_stops).exp2()
        } else if manual_fixed {
            (-filter_stops).exp2()
        } else {
            1.
        };
        let values = [
            look.bloom.max(0.),
            adapt,
            flag(look.metering),
            flag(look.film),
            gain,
            look.vignette.clamp(0., 1.),
            cam.mode.as_f32(),
            cam.meter_flags(),
            cam.aperture,
            cam.shutter,
            cam.iso,
            cam.auto_iso_max,
            cam.min_shutter,
            ev_comp,
            filter_stops,
            0.,
        ];
        self.last_look = look;
        self.last_gain = gain;
        queue.write_buffer(&self.look, 0, bytemuck::cast_slice(&values));
        let Some(glow) = &self.glow else { return };
        let views = &glow.views;
        let clear = LoadOp::Clear(Color::BLACK);
        let blank = &self.blank;
        let mut run = |pipeline, image, to, load| {
            let group = self.group(device, image, blank, blank, blank);
            fill(encoder, pipeline, &group, to, load);
        };
        run(&self.first, from, &views[0], clear);
        for k in 1..views.len() {
            run(&self.down, &views[k - 1], &views[k], clear);
        }
        let measure = !(look.locked && self.measured);
        if measure {
            let load = if self.adapted { LoadOp::Load } else { clear };
            let last = &views[views.len() - 1];
            run(&self.meter, last, &self.exposure_view, load);
        }
        if look.bloom > 0. || self.extra_glow {
            for k in (glow.lead + 1..views.len()).rev() {
                run(&self.up, &views[k], &views[k - 1], LoadOp::Load);
            }
        }
        self.measured |= measure;
        self.adapted = true;
    }

    /// 合成到窗口。须先在同一帧调过 [`Self::meter`]。`light` 是色调映射前叠加的线性光。
    pub fn compose(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        (from, to): (&TextureView, &TextureView),
        light: Option<&TextureView>,
    ) {
        let Some(glow) = &self.glow else { return };
        let group = self.group(
            device,
            from,
            &glow.views[glow.lead],
            &self.exposure_view,
            light.unwrap_or(&self.blank),
        );
        let clear = LoadOp::Clear(Color::BLACK);
        fill(encoder, &self.finish, &group, to, clear);
    }

    /// 统一执行最终合成（中性时直通 `post.wgsl`，否则按需走 `LookPass`）以及可选光学畸变通道。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish_frame(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        (color, target): (&TextureView, &TextureView),
        size: [u32; 2],
        light: Option<&TextureView>,
        look_ext: &look::LookSettings,
        optical: &crate::optics::OpticalLens,
        fovy: f32,
    ) {
        if look_ext.is_neutral() {
            self.look_pass = None;
            self.lut_dirty = self.saved_lut.is_some();
        } else {
            if self.look_pass.is_none() {
                self.look_pass = Some(look::LookPass::new(device, queue, self.window));
                self.lut_dirty = self.saved_lut.is_some();
            }
            if self.lut_dirty {
                if let Some(pass) = self.look_pass.as_mut() {
                    pass.set_lut(device, queue, self.saved_lut.as_ref());
                }
                self.lut_dirty = false;
            }
        }
        let mut draw_into =
            |post: &mut Self, to: &TextureView| match (&mut post.look_pass, &post.glow) {
                (Some(pass), Some(glow)) => pass.draw(
                    device,
                    queue,
                    encoder,
                    (
                        color,
                        &glow.views[glow.lead],
                        &post.exposure_view,
                        light.unwrap_or(&post.blank),
                    ),
                    to,
                    (
                        post.last_look.bloom,
                        post.last_look.film,
                        post.last_gain,
                        post.last_look.vignette,
                    ),
                    look_ext,
                ),
                _ => post.compose(device, encoder, (color, to), light),
            };
        if optical.warp_active() {
            if self.warp.is_none() {
                self.warp = Some(warp::Warp::new(device, self.window));
            }
            let staged = self.warp.as_mut().and_then(|w| {
                w.fit(device, size);
                w.staged_view().cloned()
            });
            if let Some(staged) = staged {
                draw_into(self, &staged);
                if let Some(w) = self.warp.as_mut() {
                    w.draw(
                        device,
                        queue,
                        encoder,
                        target,
                        size,
                        fovy,
                        [0., 0.],
                        false,
                        optical,
                    );
                }
                return;
            }
        } else {
            self.warp = None;
        }
        draw_into(self, target);
    }

    /// 1×1 曝光倍率的视图。
    pub fn exposure_view(&self) -> &TextureView {
        &self.exposure_view
    }

    pub(super) fn fit(&mut self, device: &Device, size: [u32; 2]) {
        if self.glow.as_ref().is_some_and(|g| g.size == size) {
            return;
        }
        let output = Output {
            format: WIDE,
            samples: 1,
        };
        let sizes = level_sizes(size);
        let lead = sizes.len() - LEVELS;
        let views = sizes
            .into_iter()
            .map(|s| {
                targets::texture(device, "glow", s, output, TextureUsages::TEXTURE_BINDING)
                    .create_view(&Default::default())
            })
            .collect();
        self.glow = Some(Glow { size, views, lead });
    }

    pub(super) fn group(
        &self,
        device: &Device,
        image: &TextureView,
        glow: &TextureView,
        exposure: &TextureView,
        light: &TextureView,
    ) -> BindGroup {
        let entry = |binding, resource| BindGroupEntry { binding, resource };
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("post"),
            layout: &self.layout,
            entries: &[
                entry(0, BindingResource::TextureView(image)),
                entry(1, BindingResource::Sampler(&self.sampler)),
                entry(2, self.look.as_entire_binding()),
                entry(3, BindingResource::TextureView(glow)),
                entry(4, BindingResource::TextureView(exposure)),
                entry(5, BindingResource::TextureView(light)),
            ],
        })
    }
}
