//! 影视 → 间接光。增强选项可先设置，主开关与高级画质共用。
use super::picture::{Group, Knob, Pic};
use super::tabs::Cell;
use crate::settings::picture::{Occlusion, QualityItem, QualityLevel, BUILTIN_PACK};
use crate::settings::{Settings, ShaderTier};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GiKnob {
    Enabled,
    Occlusion,
    Multi,
    Bleed,
    Full,
    Samples,
    Denoise,
}
use GiKnob as K;

const fn slot(k: K) -> Cell {
    Cell::Pic(Pic::Knob(Knob::Gi(k)))
}

pub(super) const CELLS: &[Cell] = &[
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Reset(Group::Gi)),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    Cell::Pic(Pic::Item(QualityItem::IndirectLight)),
    slot(K::Enabled),
    slot(K::Occlusion),
    slot(K::Multi),
    slot(K::Bleed),
    slot(K::Full),
    slot(K::Samples),
    slot(K::Denoise),
];

pub(super) const fn header(pic: Pic) -> Option<&'static str> {
    match pic {
        Pic::Knob(Knob::Gi(K::Enabled)) => Some("picture.group.gi"),
        Pic::Knob(Knob::Gi(K::Full)) => Some("picture.group.gi_sampling"),
        _ => None,
    }
}

pub(super) const fn name(k: K) -> &'static str {
    match k {
        K::Enabled => "gi_enabled",
        K::Occlusion => "gi_ao",
        K::Multi => "gi_multi",
        K::Bleed => "gi_bleed",
        K::Full => "gi_full",
        K::Samples => "gi_samples",
        K::Denoise => "gi_denoise",
    }
}

pub(super) fn lock_key(k: K, s: &Settings) -> Option<&'static str> {
    if s.shader_pack != BUILTIN_PACK
        || !matches!(
            s.shaders,
            ShaderTier::High | ShaderTier::Top | ShaderTier::Cinema
        )
    {
        return Some("picture.lock.gi");
    }
    (!matches!(k, K::Enabled | K::Occlusion)
        && s.quality_level(QualityItem::IndirectLight) == QualityLevel::Off)
        .then_some("picture.lock.gi_disabled")
}

pub(super) const fn range(k: K) -> Option<(f32, f32, f32)> {
    match k {
        K::Bleed => Some((0., 100., 5.)),
        K::Samples => Some((1., 8., 1.)),
        _ => None,
    }
}

pub(super) fn knob_value(k: K, s: &Settings) -> f32 {
    match k {
        K::Bleed => s.gi.bleed.into(),
        K::Samples => s.gi.samples.into(),
        _ => 0.,
    }
}

pub(super) fn set_knob(k: K, v: f32, s: &mut Settings) {
    match k {
        K::Bleed => s.gi.bleed = v.round() as u8,
        K::Samples => s.gi.samples = v.round() as u8,
        _ => return,
    }
    s.gi.clamp();
}

const SWITCH: [&str; 3] = ["picture.gi.follow", "picture.gi.off", "picture.gi.on"];
const SIZE: [&str; 2] = ["picture.gi.half", "picture.gi.full"];
const AO: [&str; 3] = ["picture.gi.off", "picture.gi.ssao", "picture.gi.gtao"];
const MODES: [Occlusion; 3] = [Occlusion::Off, Occlusion::Screen, Occlusion::Horizon];

pub(super) fn choices(k: K, s: &Settings) -> Option<(&'static [&'static str], usize)> {
    let p = &s.gi;
    Some(match k {
        K::Enabled => (&SWITCH, p.enabled.map_or(0, |b| 1 + usize::from(b))),
        K::Occlusion => (&AO, p.occlusion as usize),
        K::Full => (&SIZE, usize::from(p.full)),
        K::Multi => (&SWITCH[1..], usize::from(p.multi)),
        K::Denoise => (&SWITCH[1..], usize::from(p.denoise)),
        _ => return None,
    })
}

pub(super) fn choose(k: K, n: usize, s: &mut Settings) {
    let p = &mut s.gi;
    match k {
        K::Enabled => p.enabled = [None, Some(false), Some(true)][n.min(2)],
        K::Occlusion => p.occlusion = MODES[n.min(2)],
        K::Full => p.full = n > 0,
        K::Multi => p.multi = n > 0,
        K::Denoise => p.denoise = n > 0,
        _ => {}
    }
}

pub(super) fn value_text(k: K, s: &Settings) -> String {
    if k == K::Bleed {
        format!("{}%", s.gi.bleed)
    } else {
        s.gi.samples.to_string()
    }
}

pub(super) fn reset(s: &mut Settings) {
    s.gi = Default::default();
}
