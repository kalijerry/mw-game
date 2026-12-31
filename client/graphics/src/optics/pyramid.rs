//! 金字塔的缩小和放大，亮点图和点扩散共用。
use super::kit;
use wgpu::*;

pub(super) struct Filters {
    pub sampler: Sampler,
    down: RenderPipeline,
    up: RenderPipeline,
}

impl Filters {
    pub(super) fn new(device: &Device, module: &ShaderModule) -> Self {
        let make = |fs, mix| kit::pipeline(device, module, ("screen", fs), kit::HDR, mix);
        Self {
            sampler: kit::sampler(device),
            down: make("down", kit::Mix::Replace),
            up: make("up", kit::Mix::Over),
        }
    }

    /// 从第 0 级逐级缩小填满。
    pub(super) fn shrink(&self, device: &Device, encoder: &mut CommandEncoder, to: &[TextureView]) {
        for pair in to.windows(2) {
            let group = kit::bind(
                device,
                &self.down,
                &[
                    (1, BindingResource::Sampler(&self.sampler)),
                    (2, BindingResource::TextureView(&pair[0])),
                ],
            );
            kit::draw(encoder, &pair[1], kit::CLEAR, &self.down, &group);
        }
    }

    /// 把 `from` 放大后按 `share` 混进 `to`；`share` 为 1 就是直接写。
    pub(super) fn grow(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        (from, to): (&TextureView, &TextureView),
        share: &Buffer,
    ) {
        let group = kit::bind(
            device,
            &self.up,
            &[
                (1, BindingResource::Sampler(&self.sampler)),
                (2, BindingResource::TextureView(from)),
                (6, share.as_entire_binding()),
            ],
        );
        kit::draw(encoder, to, LoadOp::Load, &self.up, &group);
    }
}
