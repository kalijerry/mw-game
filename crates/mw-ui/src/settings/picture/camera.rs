//! 物理相机设置数据（存盘中性默认值，与画质预设、光影包和镜头风格正交）。

use serde::{Deserialize, Serialize};

/// 物理相机曝光模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExposureMode {
    /// 自动曲线（默认，保证最低到最高五档画面逐像素不变）。
    #[default]
    Auto,
    /// 手动曝光（M）。
    Manual,
    /// 程序自动（P）。
    Program,
    /// 光圈优先（A）。
    Aperture,
    /// 快门优先（S）。
    Shutter,
}

/// 测光区域模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeterMode {
    /// 评价测光（默认）。
    #[default]
    Evaluative,
    /// 平均测光。
    Average,
    /// 中央重点测光。
    CenterWeighted,
    /// 局部测光。
    Partial,
    /// 点测光。
    Spot,
    /// 高光重点测光。
    HighlightWeighted,
}

/// 积分只影响场景颜色，不修改测光或光圈。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShutterMode {
    #[default]
    Off,
    Motion,
    Long,
}

impl super::super::Settings {
    pub fn shown_shutter(&self) -> ShutterMode {
        if self.accessibility.comfort {
            ShutterMode::Off
        } else {
            self.camera.integration
        }
    }
}

/// 物理相机曝光三角、测光与光学滤镜偏好。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraPrefs {
    /// 曝光模式。
    pub exposure_mode: ExposureMode,
    /// 光圈 f 值（1.0–32.0）。
    pub aperture: f32,
    /// 快门时间，秒（1/8000–30.0）。
    pub shutter: f32,
    pub integration: ShutterMode,
    /// 感光度 ISO（25–102400）。
    pub iso: f32,
    /// 是否启用自动 ISO。
    pub auto_iso: bool,
    /// 自动 ISO 上限（100–102400）。
    pub auto_iso_max: f32,
    /// 自动曝光最低快门阈值，秒（1/4000–30.0）。
    pub min_shutter: f32,
    /// 测光区域模式。
    pub meter_mode: MeterMode,
    /// 是否启用直方图截尾测光。
    pub histogram_metering: bool,
    /// 右上角显示拍照直方图，不改变测光算法。
    pub photo_histogram: bool,
    /// ND 减光滤镜档数（0–20，0 为关闭）。
    pub nd_stops: u8,
    /// 是否启用圆偏振镜（C-PL）。
    pub cpl_enabled: bool,
    /// 圆偏振镜旋转角度，度（0–180）。
    pub cpl_angle_deg: f32,
}

impl Default for CameraPrefs {
    fn default() -> Self {
        Self {
            exposure_mode: ExposureMode::Auto,
            aperture: 4.0,
            shutter: 1.0 / 125.0,
            integration: ShutterMode::Off,
            iso: 100.0,
            auto_iso: false,
            auto_iso_max: 6400.0,
            min_shutter: 1.0 / 60.0,
            meter_mode: MeterMode::Evaluative,
            histogram_metering: false,
            photo_histogram: false,
            nd_stops: 0,
            cpl_enabled: false,
            cpl_angle_deg: 90.0,
        }
    }
}

impl CameraPrefs {
    /// 是否处于完全中性状态。
    pub fn is_neutral(&self) -> bool {
        self.integration == ShutterMode::Off
            && self.exposure_mode == ExposureMode::Auto
            && self.meter_mode == MeterMode::Evaluative
            && !self.histogram_metering
            && self.nd_stops == 0
            && !self.cpl_enabled
    }

    pub(in super::super) fn clamp(&mut self) {
        let finite = |v: f32, lo: f32, hi: f32, or: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                or
            }
        };
        let d = Self::default();
        self.aperture = finite(self.aperture, 1.0, 32.0, d.aperture);
        self.shutter = finite(self.shutter, 1.0 / 8000.0, 30.0, d.shutter);
        self.iso = finite(self.iso, 25.0, 102400.0, d.iso);
        self.auto_iso_max = finite(self.auto_iso_max, 100.0, 102400.0, d.auto_iso_max);
        self.min_shutter = finite(self.min_shutter, 1.0 / 4000.0, 30.0, d.min_shutter);
        self.nd_stops = self.nd_stops.min(20);
        self.cpl_angle_deg = finite(self.cpl_angle_deg, 0.0, 180.0, d.cpl_angle_deg);
    }
}
