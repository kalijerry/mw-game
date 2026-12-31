//! 点扩散：原亮点和它的模糊都在结果的分辨率上做，相减后叠加。
use super::kit;
use super::pyramid::Filters;
use wgpu::*;

/// 最粗一级大约剩的行数。
const COARSEST: u32 = 16;

pub(super) struct Point {
    floor_of: RenderPipeline,
    moved: RenderPipeline,
    key: ([u32; 2], [u32; 2]),
    levels: Vec<TextureView>,
    /// 目标尺寸的倒数。
    scale: Buffer,
    share: Buffer,
}

impl Point {
    pub(super) fn fits(&self, color: [u32; 2], out: [u32; 2]) -> bool {
        self.key == (color, out)
    }

    pub(super) fn new(device: &Device, color: [u32; 2], out: [u32; 2]) -> Self {
        let module = kit::module(device, kit::POINT);
        let make = |fs, mix| kit::pipeline(device, &module, ("screen", fs), kit::HDR, mix);
        let mips = kit::level_count(out, COARSEST);
        let inverse = out.map(|v| 1. / v as f32);
        Self {
            floor_of: make("floor_of", kit::Mix::Replace),
            moved: make("moved", kit::Mix::Add),
            key: (color, out),
            levels: kit::levels(&kit::texture(device, out, mips, kit::HDR)),
            scale: kit::params(device, [inverse[0], inverse[1], 0., 0.]),
            share: kit::params(device, [0.5, 0., 0., 0.]),
        }
    }

    pub(super) fn record(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        filters: &Filters,
        (frame, exposure): (&Buffer, &TextureView),
        (color, out): (&TextureView, &TextureView),
    ) {
        let group = kit::bind(
            device,
            &self.floor_of,
            &[
                (0, frame.as_entire_binding()),
                (2, BindingResource::TextureView(color)),
                (3, BindingResource::TextureView(exposure)),
                (6, self.scale.as_entire_binding()),
            ],
        );
        kit::draw(encoder, &self.levels[0], kit::CLEAR, &self.floor_of, &group);
        filters.shrink(device, encoder, &self.levels);
        // 从粗到细原地混回去；第 0 级留着原亮点。
        for i in (1..self.levels.len() - 1).rev() {
            let pair = (&self.levels[i + 1], &self.levels[i]);
            filters.grow(device, encoder, pair, &self.share);
        }
        let group = kit::bind(
            device,
            &self.moved,
            &[
                (0, frame.as_entire_binding()),
                (1, BindingResource::Sampler(&filters.sampler)),
                (2, BindingResource::TextureView(&self.levels[1])),
                (7, BindingResource::TextureView(&self.levels[0])),
            ],
        );
        kit::draw(encoder, out, LoadOp::Load, &self.moved, &group);
    }
}
