//! 曝光、光晕、景深、对焦、虚化量和暗角的设置。实现在后处理里。
use super::{LensSettings, LensSpec};
use crate::camera_opt::{CameraExposure, ExposureMode, MeterMode};
use crate::caps::{Channel, Channels};
use crate::DepthBlur;

/// 怎么定曝光。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Metering {
    /// 按画面亮度慢慢调。
    #[default]
    Auto,
    /// 停在现在的倍率上。
    Locked,
}

/// 基本的镜头设置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basic {
    /// 怎么定曝光。
    pub metering: Metering,
    /// 曝光补偿，单位是档，加 1 亮一倍。
    pub exposure: f32,
    /// 光晕强度，1 是原有强度，0 关闭。关掉不影响测光。
    pub glow: f32,
    /// 景深虚哪些东西。
    pub depth_of_field: DepthBlur,
    /// 对焦距离，格。`None` 是对准画面中间。
    pub focus_distance: Option<f32>,
    /// 虚化量，1 是原有强度。
    pub blur_amount: f32,
    /// 暗角，0 到 1。
    pub vignette: f32,
    /// 物理相机曝光三角、测光模式、直方图与 ND/C-PL 滤镜。
    pub camera: CameraExposure,
}

impl Default for Basic {
    fn default() -> Self {
        Self {
            metering: Metering::Auto,
            exposure: 0.,
            glow: 0.,
            depth_of_field: DepthBlur::Off,
            focus_distance: None,
            blur_amount: 1.,
            vignette: 0.,
            camera: CameraExposure::default(),
        }
    }
}

const LINEAR: Channels = Channels::of(&[Channel::LinearColor]);
const FOCUS: Channels = Channels::of(&[Channel::LinearColor, Channel::Depth]);

fn blurs(s: &LensSettings) -> bool {
    s.basic.depth_of_field != DepthBlur::Off
}

/// 这一组各项的说明。实现见后处理。
pub const SPECS: [LensSpec; 12] = [
    LensSpec {
        on: |s| s.basic.exposure != 0.,
        ready: true,
        ..LensSpec::planned("exposure_compensation", LINEAR)
    },
    LensSpec {
        on: |s| s.basic.glow > 0.,
        ready: true,
        ..LensSpec::planned("glow_strength", LINEAR)
    },
    LensSpec {
        on: blurs,
        ready: true,
        ..LensSpec::planned("depth_of_field", FOCUS)
    },
    LensSpec {
        on: |s| s.basic.focus_distance.is_some(),
        first: Some(("depth_of_field", blurs)),
        ready: true,
        ..LensSpec::planned("focus_distance", FOCUS)
    },
    LensSpec {
        on: |s| s.basic.blur_amount != 1.,
        first: Some(("depth_of_field", blurs)),
        ready: true,
        ..LensSpec::planned("blur_amount", FOCUS)
    },
    LensSpec {
        on: |s| s.basic.vignette > 0.,
        ready: true,
        ..LensSpec::planned("vignette", Channels::NONE)
    },
    LensSpec {
        on: |s| s.quality != LensSettings::default().quality,
        ready: true,
        ..LensSpec::planned("lens_quality", Channels::NONE)
    },
    LensSpec {
        on: |s| s.basic.camera.mode != ExposureMode::Auto,
        ready: true,
        ..LensSpec::planned("camera_exposure", LINEAR)
    },
    LensSpec {
        on: |s| s.basic.camera.meter != MeterMode::Evaluative || s.basic.camera.histogram,
        ready: true,
        ..LensSpec::planned("camera_metering", LINEAR)
    },
    LensSpec {
        on: |s| s.basic.camera.nd_stops > 0,
        ready: true,
        ..LensSpec::planned("camera_nd_filter", LINEAR)
    },
    LensSpec {
        on: |s| s.basic.camera.cpl_enabled,
        ready: true,
        ..LensSpec::planned("camera_cpl_filter", Channels::NONE)
    },
    LensSpec {
        on: |s| !s.look.is_neutral(),
        ready: true,
        ..LensSpec::planned("look_style", LINEAR)
    },
];
