//! 光学镜头预设子页：0 号自定义 + 1–18 号原创镜头、15 种镜组拓扑与畸变/鱼眼/TAA 重建。

use super::picture::{Group, Knob, Pic};
use super::picture_blur::BlurKnob;
use super::tabs::Cell;
use crate::i18n::tr;
use crate::settings::picture::{
    FisheyeCrop, FisheyeKind, LensCoating, OpticalDesign, OpticalLensPrefs, WarpRecon,
};
use crate::settings::Settings;

/// 光学镜头子页控件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpticsKnob {
    /// 光学镜头总开关。
    Enabled,
    Blur(BlurKnob),
    /// 镜头预设（0 自定义，1–18 原创预设）。
    Preset,
    /// 自定义镜组拓扑（15 种）。
    Design,
    /// 自定义镀膜类型。
    Coating,
    /// 光圈叶片数（5–15）。
    Blades,
    /// 畸变强度倍率。
    DistortionStrength,
    /// 一阶径向畸变 k1。
    DistortionK1,
    /// 二阶径向畸变 k2。
    DistortionK2,
    /// 三阶波浪畸变 k3。
    MustacheK3,
    /// 倍率色散。
    LateralCa,
    /// 鱼眼投影模式。
    Fisheye,
    /// 鱼眼裁切方式。
    FisheyeCrop,
    /// 畸变重采样重建方式。
    Recon,
}

const fn opt(k: OpticsKnob) -> Cell {
    Cell::Pic(Pic::Knob(Knob::OpticsLens(k)))
}

/// 光学镜头子页控件清单。
pub(super) const OPTICS_CELLS: &[Cell] = &[
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Reset(Group::Optics)),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    opt(OpticsKnob::Enabled),
    opt(OpticsKnob::Preset),
    opt(OpticsKnob::DistortionStrength),
    opt(OpticsKnob::Design),
    opt(OpticsKnob::Coating),
    opt(OpticsKnob::Blades),
    opt(OpticsKnob::DistortionK1),
    opt(OpticsKnob::DistortionK2),
    opt(OpticsKnob::MustacheK3),
    opt(OpticsKnob::LateralCa),
    opt(OpticsKnob::Fisheye),
    opt(OpticsKnob::FisheyeCrop),
    opt(OpticsKnob::Recon),
    opt(OpticsKnob::Blur(BlurKnob::Roundness)),
    opt(OpticsKnob::Blur(BlurKnob::Rim)),
    opt(OpticsKnob::Blur(BlurKnob::Axial)),
];

const BOOL_KEYS: [&str; 2] = ["picture.optics.off", "picture.optics.on"];
const COATINGS: [LensCoating; 5] = [
    LensCoating::Uncoated,
    LensCoating::SingleWarm,
    LensCoating::MultiNeutral,
    LensCoating::CinemaCyan,
    LensCoating::FluoriteLowCa,
];
const COATING_KEYS: [&str; 5] = [
    "picture.optics.coating.uncoated",
    "picture.optics.coating.warm",
    "picture.optics.coating.neutral",
    "picture.optics.coating.cyan",
    "picture.optics.coating.low_ca",
];
const FISHEYES: [FisheyeKind; 3] = [
    FisheyeKind::None,
    FisheyeKind::Equidistant,
    FisheyeKind::Orthographic,
];
const FISHEYE_KEYS: [&str; 3] = [
    "picture.optics.fisheye.none",
    "picture.optics.fisheye.equidistant",
    "picture.optics.fisheye.orthographic",
];
const CROPS: [FisheyeCrop; 2] = [FisheyeCrop::FillCorners, FisheyeCrop::MatchWidth];
const CROP_KEYS: [&str; 2] = [
    "picture.optics.crop.fill_corners",
    "picture.optics.crop.match_width",
];
const RECONS: [WarpRecon; 3] = [
    WarpRecon::Auto,
    WarpRecon::FinalStretch,
    WarpRecon::TaaJitter,
];
const RECON_KEYS: [&str; 3] = [
    "picture.optics.recon.auto",
    "picture.optics.recon.stretch",
    "picture.optics.recon.taa",
];

