//! 画面风格（Look）子页：10 档原创预设、9 项自定义调色、浦肯野夜视、雾化泛光与 HDR/CAS/颗粒/LUT。

use super::picture::{Group, Knob, Pic};
use super::tabs::Cell;
use crate::i18n::tr;
use crate::settings::picture::{HdrMode, LookPrefs, LookPresetId};
use crate::settings::Settings;

/// 画面风格子页控件（17 项）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookKnob {
    Preset,
    Strength,
    Contrast,
    Saturation,
    Vibrance,
    Temperature,
    Tint,
    Shoulder,
    ShadowLift,
    SplitWarmth,
    Bleach,
    Purkinje,
    BloomyFog,
    HdrMode,
    CasSharpness,
    FilmGrain,
    LutStrength,
}

const fn lk(k: LookKnob) -> Cell {
    Cell::Pic(Pic::Knob(Knob::Look(k)))
}

/// 画面风格子页控件清单。
pub(super) const LOOK_CELLS: &[Cell] = &[
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Reset(Group::Look)),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    lk(LookKnob::Preset),
    lk(LookKnob::Strength),
    lk(LookKnob::Contrast),
    lk(LookKnob::Saturation),
    lk(LookKnob::Vibrance),
    lk(LookKnob::Temperature),
    lk(LookKnob::Tint),
    lk(LookKnob::Shoulder),
    lk(LookKnob::ShadowLift),
    lk(LookKnob::SplitWarmth),
    lk(LookKnob::Bleach),
    lk(LookKnob::Purkinje),
    lk(LookKnob::BloomyFog),
    lk(LookKnob::HdrMode),
    lk(LookKnob::CasSharpness),
    lk(LookKnob::FilmGrain),
    lk(LookKnob::LutStrength),
];

const HDR_MODES: [HdrMode; 3] = [HdrMode::Sdr, HdrMode::Hdr400, HdrMode::Hdr1000];
const HDR_KEYS: [&str; 3] = [
    "picture.look.hdr.sdr",
    "picture.look.hdr.hdr400",
    "picture.look.hdr.hdr1000",
];

/// 子页内部分节标题。
pub(super) const fn header(pic: Pic) -> Option<&'static str> {
    match pic {
        Pic::Knob(Knob::Look(LookKnob::Preset)) => Some("picture.group.look_preset"),
        Pic::Knob(Knob::Look(LookKnob::Contrast)) => Some("picture.group.look_custom"),
        Pic::Knob(Knob::Look(LookKnob::Purkinje)) => Some("picture.group.look_finish"),
        _ => None,
    }
}

/// 控件名后缀。
pub(super) const fn name(k: LookKnob) -> &'static str {
    match k {
        LookKnob::Preset => "look_preset",
        LookKnob::Strength => "look_strength",
        LookKnob::Contrast => "look_contrast",
        LookKnob::Saturation => "look_saturation",
        LookKnob::Vibrance => "look_vibrance",
        LookKnob::Temperature => "look_temperature",
        LookKnob::Tint => "look_tint",
        LookKnob::Shoulder => "look_shoulder",
        LookKnob::ShadowLift => "look_shadow_lift",
        LookKnob::SplitWarmth => "look_split_warmth",
        LookKnob::Bleach => "look_bleach",
        LookKnob::Purkinje => "look_purkinje",
        LookKnob::BloomyFog => "look_bloomy_fog",
        LookKnob::HdrMode => "look_hdr_mode",
        LookKnob::CasSharpness => "look_cas_sharpness",
        LookKnob::FilmGrain => "look_film_grain",
        LookKnob::LutStrength => "look_lut_strength",
    }
}

/// 控件不可用原因键：自定义 9 项仅在「自定义」预设下可调。
pub(super) const fn lock_key(k: LookKnob, s: &Settings) -> Option<&'static str> {
    match k {
        LookKnob::Contrast
        | LookKnob::Saturation
        | LookKnob::Vibrance
        | LookKnob::Temperature
        | LookKnob::Tint
        | LookKnob::Shoulder
        | LookKnob::ShadowLift
        | LookKnob::SplitWarmth
        | LookKnob::Bleach
            if !matches!(s.look.preset, LookPresetId::Custom) =>
        {
            Some("picture.lock.needs_custom_look")
        }
        _ => None,
    }
}

/// 滑条范围（分段控件返回 `None`）。
pub(super) const fn range(k: LookKnob) -> Option<(f32, f32, f32)> {
    match k {
        LookKnob::HdrMode => None,
        LookKnob::Preset => Some((0.0, 9.0, 1.0)),
        LookKnob::Contrast => Some((0.5, 1.8, 0.05)),
        LookKnob::Saturation => Some((0.0, 2.0, 0.05)),
        LookKnob::Vibrance | LookKnob::Temperature | LookKnob::Tint | LookKnob::SplitWarmth => {
            Some((-1.0, 1.0, 0.05))
        }
        LookKnob::Shoulder | LookKnob::ShadowLift => Some((-0.5, 0.5, 0.05)),
        LookKnob::Strength
        | LookKnob::Bleach
        | LookKnob::Purkinje
        | LookKnob::BloomyFog
        | LookKnob::CasSharpness
        | LookKnob::FilmGrain
        | LookKnob::LutStrength => Some((0.0, 1.0, 0.05)),
    }
}

