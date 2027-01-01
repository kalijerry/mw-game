//! 影视水面共用一组质量与视差开关，三类水域逐项调节。
use super::picture::{Group, Knob, Pic};
use super::picture_water_optics::{Optic, OPTICS};
use super::tabs::Cell;
use crate::settings::picture::{QualityItem, WaterPrefs};
use crate::settings::Settings;

/// 水面共用项与分水域调节项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterKnob {
    Parallax,
    Profile(usize, usize),
    Optics(Optic),
}

const FIELDS: [&str; 8] = [
    "wave_height",
    "wave_wind",
    "wave_peak",
    "wave_length",
    "wave_ripples",
    "wave_foam",
    "water_absorption",
    "water_scattering",
];
const GROUPS: [&str; 3] = [
    "picture.group.ocean",
    "picture.group.lake",
    "picture.group.river",
];
const SWITCH: [&str; 2] = ["picture.water.off", "picture.water.on"];

const fn cells() -> [Cell; 30 + OPTICS.len()] {
    let mut out = [Cell::Pic(Pic::Back); 30 + OPTICS.len()];
    out[1] = Cell::Pic(Pic::Reset(Group::Water));
    out[2] = Cell::Pic(Pic::Apply);
    out[3] = Cell::Pic(Pic::Undo);
    out[4] = Cell::Pic(Pic::Item(QualityItem::Water));
    out[5] = Cell::Pic(Pic::Knob(Knob::Water(WaterKnob::Parallax)));
    let mut i = 0;
    while i < GROUPS.len() * FIELDS.len() {
        let index = (i / FIELDS.len(), i % FIELDS.len());
        out[6 + i] = Cell::Pic(Pic::Knob(Knob::Water(WaterKnob::Profile(index.0, index.1))));
        i += 1;
    }
    let mut j = 0;
    while j < OPTICS.len() {
        out[30 + j] = Cell::Pic(Pic::Knob(Knob::Water(WaterKnob::Optics(OPTICS[j]))));
        j += 1;
    }
    out
}

pub(super) const WATER_CELLS: &[Cell] = &cells();

pub(super) const fn header(pic: Pic) -> Option<&'static str> {
    match pic {
        Pic::Knob(Knob::Water(WaterKnob::Profile(body, 0))) => Some(GROUPS[body]),
        Pic::Knob(Knob::Water(WaterKnob::Optics(Optic::Refraction))) => {
            Some("picture.group.water_optics")
        }
        _ => None,
    }
}

pub(super) const fn name(k: WaterKnob) -> &'static str {
    match k {
        WaterKnob::Profile(_, field) => FIELDS[field],
        WaterKnob::Parallax => "water_parallax",
        WaterKnob::Optics(o) => o.name(),
    }
}

pub(super) const fn range(k: WaterKnob) -> Option<(f32, f32, f32)> {
    match k {
        WaterKnob::Profile(_, field) => Some((WaterPrefs::MIN[field], 2., 0.05)),
        WaterKnob::Optics(Optic::Range) => Some((8., 96., 4.)),
        _ => None,
    }
}

pub(super) fn knob_value(k: WaterKnob, s: &Settings) -> f32 {
    match k {
        WaterKnob::Profile(body, field) => s.water.profiles[body][field],
        WaterKnob::Optics(Optic::Range) => s.water.optics.range,
        _ => 0.,
    }
}

pub(super) fn set_knob(k: WaterKnob, v: f32, s: &mut Settings) {
    match k {
        WaterKnob::Profile(body, field) => s.water.profiles[body][field] = v,
        WaterKnob::Optics(Optic::Range) => s.water.optics.range = v,
        _ => (),
    }
}

fn switch(k: WaterKnob, w: &mut WaterPrefs) -> Option<&mut bool> {
    match k {
        WaterKnob::Parallax => Some(&mut w.parallax),
        WaterKnob::Optics(o) => o.switch(&mut w.optics),
        _ => None,
    }
}

pub(super) fn choices(k: WaterKnob, s: &Settings) -> Option<(&'static [&'static str], usize)> {
    let mut w = s.water;
    Some((&SWITCH, usize::from(*switch(k, &mut w)?)))
}

pub(super) fn choose(k: WaterKnob, n: usize, s: &mut Settings) {
    if let Some(bit) = switch(k, &mut s.water) {
        *bit = n != 0;
    }
}

pub(super) fn reset(s: &mut Settings) {
    s.water = WaterPrefs::default();
}
