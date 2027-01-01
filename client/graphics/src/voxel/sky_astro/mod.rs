//! 天文天空的选择和仅用于渲染的天体位置。全部按帧传入，不分配星图。
use super::{pack::Tier, VoxelRenderer};
use glam::Vec3;
use mw_scene::voxel::sky::SkyState;

/// 方盘和圆盘沿用放大后的尺寸。实寸取日月平均视直径约 0.53、0.52 度的一半。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Disc {
    Square,
    Round,
    #[default]
    Apparent,
}

impl Disc {
    /// 半径以弧度计。绘制圆盘和镜头可见度采样共用。
    pub(crate) fn radii(self) -> [f32; 2] {
        match self {
            Self::Square | Self::Round => [0.013, 0.018],
            Self::Apparent => [0.00465, 0.00452],
        }
    }

    pub(super) fn flag(self) -> f32 {
        match self {
            Self::Square => 1.,
            Self::Round => 2.,
            Self::Apparent => 3.,
        }
    }
}

/// 倍率采用百分值，0 关闭单项。默认启用仅限内置影视档。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Astronomy {
    pub enabled: Option<bool>,
    pub disc: Disc,
    pub stars: u8,
    pub twinkle: u8,
    pub galaxy: u8,
    pub twilight: u16,
}

impl Default for Astronomy {
    fn default() -> Self {
        Self {
            enabled: None,
            disc: Disc::Apparent,
            stars: 100,
            twinkle: 65,
            galaxy: 100,
            twilight: 150,
        }
    }
}

impl Astronomy {
    fn for_tier(self, tier: Tier, builtin: bool) -> Option<Self> {
        let active = self.enabled.unwrap_or_else(|| tier.astronomy_default());
        (active && builtin && matches!(tier, Tier::Top | Tier::Cinema)).then_some(self)
    }

    /// 压低地平线附近的角速度，在中天前平滑追上。太阳高度为零的时刻不移动。
    pub(super) fn stretch(self, mut sky: SkyState) -> SkyState {
        let factor = f32::from(self.twilight.clamp(100, 300)) / 100.;
        let dir = Vec3::from(sky.sun_dir);
        let t = ((dir.y.abs() - 0.24) / 0.58).clamp(0., 1.);
        if factor > 1. && t < 1. {
            let blend = t * t * (3. - 2. * t);
            let height = dir.y * (blend + (1. - blend) / factor);
            let horizontal = (1. - height * height) / (1. - dir.y * dir.y);
            let scale = horizontal.sqrt();
            sky.sun_dir = [dir.x * scale, height, dir.z * scale];
        }
        sky
    }
}

/// 归一化的月面受光面积，保留少量地照。月相 0 为朔、0.5 为望。
pub(super) fn moon_gain(phase: f32) -> f32 {
    let area = 0.5 - 0.5 * (std::f32::consts::TAU * phase).cos();
    0.02 + 0.98 * area * area.sqrt()
}

impl VoxelRenderer {
    /// 调整天文效果，只有天体方向或月光改变才会重绘全景。
    pub fn set_astronomy(&mut self, settings: Astronomy) {
        self.heavens.astronomy = settings;
    }

    pub(crate) fn astronomy(&self) -> Option<Astronomy> {
        self.heavens
            .astronomy
            .for_tier(self.pack.tier, self.pack.is_builtin())
    }
}

#[cfg(test)]
mod tests;
