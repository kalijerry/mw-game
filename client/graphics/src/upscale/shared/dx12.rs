//! Windows 通用超分。与 Vulkan 使用同一份着色器和调度参数。
//! 上游只提供 SPIR-V 直通入口，这里按本游戏使用的固定变体调度，空槽对应编译时裁掉的输入。
use wgpu::*;
use wgpu_ffx::FsrDispatchInfo;

mod constants;
mod history;
mod passes;
mod pyramid;

use history::History;
use passes::Passes;

pub(super) struct Dx12 {
    passes: Passes,
    state: History,
}

impl Dx12 {
    pub fn new(d: &Device, linear: bool, [render, display]: [[u32; 2]; 2]) -> Result<Self, String> {
        Ok(Self {
            passes: Passes::new(d, linear)?,
            state: History::new(d, render, display),
        })
    }

    pub fn resize(&mut self, d: &Device, render: [u32; 2], display: [u32; 2]) {
        self.state = History::new(d, render, display);
    }

    pub fn record(&mut self, d: &Device, encoder: &mut CommandEncoder, i: &FsrDispatchInfo) {
        use BindingResource::TextureView as image;
        let h = &mut self.state;
        let p = &self.passes;
        let reset = i.reset_history || h.first;
        if reset {
            h.clear(d, encoder);
        }
        h.first = false;
        encoder.clear_buffer(&h.counter, 0, None);
        encoder.clear_texture(h.levels.texture(), &Default::default());

        let view = |t: &Texture| t.create_view(&Default::default());
        let color = view(&i.color);
        let depth = view(&i.depth);
        let motion = view(&i.motion_vectors);
        let dilated = view(&i.dilated_motion_vectors);
        let nearest = view(&i.dilated_depth);
        let output = view(&i.output);
        let reactive = i.reactive_mask.as_ref().map(view);
        let exposure = i.exposure.as_ref().map(view);
        let exposure = exposure.as_ref().unwrap_or(&h.exposure);
        let constants = h.constants.update(d, i, reset);
        let params = || constants.as_entire_binding();
        let linear = || BindingResource::Sampler(&h.linear);
        let previous = || i.reconstructed_previous_depth.as_entire_binding();
        let counter = || h.counter.as_entire_binding();
        let [w, height] = i.render_size;
        let src = i.render_size.map(|n| n.div_ceil(8));
        let tiles = i.render_size.map(|n| n.div_ceil(64));
        let dst = i.upscale_size.map(|n| n.div_ceil(8));
        let now = h.current;
        let old = 1 - now;
        let luma = &h.luminance[now];
        let m = &h.mip;
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("temporal upscale"),
            timestamp_writes: None,
        });
        // 超宽窗口的清理可能超过一维调度上限。多出的线程由着色器检查实际缓冲长度。
        let groups = (w * height).div_ceil(512);
        let rows = groups.div_ceil(d.limits().max_compute_workgroups_per_dimension);
        p.clear.run(
            d,
            &mut pass,
            [groups.div_ceil(rows), rows],
            &[(0, previous())],
        );
        p.prepare.run(
            d,
            &mut pass,
            src,
            &[
                (0, image(&motion)),
                (1, image(&depth)),
                (2, image(&color)),
                (3, image(&dilated)),
                (4, image(&nearest)),
                (5, previous()),
                (6, image(&h.intermediate)),
                (7, image(luma)),
                (8, params()),
            ],
        );
        p.luma.run(
            d,
            &mut pass,
            tiles,
            &[
                (0, image(luma)),
                (1, image(&h.intermediate)),
                (2, counter()),
                (3, image(&h.frame)),
                (4, image(&m[0])),
                (5, image(&m[1])),
                (6, image(&m[2])),
                (7, image(&m[3])),
                (8, image(&m[4])),
                (9, image(&m[5])),
                (10, image(&h.far)),
                (11, params()),
            ],
        );
        p.shading.run(
            d,
            &mut pass,
            tiles,
            &[
                (0, image(luma)),
                (1, image(&h.luminance[old])),
                (2, image(&dilated)),
                (3, image(exposure)),
                (4, counter()),
                (5, image(&m[0])),
                (6, image(&m[1])),
                (7, image(&m[2])),
                (8, image(&m[3])),
                (9, image(&m[4])),
                (10, image(&m[5])),
                (11, params()),
            ],
        );
        let half = i.render_size.map(|n| (n / 2).div_ceil(8));
        p.change.run(
            d,
            &mut pass,
            half,
            &[
                (0, image(&h.levels)),
                (1, image(&h.change)),
                (2, params()),
                (4, linear()),
            ],
        );
        p.react.run(
            d,
            &mut pass,
            src,
            &[
                (0, previous()),
                (1, image(&dilated)),
                (2, image(&nearest)),
                (3, image(reactive.as_ref().unwrap_or(&h.empty))),
                (4, image(&h.empty)),
                (5, image(&h.accumulation[old])),
                (6, image(&h.change)),
                (7, image(luma)),
                (8, image(exposure)),
                (9, image(&h.masks)),
                (10, image(&h.locks)),
                (11, image(&h.accumulation[now])),
                (12, params()),
                (14, linear()),
            ],
        );
        // 最远深度已用完，复用相同尺寸和格式的中间贴图保存亮度变化。
        p.instability.run(
            d,
            &mut pass,
            src,
            &[
                (0, image(exposure)),
                (1, image(&h.masks)),
                (2, image(&dilated)),
                (4, image(&h.history[old])),
                (6, image(luma)),
                (7, image(&h.history[now])),
                (8, image(&h.intermediate)),
                (9, params()),
                (11, linear()),
            ],
        );
        let mut accumulation = vec![
            (0, image(exposure)),
            (1, image(&h.masks)),
            (2, image(&motion)),
            (3, image(&h.color[old])),
            (5, image(&h.far)),
            (7, image(&h.intermediate)),
            (8, image(&color)),
            (9, image(&h.color[now])),
            (11, image(&h.locks)),
            (12, params()),
            (14, linear()),
        ];
        if i.enable_sharpening {
            p.before_sharpen.run(d, &mut pass, dst, &accumulation);
            p.sharpen.run(
                d,
                &mut pass,
                i.upscale_size.map(|n| n.div_ceil(16)),
                &[
                    (0, image(exposure)),
                    (1, image(&h.color[now])),
                    (2, image(&output)),
                    (3, params()),
                ],
            );
        } else {
            accumulation.push((10, image(&output)));
            p.accumulate.run(d, &mut pass, dst, &accumulation);
        }
        h.current = old;
    }
}
