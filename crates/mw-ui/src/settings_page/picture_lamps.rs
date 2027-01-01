//! 放置灯、移动灯和火花的局部光照设置。
use super::picture::{Group, Knob, Pic};
use super::tabs::Cell;
use crate::settings::picture::{LampPrefs, BUILTIN_PACK};
use crate::settings::{Settings, ShaderTier};
use LampKnob::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LampKnob {
    Mode,
    Shapes,
    Saturation,
    Receivers,
    Mask,
    Flicker,
    Sparks,
}

const fn cell(k: LampKnob) -> Cell {
    Cell::Pic(Pic::Knob(Knob::Lamps(k)))
}

pub(super) const CELLS: &[Cell] = &[
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Reset(Group::Lamps)),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    cell(Mode),
    cell(Shapes),
    cell(Saturation),
    cell(Receivers),
    cell(Mask),
    cell(Flicker),
    cell(Sparks),
];

const ENABLED: [Option<bool>; 3] = [None, Some(false), Some(true)];

impl LampKnob {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Mode => "lamps_mode",
            Shapes => "lamps_shapes",
            Saturation => "lamps_saturation",
            Receivers => "lamps_receivers",
            Mask => "lamps_mask",
            Flicker => "lamps_flicker",
            Sparks => "lamps_sparks",
        }
    }

    pub(super) const fn header(self) -> Option<&'static str> {
        match self {
            Mode => Some("picture.group.lamps_shadow"),
            Flicker => Some("picture.group.lamps_flame"),
            _ => None,
        }
    }

    pub(super) const fn range(self) -> Option<(f32, f32, f32)> {
        match self {
            Saturation => Some((0., 200., 5.)),
            Flicker => Some((0., 100., 5.)),
            Sparks => Some((0., 8., 1.)),
            _ => None,
        }
    }

    pub(super) fn choices(self, p: &LampPrefs) -> Option<(&'static [&'static str], usize)> {
        let toggle = match self {
            Mode => {
                return Some((
                    &[
                        "picture.lamps.auto",
                        "picture.lamps.off",
                        "picture.lamps.on",
                    ],
                    ENABLED.iter().position(|v| *v == p.enabled).unwrap_or(0),
                ));
            }
            Shapes => p.shapes,
            Receivers => p.receivers,
            Mask => p.mask,
            _ => return None,
        };
        Some((
            &["picture.lamps.off", "picture.lamps.on"],
            usize::from(toggle),
        ))
    }

    pub(super) fn choose(self, n: usize, p: &mut LampPrefs) {
        match self {
            Mode => p.enabled = ENABLED[n.min(2)],
            Shapes => p.shapes = n != 0,
            Receivers => p.receivers = n != 0,
            Mask => p.mask = n != 0,
            _ => {}
        }
    }

    pub(super) fn value(self, p: &LampPrefs) -> f32 {
        f32::from(match self {
            Saturation => p.saturation,
            Flicker => p.flicker,
            Sparks => p.sparks,
            _ => 0,
        })
    }

    pub(super) fn set(self, v: f32, p: &mut LampPrefs) {
        match self {
            Saturation => p.saturation = v as u8,
            Flicker => p.flicker = v as u8,
            Sparks => p.sparks = v as u8,
            _ => {}
        }
    }

    pub(super) fn text(self, v: f32) -> String {
        if self == Sparks {
            format!("{v}")
        } else {
            format!("{v}%")
        }
    }

    pub(super) fn note(self, s: &Settings) -> Option<&'static str> {
        if s.shader_pack != BUILTIN_PACK
            || !matches!(s.shaders, ShaderTier::Top | ShaderTier::Cinema)
        {
            Some("picture.status.lamps_tier")
        } else if !s.lamps.enabled.unwrap_or(s.shaders == ShaderTier::Cinema) {
            Some("picture.status.lamps_off")
        } else if matches!(self, Flicker | Sparks) && s.accessibility.comfort {
            Some("picture.status.lamps_comfort")
        } else {
            None
        }
    }
}
