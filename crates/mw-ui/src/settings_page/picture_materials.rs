//! 影视 → 物理材质。高级参数可在关闭时预设。
use super::picture::{Group, Knob, Pic};
use super::picture_glass as glass;
use super::tabs::Cell;
use crate::settings::{Settings, ShaderTier};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialKnob {
    Enabled,
    Normals,
    Metals,
    Scatter,
    Parallax,
    Wetness,
    Pools,
    Ripples,
    Soak,
    Dry,
    GlassMode,
    Reflection,
    GlassFocus,
    IceFocus,
}
use MaterialKnob as K;
const fn slot(k: K) -> Cell {
    Cell::Pic(Pic::Knob(Knob::Materials(k)))
}

pub(super) const MATERIALS_CELLS: &[Cell] = &[
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Reset(Group::Materials)),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    slot(K::Enabled),
    slot(K::Normals),
    slot(K::Metals),
    slot(K::Scatter),
    slot(K::Parallax),
    slot(K::Wetness),
    slot(K::Pools),
    slot(K::Ripples),
    slot(K::Soak),
    slot(K::Dry),
    slot(K::GlassMode),
    slot(K::Reflection),
    slot(K::GlassFocus),
    slot(K::IceFocus),
];

pub(super) const fn header(pic: Pic) -> Option<&'static str> {
    match pic {
        Pic::Knob(Knob::Materials(K::GlassMode)) => Some("picture.group.glass"),
        Pic::Knob(Knob::Materials(K::Enabled)) => Some("picture.group.materials"),
        Pic::Knob(Knob::Materials(K::Wetness)) => Some("picture.group.rain_surface"),
        _ => None,
    }
}

pub(super) const fn name(k: K) -> &'static str {
    match k {
        K::Enabled => "materials_enabled",
        K::Normals => "materials_normals",
        K::Metals => "materials_metals",
        K::Scatter => "materials_scatter",
        K::Parallax => "materials_parallax",
        K::Wetness => "materials_wetness",
        K::Pools => "materials_pools",
        K::Ripples => "materials_ripples",
        K::Soak => "materials_soak",
        K::Dry => "materials_dry",
        K::GlassMode => "glass_mode",
        K::Reflection => "glass_reflection",
        K::GlassFocus => "glass_focus",
        K::IceFocus => "ice_focus",
    }
}

pub(super) fn lock_key(k: K, s: &Settings) -> Option<&'static str> {
    (!matches!(
        s.shaders,
        ShaderTier::High | ShaderTier::Top | ShaderTier::Cinema
    ))
    .then_some("picture.lock.materials")
    .or_else(|| glass::lock(k, s))
}

pub(super) const fn range(k: K) -> Option<(f32, f32, f32)> {
    match k {
        K::Enabled | K::Parallax | K::GlassMode => None,
        K::Soak => Some((1., 60., 1.)),
        K::Dry => Some((1., 300., 1.)),
        K::Reflection => Some((0., 1., 0.01)),
        K::GlassFocus | K::IceFocus | K::Ripples => Some((0., 2., 0.05)),
        _ => Some((0., 1., 0.05)),
    }
}

pub(super) fn knob_value(k: K, s: &Settings) -> f32 {
    let p = &s.materials;
    match k {
        K::Normals => p.normals,
        K::Metals => p.metals,
        K::Scatter => p.scatter,
        K::Wetness => p.wetness,
        K::Pools => p.pools,
        K::Ripples => p.ripples,
        K::Soak => p.soak_seconds,
        K::Dry => p.dry_seconds,
        K::Reflection => p.glass_reflection,
        K::GlassFocus => p.glass_focus,
        K::IceFocus => p.ice_focus,
        K::Enabled | K::Parallax | K::GlassMode => 0.,
    }
}

pub(super) fn set_knob(k: K, v: f32, s: &mut Settings) {
    let p = &mut s.materials;
    match k {
        K::Normals => p.normals = v,
        K::Metals => p.metals = v,
        K::Scatter => p.scatter = v,
        K::Wetness => p.wetness = v,
        K::Pools => p.pools = v,
        K::Ripples => p.ripples = v,
        K::Soak => p.soak_seconds = v,
        K::Dry => p.dry_seconds = v,
        K::Reflection => p.glass_reflection = v,
        K::GlassFocus => p.glass_focus = v,
        K::IceFocus => p.ice_focus = v,
        K::Enabled | K::Parallax | K::GlassMode => return,
    }
    p.clamp();
}

const TOGGLES: [&str; 3] = [
    "picture.materials.follow",
    "picture.materials.off",
    "picture.materials.on",
];
pub(super) fn choices(k: K, s: &Settings) -> Option<(&'static [&'static str], usize)> {
    match k {
        K::GlassMode => Some((&glass::MODES, glass::mode(s))),
        K::Enabled => Some((
            &TOGGLES,
            s.materials.enabled.map_or(0, |b| 1 + usize::from(b)),
        )),
        K::Parallax => Some((&TOGGLES[1..], usize::from(s.materials.parallax))),
        _ => None,
    }
}

pub(super) fn choose(k: K, n: usize, s: &mut Settings) {
    match k {
        K::GlassMode => glass::select(s, n),
        K::Enabled => s.materials.enabled = [None, Some(false), Some(true)][n.min(2)],
        K::Parallax => s.materials.parallax = n > 0,
        _ => {}
    }
}

pub(super) fn value_text(k: K, s: &Settings) -> String {
    let v = knob_value(k, s);
    if matches!(k, K::Soak | K::Dry) {
        format!("{v:.0} s")
    } else {
        format!("{:.0}%", 100. * v)
    }
}

pub(super) fn reset(s: &mut Settings) {
    s.materials = Default::default();
}
