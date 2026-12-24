//! 测试用的台架：直接喂合成图给一种时域放大算法，不经过场景。没有显卡的机器上建不出来。
use super::{Inputs, Upscaler};
use crate::device::Screen;
use crate::pipeline::{Output, DEPTH};
use crate::targets::{texture, MOTION, REACTIVE, WIDE};
use wgpu::*;
mod relief;

/// 0 或常规范围内的数转半精度，直接截断尾数。
fn half(v: f32) -> u16 {
    if v == 0. {
        return 0;
    }
    let bits = v.to_bits();
    let exponent = ((bits >> 23) & 255) as i32 - 112;
    ((bits >> 16) & 0x8000) as u16 | (exponent << 10) as u16 | ((bits >> 13) & 0x3ff) as u16
}

fn unhalf(h: u16) -> f32 {
    let m = u32::from(h & 0x7fff);
    let bits = match m >> 10 {
        0 => (m as f32 / 16_777_216.).to_bits(),
        31 => 0x7f80_0000 | ((m & 1023) << 13),
        _ => (m << 13) + (112 << 23),
    };
    f32::from_bits(bits | (u32::from(h & 0x8000) << 16))
}

const RELIEF: &str = "
@group(0) @binding(0) var away: texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2. - 1., 0., 1.);
}
@fragment fn fs(@builtin(position) at: vec4<f32>) -> @builtin(frag_depth) f32 {
    return textureLoad(away, vec2<i32>(at.xy), 0).r;
}";

pub struct Bench {
    pub screen: Screen,
    pub moving: bool,
    render: [u32; 2],
    color: Texture,
    exposure: Option<Texture>,
    motion: Texture,
    depth: Texture,
    reactive: Texture,
    result: Texture,
    readback: Buffer,
}

impl Bench {
    pub fn new(render: [u32; 2], display: [u32; 2]) -> Option<Self> {
        let screen = Screen::open(None, display, false, crate::UpscaleMethod::General).ok()?;
        let image = |format, size, extra| {
            let usage = TextureUsages::TEXTURE_BINDING | extra;
            texture(
                &screen.device,
                "test",
                size,
                Output { format, samples: 1 },
                usage,
            )
        };
        let copy = TextureUsages::COPY_DST;
        let out = TextureUsages::STORAGE_BINDING | TextureUsages::COPY_SRC;
        Some(Self {
            render,
            moving: false,
            color: image(WIDE, render, copy),
            exposure: None,
            motion: image(MOTION, render, copy),
            depth: image(DEPTH, render, TextureUsages::RENDER_ATTACHMENT),
            reactive: image(REACTIVE, render, copy),
            result: image(WIDE, display, out),
            readback: screen.device.create_buffer(&BufferDescriptor {
                label: None,
                size: u64::from(display[0] * display[1]) * 8,
                usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            screen,
        })
    }

    fn fill(&self, to: &Texture, texels: &[u16], bytes: u32) {
        let layout = TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(to.width() * bytes),
            rows_per_image: None,
        };
        let data = bytemuck::cast_slice(texels);
        self.screen
            .queue
            .write_texture(to.as_image_copy(), data, layout, to.size());
    }

    /// 颜色改按线性亮度给，曝光固定为 1。
    pub fn linear(mut self) -> Self {
        let output = Output {
            format: WIDE,
            samples: 1,
        };
        let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        let one = texture(&self.screen.device, "test exposure", [1; 2], output, usage);
        self.fill(&one, &[half(1.); 4], 8);
        self.exposure = Some(one);
        self
    }

    /// 每个绘制像素的灰度，参数是列和行。
    pub fn paint(&self, shade: impl Fn(u32, u32) -> f32) {
        self.paint_rgba(|x, y| [shade(x, y); 4]);
    }

    pub fn paint_rgba(&self, shade: impl Fn(u32, u32) -> [f32; 4]) {
        let [w, h] = self.render;
        let texels: Vec<u16> = (0..w * h)
            .flat_map(|i| shade(i % w, i / w).map(half))
            .collect();
        self.fill(&self.color, &texels, 8);
    }

    /// 整幅画面一起水平移动多少个绘制像素。
    pub fn shift(&self, pixels: f32) {
        let w = self.render[0] as f32;
        self.drift(|_| pixels / w);
    }

    /// 每一列水平移动画面宽度的几分之几，参数是列。
    pub fn drift(&self, moved: impl Fn(u32) -> f32) {
        let [w, h] = self.render;
        let texels: Vec<u16> = (0..w * h).flat_map(|i| [half(moved(i % w)), 0]).collect();
        self.fill(&self.motion, &texels, 4);
    }
}
