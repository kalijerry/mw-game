//! 从 `rig` 拆出：`run`、`half`。

use super::*;

/// 半精度转单精度。结果贴图里只有非负的有限值。
pub(super) fn half(bits: u16) -> f32 {
    let (exponent, fraction) = ((bits >> 10) & 0x1f, f32::from(bits & 0x3ff));
    let magnitude = if exponent == 0 {
        fraction * 2f32.powi(-24)
    } else {
        (1. + fraction / 1024.) * 2f32.powi(i32::from(exponent) - 15)
    };
    if bits & 0x8000 == 0 {
        magnitude
    } else {
        -magnitude
    }
}

impl Rig {
    /// 放大一帧，返回显示值 RGB。
    pub fn run(&self, net: &mut Correct, dir: &Path, meta: &Value, frame: &Value) -> Vec<f32> {
        let file = |n: &str| std::fs::read(dir.join(n)).unwrap();
        self.write(&self.color, &file("color.rgba16f"));
        self.write(&self.raw_depth, &file("depth.f32"));
        self.write(&self.motion, &file("motion.rg16f"));
        self.write(&self.reactive, &file("reactive.r8"));
        self.write(&self.general, &file("general.rgba16f"));
        let light = number(&meta["exposure"]);
        // 样本里的曝光取能用半精度精确表示的值。
        assert_eq!(light, 0.75);
        self.write(&self.exposure, &0x3a00u16.to_le_bytes());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let view = |t: &Texture| t.create_view(&Default::default());
            let group = self.device.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &self.fill.get_bind_group_layout(0),
                entries: &[BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&view(&self.raw_depth)),
                }],
            });
            let depth = view(&self.depth);
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.fill);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        let inputs = UpscaleInputs {
            color: &self.color,
            exposure: Some(&self.exposure),
            depth: &self.depth,
            motion: &self.motion,
            reactive: &self.reactive,
            result: &self.result,
            reprojection: [0.; 16],
            jitter: [number(&frame["jitter"][0]), number(&frame["jitter"][1])],
            near: number(&meta["near"]),
            far: number(&meta["far"]),
            fovy: 1.,
            delta_ms: 1000. / 60.,
            sharpness: 0.,
            reset: frame["reset"].as_bool().unwrap(),
            moving: true,
        };
        net.record(&mut encoder, &inputs).unwrap();
        let [w, h] = self.display;
        let row = (w * 8).next_multiple_of(256);
        let back = self.device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(row * h),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            self.result.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &back,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            self.result.size(),
        );
        self.queue.submit([encoder.finish()]);
        back.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        self.device.poll(PollType::wait_indefinitely()).unwrap();
        let data = back.slice(..).get_mapped_range();
        let mut out = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            let line = &data[(y * row) as usize..][..(w * 8) as usize];
            for pixel in line.chunks_exact(8) {
                for c in 0..3 {
                    let bits = u16::from_le_bytes([pixel[2 * c], pixel[2 * c + 1]]);
                    let x = half(bits).max(0.) * light;
                    out.push((x / (1. + x)).powf(1. / 2.2));
                }
            }
        }
        out
    }
}