/// 读取滑条值。
pub(super) fn knob_value(k: LookKnob, s: &Settings) -> f32 {
    let prefs = &s.look;
    match k {
        LookKnob::Preset => prefs.preset.index() as f32,
        LookKnob::Strength => prefs.strength,
        LookKnob::Contrast => prefs.custom.contrast,
        LookKnob::Saturation => prefs.custom.saturation,
        LookKnob::Vibrance => prefs.custom.vibrance,
        LookKnob::Temperature => prefs.custom.temperature,
        LookKnob::Tint => prefs.custom.tint,
        LookKnob::Shoulder => prefs.custom.shoulder,
        LookKnob::ShadowLift => prefs.custom.shadow_lift,
        LookKnob::SplitWarmth => prefs.custom.split_warmth,
        LookKnob::Bleach => prefs.custom.bleach,
        LookKnob::Purkinje => prefs.purkinje,
        LookKnob::BloomyFog => prefs.bloomy_fog,
        LookKnob::CasSharpness => prefs.cas_sharpness,
        LookKnob::FilmGrain => prefs.film_grain,
        LookKnob::LutStrength => prefs.lut_strength,
        LookKnob::HdrMode => 0.0,
    }
}

/// 写入滑条值。
pub(super) fn set_knob(k: LookKnob, v: f32, s: &mut Settings) {
    let prefs = &mut s.look;
    match k {
        LookKnob::Preset => {
            prefs.preset = LookPresetId::from_index(v.round().clamp(0.0, 9.0) as usize)
        }
        LookKnob::Strength => prefs.strength = v.clamp(0.0, 1.0),
        LookKnob::Contrast => prefs.custom.contrast = v.clamp(0.5, 1.8),
        LookKnob::Saturation => prefs.custom.saturation = v.clamp(0.0, 2.0),
        LookKnob::Vibrance => prefs.custom.vibrance = v.clamp(-1.0, 1.0),
        LookKnob::Temperature => prefs.custom.temperature = v.clamp(-1.0, 1.0),
        LookKnob::Tint => prefs.custom.tint = v.clamp(-1.0, 1.0),
        LookKnob::Shoulder => prefs.custom.shoulder = v.clamp(-0.5, 0.5),
        LookKnob::ShadowLift => prefs.custom.shadow_lift = v.clamp(-0.5, 0.5),
        LookKnob::SplitWarmth => prefs.custom.split_warmth = v.clamp(-1.0, 1.0),
        LookKnob::Bleach => prefs.custom.bleach = v.clamp(0.0, 1.0),
        LookKnob::Purkinje => prefs.purkinje = v.clamp(0.0, 1.0),
        LookKnob::BloomyFog => prefs.bloomy_fog = v.clamp(0.0, 1.0),
        LookKnob::CasSharpness => prefs.cas_sharpness = v.clamp(0.0, 1.0),
        LookKnob::FilmGrain => prefs.film_grain = v.clamp(0.0, 1.0),
        LookKnob::LutStrength => prefs.lut_strength = v.clamp(0.0, 1.0),
        LookKnob::HdrMode => {}
    }
}

/// 分段控件选项与下标。
pub(super) fn choices(k: LookKnob, s: &Settings) -> Option<(&'static [&'static str], usize)> {
    match k {
        LookKnob::HdrMode => Some((
            &HDR_KEYS,
            HDR_MODES
                .iter()
                .position(|item| *item == s.look.hdr_mode)
                .unwrap_or(0),
        )),
        _ => None,
    }
}

/// 写入分段控件选中项。
pub(super) fn choose(k: LookKnob, n: usize, s: &mut Settings) {
    if k == LookKnob::HdrMode {
        s.look.hdr_mode = HDR_MODES[n.min(2)];
    }
}

/// 滑条读数文本。
pub(super) fn value_text(k: LookKnob, s: &Settings) -> String {
    let prefs = &s.look;
    match k {
        LookKnob::Preset => tr(&format!("picture.look.preset.{}", prefs.preset.index())),
        LookKnob::Strength
        | LookKnob::Bleach
        | LookKnob::Purkinje
        | LookKnob::BloomyFog
        | LookKnob::CasSharpness
        | LookKnob::FilmGrain
        | LookKnob::LutStrength => format!("{}%", (knob_value(k, s) * 100.0).round()),
        LookKnob::Contrast | LookKnob::Saturation => format!("{:.2}", knob_value(k, s)),
        LookKnob::Vibrance
        | LookKnob::Temperature
        | LookKnob::Tint
        | LookKnob::Shoulder
        | LookKnob::ShadowLift
        | LookKnob::SplitWarmth => format!("{:+.2}", knob_value(k, s)),
        LookKnob::HdrMode => String::new(),
    }
}

/// 重置画面风格配置为默认中性态。
pub(super) fn reset(s: &mut Settings) {
    s.look = LookPrefs {
        grade: s.look.grade,
        ..LookPrefs::default()
    };
}
