//! 物理相机设置子页：M/P/A/S 曝光三角、6 种测光与直方图曝光、ND 与圆偏振滤镜。

use super::picture::{Group, Knob, Pic};
use super::picture_shutter;
use super::tabs::Cell;
use crate::i18n::tr;
use crate::settings::picture::{CameraPrefs, ExposureMode, MeterMode};
use crate::settings::Settings;

/// 物理相机子页控件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraKnob {
    /// 曝光模式（Auto/M/P/A/S）。
    ExposureMode,
    /// 光圈 f 值。
    Aperture,
    /// 快门速度。
    Shutter,
    Integration,
    /// 感光度 ISO。
    Iso,
    /// 自动 ISO 开关。
    AutoIso,
    /// 自动 ISO 上限。
    AutoIsoMax,
    /// 最低快门阈值。
    MinShutter,
    /// 测光区域模式（6 种）。
    MeterMode,
    /// 直方图截尾自动测光开关。
    HistogramMetering,
    PhotoHistogram,
    /// ND 减光滤镜档数（0–20）。
    NdStops,
    /// 圆偏振镜（C-PL）开关。
    CplEnabled,
    /// 圆偏振镜旋转角度（0–180°）。
    CplAngle,
}

const fn cam(k: CameraKnob) -> Cell {
    Cell::Pic(Pic::Knob(Knob::Camera(k)))
}

/// 物理相机子页控件清单。
pub(super) const CAMERA_CELLS: &[Cell] = &[
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Reset(Group::Camera)),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    cam(CameraKnob::ExposureMode),
    Cell::Pic(Pic::Knob(Knob::Exposure)),
    cam(CameraKnob::Aperture),
    cam(CameraKnob::Shutter),
    cam(CameraKnob::Iso),
    cam(CameraKnob::AutoIso),
    cam(CameraKnob::AutoIsoMax),
    cam(CameraKnob::MinShutter),
    cam(CameraKnob::MeterMode),
    cam(CameraKnob::HistogramMetering),
    cam(CameraKnob::NdStops),
    cam(CameraKnob::CplEnabled),
    cam(CameraKnob::CplAngle),
    cam(CameraKnob::Integration),
    cam(CameraKnob::PhotoHistogram),
];

const EXPOSURE_MODES: [ExposureMode; 5] = [
    ExposureMode::Auto,
    ExposureMode::Manual,
    ExposureMode::Program,
    ExposureMode::Aperture,
    ExposureMode::Shutter,
];

const EXPOSURE_KEYS: [&str; 5] = [
    "picture.camera.mode.auto",
    "picture.camera.mode.manual",
    "picture.camera.mode.program",
    "picture.camera.mode.aperture",
    "picture.camera.mode.shutter",
];

const METER_MODES: [MeterMode; 6] = [
    MeterMode::Evaluative,
    MeterMode::Average,
    MeterMode::CenterWeighted,
    MeterMode::Partial,
    MeterMode::Spot,
    MeterMode::HighlightWeighted,
];

const METER_KEYS: [&str; 6] = [
    "picture.camera.meter.evaluative",
    "picture.camera.meter.average",
    "picture.camera.meter.center",
    "picture.camera.meter.partial",
    "picture.camera.meter.spot",
    "picture.camera.meter.highlight",
];

const BOOL_KEYS: [&str; 2] = ["picture.camera.off", "picture.camera.on"];

/// 物理相机子页内部的分区标题（不匹配主画面页已有入口）。
pub(super) const fn header(pic: Pic) -> Option<&'static str> {
    match pic {
        Pic::Knob(Knob::Camera(CameraKnob::Integration)) => Some("picture.group.shutter"),
        Pic::Knob(Knob::Camera(CameraKnob::ExposureMode)) => Some("picture.group.camera_exposure"),
        Pic::Knob(Knob::Camera(CameraKnob::MeterMode)) => Some("picture.group.camera_metering"),
        Pic::Knob(Knob::Camera(CameraKnob::NdStops)) => Some("picture.group.camera_filters"),
        _ => None,
    }
}

