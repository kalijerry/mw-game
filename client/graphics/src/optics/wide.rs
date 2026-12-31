//! 宽模糊：把亮点金字塔最粗几级一层层放大混回来，雾化眩光和污渍读它。
use super::kit;
use super::pyramid::Filters;
use wgpu::*;

/// 更宽一级占的份额。
const SHARE: f32 = 0.6;

pub(super) struct Wide {
    key: ([u32; 2], u32),
    /// 第 i 张对应亮点图的第 i+1 级。
    levels: Vec<TextureView>,
    share: Buffer,
    all: Buffer,
}

impl Wide {
    pub(super) fn fits(&self, source: &Texture) -> bool {
        self.key == key(source)
    }

    pub(super) fn new(device: &Device, source: &Texture) -> Self {
        let (size, mips) = key(source);
        let texture = kit::texture(device, kit::shrink(size, 2), (mips - 1).max(1), kit::HDR);
        Self {
            key: (size, mips),
            levels: kit::levels(&texture),
            share: kit::params(device, [SHARE, 0., 0., 0.]),
            all: kit::params(device, [1., 0., 0., 0.]),
        }
    }

    /// 返回最细的那张宽模糊。
    pub(super) fn record(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        filters: &Filters,
        source: &TextureView,
    ) -> &TextureView {
        let from = kit::levels(source.texture());
        let top = self.levels.len() - 1;
        // 最粗一级直接取亮点图的同级内容。
        let coarse = &from[(top + 1).min(from.len() - 1)];
        filters.grow(device, encoder, (coarse, &self.levels[top]), &self.all);
        for i in (0..top).rev() {
            // 先铺本级，再把更宽的混进来。最细一级只要更宽的部分，雾才不贴着灯。
            let keep = i > 0;
            if keep {
                filters.grow(device, encoder, (&from[i + 1], &self.levels[i]), &self.all);
            }
            let share = if keep { &self.share } else { &self.all };
            filters.grow(
                device,
                encoder,
                (&self.levels[i + 1], &self.levels[i]),
                share,
            );
        }
        &self.levels[0]
    }
}

fn key(source: &Texture) -> ([u32; 2], u32) {
    let size = source.size();
    ([size.width, size.height], source.mip_level_count())
}