/// 光学镜头子页内部分节标题。
pub(super) const fn header(pic: Pic) -> Option<&'static str> {
    match pic {
        Pic::Knob(Knob::OpticsLens(OpticsKnob::Blur(BlurKnob::Roundness))) => {
            Some("picture.group.blur")
        }
        Pic::Knob(Knob::OpticsLens(OpticsKnob::Enabled)) => Some("picture.group.optics_preset"),
        Pic::Knob(Knob::OpticsLens(OpticsKnob::Design)) => Some("picture.group.optics_custom"),
        Pic::Knob(Knob::OpticsLens(OpticsKnob::Fisheye)) => Some("picture.group.optics_warp"),
        _ => None,
    }
}

/// 控件名后缀。
pub(super) const fn name(k: OpticsKnob) -> &'static str {
    match k {
        OpticsKnob::Blur(b) => b.name(),
        OpticsKnob::Enabled => "optics_enabled",
        OpticsKnob::Preset => "optics_preset",
        OpticsKnob::Design => "optics_design",
        OpticsKnob::Coating => "optics_coating",
        OpticsKnob::Blades => "optics_blades",
        OpticsKnob::DistortionStrength => "optics_distortion_strength",
        OpticsKnob::DistortionK1 => "optics_k1",
        OpticsKnob::DistortionK2 => "optics_k2",
        OpticsKnob::MustacheK3 => "optics_k3",
        OpticsKnob::LateralCa => "optics_lateral_ca",
        OpticsKnob::Fisheye => "optics_fisheye",
        OpticsKnob::FisheyeCrop => "optics_crop",
        OpticsKnob::Recon => "optics_recon",
    }
}

/// 控件不可用原因键。
pub(super) const fn lock_key(k: OpticsKnob, s: &Settings) -> Option<&'static str> {
    if s.accessibility.comfort {
        return Some("picture.lock.comfort");
    }
    match k {
        OpticsKnob::Enabled => None,
        _ if !s.optics.enabled => Some("picture.lock.needs_optics"),
        OpticsKnob::Design
        | OpticsKnob::Coating
        | OpticsKnob::Blades
        | OpticsKnob::DistortionK1
        | OpticsKnob::DistortionK2
        | OpticsKnob::MustacheK3
        | OpticsKnob::LateralCa
        | OpticsKnob::Fisheye
            if s.optics.preset_id != 0 =>
        {
            Some("picture.lock.needs_custom_lens")
        }
        OpticsKnob::FisheyeCrop if matches!(s.optics.fisheye, FisheyeKind::None) => {
            Some("picture.lock.needs_fisheye")
        }
        _ => None,
    }
}

/// 滑条范围（分段控件返回 `None`）。
pub(super) const fn range(k: OpticsKnob) -> Option<(f32, f32, f32)> {
    match k {
        OpticsKnob::Enabled
        | OpticsKnob::Coating
        | OpticsKnob::Fisheye
        | OpticsKnob::FisheyeCrop
        | OpticsKnob::Recon => None,
        OpticsKnob::Blur(b) => Some(b.range()),
        OpticsKnob::Preset => Some((0.0, 18.0, 1.0)),
        OpticsKnob::Design => Some((0.0, 14.0, 1.0)),
        OpticsKnob::Blades => Some((5.0, 15.0, 1.0)),
        OpticsKnob::DistortionStrength => Some((0.0, 2.0, 0.05)),
        OpticsKnob::DistortionK1 => Some((-0.6, 0.6, 0.02)),
        OpticsKnob::DistortionK2 => Some((-0.4, 0.4, 0.02)),
        OpticsKnob::MustacheK3 => Some((-0.2, 0.2, 0.01)),
        OpticsKnob::LateralCa => Some((0.0, 0.02, 0.001)),
    }
}

pub(super) fn knob_value(k: OpticsKnob, s: &Settings) -> f32 {
    let prefs = &s.optics;
    match k {
        OpticsKnob::Blur(b) => b.get(prefs),
        OpticsKnob::Preset => f32::from(prefs.preset_id),
        OpticsKnob::Design => prefs.design.index() as f32,
        OpticsKnob::Blades => f32::from(prefs.blades),
        OpticsKnob::DistortionStrength => prefs.distortion_strength,
        OpticsKnob::DistortionK1 => prefs.distortion_k1,
        OpticsKnob::DistortionK2 => prefs.distortion_k2,
        OpticsKnob::MustacheK3 => prefs.mustache_k3,
        OpticsKnob::LateralCa => prefs.lateral_ca,
        _ => 0.0,
    }
}

