//! 复古摄像机页。整机预设、传感器、色度与磁带时序互相独立。
use super::picture::{Group, Knob, Pic};
use super::tabs::Cell;
use crate::i18n::tr;
use crate::settings::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapeKnob {
    Preset,
    Gain,
    Smear,
    Shot,
    Dark,
    Blotches,
    Columns,
    Defects,
    Chroma,
    Bleed,
    Blocks,
    Ringing,
    Rate,
    Dropout,
    Interlace,
}
use TapeKnob::*;

const fn control(k: TapeKnob) -> Cell {
    Cell::Pic(Pic::Knob(Knob::Tape(k)))
}

pub(super) const CELLS: &[Cell] = &[
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Reset(Group::Tape)),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    control(Preset),
    control(Gain),
    control(Smear),
    control(Shot),
    control(Dark),
    control(Blotches),
    control(Columns),
    control(Defects),
    control(Chroma),
    control(Bleed),
    control(Blocks),
    control(Ringing),
    control(Rate),
    control(Dropout),
    control(Interlace),
];

pub(super) const fn header(pic: Pic) -> Option<&'static str> {
    match pic {
        Pic::Knob(Knob::Tape(Gain)) => Some("picture.group.tape_sensor"),
        Pic::Knob(Knob::Tape(Chroma)) => Some("picture.group.tape_chroma"),
        Pic::Knob(Knob::Tape(Rate)) => Some("picture.group.tape_timing"),
        _ => None,
    }
}

pub(super) const fn name(k: TapeKnob) -> &'static str {
    match k {
        Preset => "tape_preset",
        Gain => "tape_gain",
        Smear => "tape_smear",
        Shot => "tape_shot",
        Dark => "tape_dark",
        Blotches => "tape_blotches",
        Columns => "tape_columns",
        Defects => "tape_defects",
        Chroma => "tape_chroma",
        Bleed => "tape_bleed",
        Blocks => "tape_blocks",
        Ringing => "tape_ringing",
        Rate => "tape_rate",
        Dropout => "tape_dropout",
        Interlace => "tape_interlace",
    }
}

pub(super) const fn range(k: TapeKnob) -> Option<(f32, f32, f32)> {
    match k {
        Chroma | Rate => None,
        Preset => Some((0., 7., 1.)),
        _ => Some((0., 100., 1.)),
    }
}

pub(super) fn knob_value(k: TapeKnob, s: &Settings) -> f32 {
    let t = s.tape.controls();
    f32::from(match k {
        Preset => s.tape.mode,
        Gain => t.gain,
        Smear => t.smear,
        Shot => t.shot,
        Dark => t.dark,
        Blotches => t.blotches,
        Columns => t.columns,
        Defects => t.defects,
        Chroma => t.chroma,
        Bleed => t.bleed,
        Blocks => t.blocks,
        Ringing => t.ringing,
        Dropout => t.dropout,
        Interlace => t.interlace,
        Rate => u8::from(t.hz50),
    })
}

pub(super) fn set_knob(k: TapeKnob, v: f32, s: &mut Settings) {
    let value = v.round().clamp(0., 100.) as u8;
    if k == Preset {
        s.tape.mode = value.min(7);
        return;
    }
    let t = s.tape.edit();
    match k {
        Gain => t.gain = value,
        Smear => t.smear = value,
        Shot => t.shot = value,
        Dark => t.dark = value,
        Blotches => t.blotches = value,
        Columns => t.columns = value,
        Defects => t.defects = value,
        Chroma => t.chroma = value.min(2),
        Bleed => t.bleed = value,
        Blocks => t.blocks = value,
        Ringing => t.ringing = value,
        Dropout => t.dropout = value,
        Interlace => t.interlace = value,
        Rate => t.hz50 = value != 0,
        Preset => {}
    }
}

pub(super) fn choices(k: TapeKnob, s: &Settings) -> Option<(&'static [&'static str], usize)> {
    let labels: &'static [&'static str] = match k {
        Chroma => &["picture.tape.full", "picture.tape.411", "picture.tape.420"],
        Rate => &["picture.tape.60", "picture.tape.50"],
        _ => return None,
    };
    Some((labels, knob_value(k, s) as usize))
}

pub(super) fn value_text(k: TapeKnob, s: &Settings) -> String {
    if k == Preset {
        tr(&format!("picture.tape.mode{}", s.tape.mode.min(7)))
    } else {
        format!("{}%", knob_value(k, s))
    }
}
