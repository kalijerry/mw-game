//! 天文天空的界面设置映射到绘制参数。
use mw_graphics::voxel::sky_astro::{Astronomy, Disc};
use mw_graphics::Renderer;
use mw_ui::settings::picture::{SkyDisc, SkyPrefs};

pub(super) fn apply(gpu: &mut Renderer, sky: SkyPrefs) {
    if let Some((v, _)) = gpu.voxels() {
        v.set_astronomy(Astronomy {
            enabled: sky.enabled,
            disc: match sky.disc {
                SkyDisc::Square => Disc::Square,
                SkyDisc::Round => Disc::Round,
                SkyDisc::Apparent => Disc::Apparent,
            },
            stars: sky.stars,
            twinkle: sky.twinkle,
            galaxy: sky.galaxy,
            twilight: sky.twilight,
        });
    }
}
