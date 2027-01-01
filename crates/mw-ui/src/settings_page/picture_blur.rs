//! 散景调整与预设共用，保存在光学镜头设置里。
use crate::settings::picture::OpticalLensPrefs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlurKnob {
    Roundness,
    Rim,
    Axial,
}

impl BlurKnob {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Roundness => "blur_roundness",
            Self::Rim => "blur_rim",
            Self::Axial => "blur_axial",
        }
    }

    pub(super) const fn range(self) -> (f32, f32, f32) {
        let min = if matches!(self, Self::Rim) { -1. } else { 0. };
        (min, 1., 0.05)
    }

    pub(super) fn get(self, p: &OpticalLensPrefs) -> f32 {
        match self {
            Self::Roundness => p.roundness,
            Self::Rim => p.rim,
            Self::Axial => p.axial,
        }
    }

    pub(super) fn set(self, p: &mut OpticalLensPrefs, v: f32) {
        let (lo, hi, _) = self.range();
        let field = match self {
            Self::Roundness => &mut p.roundness,
            Self::Rim => &mut p.rim,
            Self::Axial => &mut p.axial,
        };
        *field = v.clamp(lo, hi);
    }
}
