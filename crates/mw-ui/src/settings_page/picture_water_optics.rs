//! 水光学的开关和生效距离。
use crate::settings::picture::WaterOpticsPrefs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Optic {
    Refraction,
    Bending,
    Sun,
    Dispersion,
    FromAbove,
    FromBelow,
    Beams,
    Puddles,
    Range,
}
pub(super) const OPTICS: [Optic; 9] = [
    Optic::Refraction,
    Optic::Bending,
    Optic::Sun,
    Optic::Dispersion,
    Optic::FromAbove,
    Optic::FromBelow,
    Optic::Beams,
    Optic::Puddles,
    Optic::Range,
];
impl Optic {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Refraction => "water_refraction",
            Self::Bending => "water_bending",
            Self::Sun => "water_sun",
            Self::Dispersion => "water_dispersion",
            Self::FromAbove => "water_from_above",
            Self::FromBelow => "water_from_below",
            Self::Beams => "water_beams",
            Self::Puddles => "water_puddles",
            Self::Range => "water_range",
        }
    }

    pub(super) fn switch(self, opts: &mut WaterOpticsPrefs) -> Option<&mut bool> {
        Some(match self {
            Self::Refraction => &mut opts.refraction,
            Self::Bending => &mut opts.bending,
            Self::Sun => &mut opts.sun,
            Self::Dispersion => &mut opts.dispersion,
            Self::FromAbove => &mut opts.from_above,
            Self::FromBelow => &mut opts.from_below,
            Self::Beams => &mut opts.beams,
            Self::Puddles => &mut opts.puddles,

            Self::Range => return None,
        })
    }
}
