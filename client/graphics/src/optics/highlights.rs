//! 亮点图：线性颜色过曝光阈值后缩到 1/4（低质量 1/8），连同逐级缩小的金字塔一起交出去。
use super::frame::{Cost, FrameBuffer};
use super::kit;
use super::pyramid::Filters;
use crate::caps::{Channel, Channels};
use crate::lens::{LensGpu, LensInputs, LensPass};
use wgpu::*;

/// 最粗一级大约剩的行数。
const COARSEST: u32 = 4;

struct Images {
    key: ([u32; 2], u32),
    all: TextureView,
    levels: Vec<TextureView>,
    /// 一个目标像素的倒数尺寸。
    block: Buffer,
}

pub(super) struct Highlights {
    frame: FrameBuffer,
    extract: RenderPipeline,
    filters: Filters,
    images: Option<Images>,
}

impl Highlights {
    pub(super) fn new(device: &Device) -> Self {
        let module = kit::module(device, kit::PYRAMID);
        Self {
            frame: FrameBuffer::new(device),
            extract: kit::pipeline(
                device,
                &module,
                ("screen", "extract"),
                kit::HDR,
                kit::Mix::Replace,
            ),
            filters: Filters::new(device, &module),
            images: None,
        }
    }
}

impl LensPass for Highlights {
    fn needs(&self) -> Channels {
        Channels::of(&[Channel::LinearColor])
    }

    fn record(&mut self, gpu: &mut LensGpu<'_>, inputs: &LensInputs<'_>) -> Option<TextureView> {
        let o = inputs.settings.optics;
        let wanted = [o.light_spots, o.starburst, o.halo, o.dirt, o.haze_glare];
        if wanted.iter().all(|v| *v <= 0.) {
            self.images = None;
            return None;
        }
        let color = inputs.color?;
        let full = color.texture().size();
        let full = [full.width, full.height];
        let shrink = Cost::of(inputs.settings.quality).highlight_shrink;
        let device = gpu.device;
        if self.images.as_ref().is_none_or(|i| i.key != (full, shrink)) {
            let size = kit::shrink(full, shrink);
            let mips = kit::level_count(size, COARSEST);
            let texture = kit::texture(device, size, mips, kit::HDR);
            self.images = Some(Images {
                key: (full, shrink),
                all: kit::view(&texture),
                levels: kit::levels(&texture),
                block: kit::params(device, [size[0] as f32, size[1] as f32, 0., 0.]),
            });
        }
        let images = self.images.as_ref()?;
        self.frame.write(gpu.queue, inputs, full, false);
        let group = kit::bind(
            device,
            &self.extract,
            &[
                (0, self.frame.buffer.as_entire_binding()),
                (1, BindingResource::Sampler(&self.filters.sampler)),
                (2, BindingResource::TextureView(color)),
                (3, BindingResource::TextureView(self.frame.exposure(inputs))),
                (6, images.block.as_entire_binding()),
            ],
        );
        kit::draw(
            gpu.encoder,
            &images.levels[0],
            kit::CLEAR,
            &self.extract,
            &group,
        );
        self.filters.shrink(device, gpu.encoder, &images.levels);
        Some(images.all.clone())
    }
}