pub(super) fn set_knob(k: OpticsKnob, v: f32, s: &mut Settings) {
    let prefs = &mut s.optics;
    match k {
        OpticsKnob::Blur(b) => b.set(prefs, v),
        OpticsKnob::Preset => prefs.preset_id = v.round().clamp(0.0, 18.0) as u8,
        OpticsKnob::Design => {
            prefs.design = OpticalDesign::from_index(v.round().clamp(0.0, 14.0) as usize)
        }
        OpticsKnob::Blades => prefs.blades = v.round().clamp(5.0, 15.0) as u8,
        OpticsKnob::DistortionStrength => prefs.distortion_strength = v.clamp(0.0, 2.0),
        OpticsKnob::DistortionK1 => prefs.distortion_k1 = v.clamp(-0.6, 0.6),
        OpticsKnob::DistortionK2 => prefs.distortion_k2 = v.clamp(-0.4, 0.4),
        OpticsKnob::MustacheK3 => prefs.mustache_k3 = v.clamp(-0.2, 0.2),
        OpticsKnob::LateralCa => prefs.lateral_ca = v.clamp(0.0, 0.02),
        _ => {}
    }
}

/// 分段控件选项与下标。
pub(super) fn choices(k: OpticsKnob, s: &Settings) -> Option<(&'static [&'static str], usize)> {
    let prefs = &s.optics;
    match k {
        OpticsKnob::Enabled => Some((&BOOL_KEYS, usize::from(prefs.enabled))),
        OpticsKnob::Coating => Some((
            &COATING_KEYS,
            COATINGS
                .iter()
                .position(|item| *item == prefs.coating)
                .unwrap_or(2),
        )),
        OpticsKnob::Fisheye => Some((
            &FISHEYE_KEYS,
            FISHEYES
                .iter()
                .position(|item| *item == prefs.fisheye)
                .unwrap_or(0),
        )),
        OpticsKnob::FisheyeCrop => Some((
            &CROP_KEYS,
            CROPS
                .iter()
                .position(|item| *item == prefs.fisheye_crop)
                .unwrap_or(0),
        )),
        OpticsKnob::Recon => Some((
            &RECON_KEYS,
            RECONS
                .iter()
                .position(|item| *item == prefs.recon)
                .unwrap_or(0),
        )),
        _ => None,
    }
}

/// 写入分段控件选中项。
pub(super) fn choose(k: OpticsKnob, n: usize, s: &mut Settings) {
    let prefs = &mut s.optics;
    match k {
        OpticsKnob::Enabled => prefs.enabled = n > 0,
        OpticsKnob::Coating => prefs.coating = COATINGS[n.min(4)],
        OpticsKnob::Fisheye => prefs.fisheye = FISHEYES[n.min(2)],
        OpticsKnob::FisheyeCrop => prefs.fisheye_crop = CROPS[n.min(1)],
        OpticsKnob::Recon => prefs.recon = RECONS[n.min(2)],
        _ => {}
    }
}

pub(super) fn value_text(k: OpticsKnob, s: &Settings) -> String {
    let prefs = &s.optics;
    match k {
        OpticsKnob::Blur(b) => format!("{:.0}%", b.get(prefs) * 100.),
        OpticsKnob::Preset => tr(&format!("picture.optics.preset.{}", prefs.preset_id)),
        OpticsKnob::Design => tr(&format!("picture.optics.design.{}", prefs.design.index())),
        OpticsKnob::Blades => format!("{}", prefs.blades),
        OpticsKnob::DistortionStrength => {
            format!("{}%", (prefs.distortion_strength * 100.0).round())
        }
        OpticsKnob::DistortionK1 => format!("{:+.2}", prefs.distortion_k1),
        OpticsKnob::DistortionK2 => format!("{:+.2}", prefs.distortion_k2),
        OpticsKnob::MustacheK3 => format!("{:+.2}", prefs.mustache_k3),
        OpticsKnob::LateralCa => format!("{:.3}", prefs.lateral_ca),
        _ => String::new(),
    }
}

/// 重置光学镜头配置为默认关闭态。
pub(super) fn reset(s: &mut Settings) {
    s.optics = OpticalLensPrefs::default();
}