/// 控件名后缀（拼接在 `picture.name.` 与 `picture.desc.` 后）。
pub(super) const fn name(k: CameraKnob) -> &'static str {
    match k {
        CameraKnob::ExposureMode => "camera_mode",
        CameraKnob::Aperture => "camera_aperture",
        CameraKnob::Shutter => "camera_shutter",
        CameraKnob::Integration => "shutter_mode",
        CameraKnob::Iso => "camera_iso",
        CameraKnob::AutoIso => "camera_auto_iso",
        CameraKnob::AutoIsoMax => "camera_auto_iso_max",
        CameraKnob::MinShutter => "camera_min_shutter",
        CameraKnob::MeterMode => "camera_meter",
        CameraKnob::HistogramMetering => "camera_histogram",
        CameraKnob::PhotoHistogram => "photo_histogram",
        CameraKnob::NdStops => "camera_nd",
        CameraKnob::CplEnabled => "camera_cpl",
        CameraKnob::CplAngle => "camera_cpl_angle",
    }
}

/// 控件不可用时的原因键。
pub(super) const fn lock_key(k: CameraKnob, s: &Settings) -> Option<&'static str> {
    match k {
        CameraKnob::Integration if s.accessibility.comfort => Some("picture.lock.comfort"),
        CameraKnob::AutoIsoMax if !s.camera.auto_iso => Some("picture.lock.needs_auto_iso"),
        CameraKnob::CplAngle if !s.camera.cpl_enabled => Some("picture.lock.needs_cpl"),
        _ => None,
    }
}

/// 滑条范围（对数档位或线性数值）；分段控件返回 `None`。
pub(super) const fn range(k: CameraKnob) -> Option<(f32, f32, f32)> {
    match k {
        CameraKnob::ExposureMode
        | CameraKnob::AutoIso
        | CameraKnob::MeterMode
        | CameraKnob::PhotoHistogram
        | CameraKnob::HistogramMetering
        | CameraKnob::Integration
        | CameraKnob::CplEnabled => None,
        CameraKnob::Aperture => Some((0.0, 5.0, 0.25)),
        CameraKnob::Shutter => Some((-13.0, 5.0, 0.5)),
        CameraKnob::Iso => Some((0.0, 12.0, 0.5)),
        CameraKnob::AutoIsoMax => Some((0.0, 10.0, 0.5)),
        CameraKnob::MinShutter => Some((-12.0, 5.0, 0.5)),
        CameraKnob::NdStops => Some((0.0, 20.0, 1.0)),
        CameraKnob::CplAngle => Some((0.0, 180.0, 5.0)),
    }
}

/// 读取滑条值（转换为滑条坐标系）。
pub(super) fn knob_value(k: CameraKnob, s: &Settings) -> f32 {
    let c = &s.camera;
    match k {
        CameraKnob::Aperture => c.aperture.max(1.0).log2(),
        CameraKnob::Shutter => c.shutter.max(1.0 / 8192.0).log2(),
        CameraKnob::Iso => (c.iso / 25.0).max(1.0).log2(),
        CameraKnob::AutoIsoMax => (c.auto_iso_max / 100.0).max(1.0).log2(),
        CameraKnob::MinShutter => c.min_shutter.max(1.0 / 4096.0).log2(),
        CameraKnob::NdStops => f32::from(c.nd_stops),
        CameraKnob::CplAngle => c.cpl_angle_deg,
        _ => 0.0,
    }
}

