//! 天文夜空控件。档位选择与独立开关分开保存。
use super::picture::{Group, Knob, Pic};
use super::tabs::Cell;
use crate::settings::picture::{SkyDisc, SkyPrefs};
use crate::settings::{Settings, ShaderTier};
use SkyKnob::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyKnob {
    Mode,
    Disc,
    Stars,
    Twinkle,
    Galaxy,
    Twilight,
}

const fn cell(k: SkyKnob) -> Cell {
    Cell::Pic(Pic::Knob(Knob::Sky(k)))
}

pub(super) const CELLS: &[Cell] = &[
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Reset(Group::Sky)),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    cell(Mode),
    cell(Disc),
    cell(Twilight),
    cell(Stars),
    cell(Twinkle),
    cell(Galaxy),
];

const ENABLED: [Option<bool>; 3] = [None, Some(false), Some(true)];
const DISCS: [SkyDisc; 3] = [SkyDisc::Square, SkyDisc::Round, SkyDisc::Apparent];

impl SkyKnob {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Mode => "sky_mode",
            Disc => "sky_disc",
            Stars => "sky_stars",
            Twinkle => "sky_twinkle",
            Galaxy => "sky_galaxy",
            Twilight => "sky_twilight",
        }
    }

    pub(super) const fn header(self) -> Option<&'static str> {
        match self {
            Mode => Some("picture.group.sky_bodies"),
            Stars => Some("picture.group.sky_night"),
            _ => None,
        }
    }

    pub(super) const fn range(self) -> Option<(f32, f32, f32)> {
        match self {
            Mode | Disc => None,
            Stars | Galaxy => Some((0., 200., 5.)),
            Twinkle => Some((0., 100., 5.)),
            Twilight => Some((100., 300., 10.)),
        }
    }

    pub(super) fn choices(self, p: &SkyPrefs) -> Option<(&'static [&'static str], usize)> {
        match self {
            Mode => Some((
                &["picture.sky.auto", "picture.sky.off", "picture.sky.on"],
                ENABLED.iter().position(|v| *v == p.enabled).unwrap_or(0),
            )),
            Disc => Some((
                &[
                    "picture.sky.square",
                    "picture.sky.round",
                    "picture.sky.apparent",
                ],
                DISCS.iter().position(|v| *v == p.disc).unwrap_or(2),
            )),
            _ => None,
        }
    }

    pub(super) fn choose(self, n: usize, p: &mut SkyPrefs) {
        match self {
            Mode => p.enabled = ENABLED[n.min(2)],
            Disc => p.disc = DISCS[n.min(2)],
            _ => {}
        }
    }

    pub(super) fn value(self, p: &SkyPrefs) -> f32 {
        match self {
            Stars => f32::from(p.stars),
            Twinkle => f32::from(p.twinkle),
            Galaxy => f32::from(p.galaxy),
            Twilight => f32::from(p.twilight),
            _ => 0.,
        }
    }

    pub(super) fn set(self, v: f32, p: &mut SkyPrefs) {
        match self {
            Stars => p.stars = v as u8,
            Twinkle => p.twinkle = v as u8,
            Galaxy => p.galaxy = v as u8,
            Twilight => p.twilight = v as u16,
            _ => {}
        }
    }

    pub(super) fn text(self, v: f32) -> String {
        if self == Twilight {
            format!("{:.1}×", v / 100.)
        } else {
            format!("{v}%")
        }
    }

    pub(super) fn note(self, s: &Settings) -> Option<&'static str> {
        if s.shader_pack != crate::settings::picture::BUILTIN_PACK
            || !matches!(s.shaders, ShaderTier::Top | ShaderTier::Cinema)
        {
            Some("picture.status.sky_tier")
        } else if !s.sky.enabled.unwrap_or(s.shaders == ShaderTier::Cinema) {
            Some("picture.status.sky_off")
        } else if self == Twinkle && s.accessibility.comfort {
            Some("picture.status.sky_comfort")
        } else {
            None
        }
    }
}
