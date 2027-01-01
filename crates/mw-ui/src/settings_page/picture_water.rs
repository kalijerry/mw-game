//! 影视水面共用一组质量与视差开关，三类水域逐项调节。
use super::picture::{Group, Knob, Pic};
use super::tabs::Cell;
use crate::settings::picture::{QualityItem, WaterPrefs};
use crate::settings::Settings;

/// 空值是共用视差开关，其余是水域和参数在设置表中的下标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaterKnob(Option<(usize, usize)>);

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

const fn cells() -> [Cell; 30] {
    let mut out = [Cell::Pic(Pic::Back); 30];
    out[1] = Cell::Pic(Pic::Reset(Group::Water));
    out[2] = Cell::Pic(Pic::Apply);
    out[3] = Cell::Pic(Pic::Undo);
    out[4] = Cell::Pic(Pic::Item(QualityItem::Water));
    out[5] = Cell::Pic(Pic::Knob(Knob::Water(WaterKnob(None))));
    let mut i = 0;
    while i < GROUPS.len() * FIELDS.len() {
        let index = (i / FIELDS.len(), i % FIELDS.len());
        out[6 + i] = Cell::Pic(Pic::Knob(Knob::Water(WaterKnob(Some(index)))));
        i += 1;
    }
    out
}

pub(super) const WATER_CELLS: &[Cell] = &cells();

pub(super) const fn header(pic: Pic) -> Option<&'static str> {
    match pic {
        Pic::Knob(Knob::Water(WaterKnob(Some((body, 0))))) => Some(GROUPS[body]),
        _ => None,
    }
}

pub(super) const fn name(k: WaterKnob) -> &'static str {
    match k.0 {
        Some((_, field)) => FIELDS[field],
        None => "water_parallax",
    }
}

pub(super) const fn range(k: WaterKnob) -> Option<(f32, f32, f32)> {
    match k.0 {
        Some((_, field)) => Some((WaterPrefs::MIN[field], 2., 0.05)),
        None => None,
    }
}

pub(super) fn knob_value(k: WaterKnob, s: &Settings) -> f32 {
    k.0.map_or(0., |(body, field)| s.water.profiles[body][field])
}

pub(super) fn set_knob(k: WaterKnob, v: f32, s: &mut Settings) {
    if let Some((body, field)) = k.0 {
        s.water.profiles[body][field] = v;
    }
}

pub(super) fn choices(k: WaterKnob, s: &Settings) -> Option<(&'static [&'static str], usize)> {
    k.0.is_none()
        .then_some((&SWITCH, usize::from(s.water.parallax)))
}

pub(super) fn choose(k: WaterKnob, n: usize, s: &mut Settings) {
    if k.0.is_none() {
        s.water.parallax = n != 0;
    }
}

pub(super) fn reset(s: &mut Settings) {
    s.water = WaterPrefs::default();
}