/// 写入滑条值。
pub(super) fn set_knob(k: CameraKnob, v: f32, s: &mut Settings) {
    let c = &mut s.camera;
    match k {
        CameraKnob::Aperture => c.aperture = v.exp2().clamp(1.0, 32.0),
        CameraKnob::Shutter => c.shutter = v.exp2().clamp(1.0 / 8000.0, 30.0),
        CameraKnob::Iso => c.iso = (25.0 * v.exp2()).clamp(25.0, 102400.0),
        CameraKnob::AutoIsoMax => c.auto_iso_max = (100.0 * v.exp2()).clamp(100.0, 102400.0),
        CameraKnob::MinShutter => c.min_shutter = v.exp2().clamp(1.0 / 4000.0, 30.0),
        CameraKnob::NdStops => c.nd_stops = v.round().clamp(0.0, 20.0) as u8,
        CameraKnob::CplAngle => c.cpl_angle_deg = v.clamp(0.0, 180.0),
        _ => {}
    }
}

/// 分段控件选项键与当前下标。
pub(super) fn choices(k: CameraKnob, s: &Settings) -> Option<(&'static [&'static str], usize)> {
    let prefs = &s.camera;
    match k {
        CameraKnob::Integration => Some(picture_shutter::choices(prefs.integration)),
        CameraKnob::ExposureMode => Some((
            &EXPOSURE_KEYS,
            EXPOSURE_MODES
                .iter()
                .position(|mode| *mode == prefs.exposure_mode)
                .unwrap_or(0),
        )),
        CameraKnob::MeterMode => Some((
            &METER_KEYS,
            METER_MODES
                .iter()
                .position(|mode| *mode == prefs.meter_mode)
                .unwrap_or(0),
        )),
        CameraKnob::AutoIso => Some((&BOOL_KEYS, usize::from(prefs.auto_iso))),
        CameraKnob::PhotoHistogram => Some((&BOOL_KEYS, usize::from(prefs.photo_histogram))),
        CameraKnob::HistogramMetering => Some((&BOOL_KEYS, usize::from(prefs.histogram_metering))),
        CameraKnob::CplEnabled => Some((&BOOL_KEYS, usize::from(prefs.cpl_enabled))),
        _ => None,
    }
}

/// 写入分段控件选中项。
pub(super) fn choose(k: CameraKnob, n: usize, s: &mut Settings) {
    let c = &mut s.camera;
    match k {
        CameraKnob::Integration => c.integration = picture_shutter::mode(n),
        CameraKnob::ExposureMode => c.exposure_mode = EXPOSURE_MODES[n.min(4)],
        CameraKnob::MeterMode => c.meter_mode = METER_MODES[n.min(5)],
        CameraKnob::AutoIso => c.auto_iso = n > 0,
        CameraKnob::PhotoHistogram => c.photo_histogram = n > 0,
        CameraKnob::HistogramMetering => c.histogram_metering = n > 0,
        CameraKnob::CplEnabled => c.cpl_enabled = n > 0,
        _ => {}
    }
}

fn format_shutter(sec: f32) -> String {
    if sec >= 0.75 {
        format!("{sec:.1}s")
    } else {
        format!("1/{}", (1.0 / sec.max(1.0 / 8000.0)).round() as u32)
    }
}

/// 读数文字。
pub(super) fn value_text(k: CameraKnob, s: &Settings) -> String {
    let c = &s.camera;
    match k {
        CameraKnob::Aperture => format!("f/{:.1}", c.aperture),
        CameraKnob::Shutter => format_shutter(c.shutter),
        CameraKnob::Iso => format!("ISO {}", c.iso.round() as u32),
        CameraKnob::AutoIsoMax => format!("ISO {}", c.auto_iso_max.round() as u32),
        CameraKnob::MinShutter => format_shutter(c.min_shutter),
        CameraKnob::NdStops if c.nd_stops == 0 => tr("picture.camera.off"),
        CameraKnob::NdStops => format!("ND {} EV", c.nd_stops),
        CameraKnob::CplAngle => format!("{}°", c.cpl_angle_deg.round() as u32),
        _ => String::new(),
    }
}

/// 重置物理相机参数为中性默认值。
pub(super) fn reset(s: &mut Settings) {
    s.camera = CameraPrefs::default();
}
