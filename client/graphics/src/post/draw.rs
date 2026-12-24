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
    /// 处理线性颜色的 `from`，写到窗口贴图 `to`。`size` 是 `to` 的尺寸。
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
        self.fit(device, size);
        let adapt = if self.adapted {
            1. - (-ADAPT_PER_SECOND * delta_ms.max(0.) / 1000.).exp()
        } else {
            1.
        };
        let flag = |on: bool| f32::from(u8::from(on));
        let values = [
            look.bloom.max(0.),
            adapt,
            flag(look.metering),
            flag(look.film),
        ];
        queue.write_buffer(&self.look, 0, bytemuck::cast_slice(&values));
        let Some(glow) = &self.glow else { return };
        let views = &glow.views;
        let clear = LoadOp::Clear(Color::BLACK);
        let blank = &self.blank;
        let mut run = |pipeline, image, extra: (&TextureView, &TextureView), to, load| {
            let group = self.group(device, image, extra.0, extra.1);
            fill(encoder, pipeline, &group, to, load);
        };
        run(&self.first, from, (blank, blank), &views[0], clear);
        for k in 1..views.len() {
            run(&self.down, &views[k - 1], (blank, blank), &views[k], clear);
        }
        let load = if self.adapted { LoadOp::Load } else { clear };
        let last = &views[views.len() - 1];
        run(&self.meter, last, (blank, blank), &self.exposure_view, load);
        if look.bloom > 0. {
            for k in (glow.lead + 1..views.len()).rev() {
                run(
                    &self.up,
                    &views[k],
                    (blank, blank),
                    &views[k - 1],
                    LoadOp::Load,
                );
            }
        }
        run(
            &self.finish,
            from,
            (&views[glow.lead], &self.exposure_view),
            to,
            clear,
        );
        self.adapted = true;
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
            ],
        })
    }
}
