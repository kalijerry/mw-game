//! 独立画面风格（Look）配置数据：10 档原创预设、9 项自定义调色、浦肯野夜视、
//! 雾化泛光、HDR 显示模式、CAS 锐化、胶片颗粒与 `.cube` 3D LUT 路径/强度。

use serde::{Deserialize, Serialize};

/// 10 档原创 Look 预设（固定下标 0–9）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LookPresetId {
    #[default]
    Natural,
    CrispBright,
    ClearDay,
    SummerSky,
    GoldenDusk,
    CinemaTeal,
    SilverBleach,
    CrossProcess,
    VividReadable,
    Custom,
}

impl LookPresetId {
    /// 全部 10 档预设（下标对应语言键 `picture.look.preset.<idx>`）。
    pub const ALL: [Self; 10] = [
        Self::Natural,
        Self::CrispBright,
        Self::ClearDay,
        Self::SummerSky,
        Self::GoldenDusk,
        Self::CinemaTeal,
        Self::SilverBleach,
        Self::CrossProcess,
        Self::VividReadable,
        Self::Custom,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|item| *item == self).unwrap_or(0)
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(Self::Natural)
    }
}

/// HDR 显示适配模式。默认 `Sdr`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HdrMode {
    #[default]
    Sdr,
    Hdr400,
    Hdr1000,
}

/// 9 项自定义 Look 调色参数。默认中性恒等变换。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookCustomPrefs {
    pub contrast: f32,
    pub saturation: f32,
    pub vibrance: f32,
    pub temperature: f32,
    pub tint: f32,
    pub shoulder: f32,
    pub shadow_lift: f32,
    pub split_warmth: f32,
    pub bleach: f32,
}

impl Default for LookCustomPrefs {
    fn default() -> Self {
        Self {
            contrast: 1.0,
            saturation: 1.0,
            vibrance: 0.0,
            temperature: 0.0,
            tint: 0.0,
            shoulder: 0.0,
            shadow_lift: 0.0,
            split_warmth: 0.0,
            bleach: 0.0,
        }
    }
}

impl LookCustomPrefs {
    fn is_neutral(&self) -> bool {
        (self.contrast - 1.0).abs() < 1e-4
            && (self.saturation - 1.0).abs() < 1e-4
            && self.vibrance.abs() < 1e-4
            && self.temperature.abs() < 1e-4
            && self.tint.abs() < 1e-4
            && self.shoulder.abs() < 1e-4
            && self.shadow_lift.abs() < 1e-4
            && self.split_warmth.abs() < 1e-4
            && self.bleach.abs() < 1e-4
    }

    fn clamp(&mut self) {
        let fin = |v: f32, lo: f32, hi: f32, or: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                or
            }
        };
        self.contrast = fin(self.contrast, 0.5, 1.8, 1.0);
        self.saturation = fin(self.saturation, 0.0, 2.0, 1.0);
        self.vibrance = fin(self.vibrance, -1.0, 1.0, 0.0);
        self.temperature = fin(self.temperature, -1.0, 1.0, 0.0);
        self.tint = fin(self.tint, -1.0, 1.0, 0.0);
        self.shoulder = fin(self.shoulder, -0.5, 0.5, 0.0);
        self.shadow_lift = fin(self.shadow_lift, -0.5, 0.5, 0.0);
        self.split_warmth = fin(self.split_warmth, -1.0, 1.0, 0.0);
        self.bleach = fin(self.bleach, 0.0, 1.0, 0.0);
    }
}

/// 存盘的独立画面风格设置。默认完全中性，五档默认画面逐像素不变且零额外开销。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookPrefs {
    pub grade: super::GradePrefs,
    pub preset: LookPresetId,
    pub strength: f32,
    pub custom: LookCustomPrefs,
    pub purkinje: f32,
    pub bloomy_fog: f32,
    pub hdr_mode: HdrMode,
    pub cas_sharpness: f32,
    pub film_grain: f32,
    pub lut_strength: f32,
    pub lut_path: String,
}

impl Default for LookPrefs {
    fn default() -> Self {
        Self {
            grade: Default::default(),
            preset: LookPresetId::Natural,
            strength: 1.0,
            custom: LookCustomPrefs::default(),
            purkinje: 0.0,
            bloomy_fog: 0.0,
            hdr_mode: HdrMode::Sdr,
            cas_sharpness: 0.0,
            film_grain: 0.0,
            lut_strength: 0.0,
            lut_path: String::new(),
        }
    }
}

impl LookPrefs {
    /// 是否处于默认中性关闭态。
    pub fn is_neutral(&self) -> bool {
        let look_off = self.strength <= 1e-4
            || matches!(self.preset, LookPresetId::Natural)
            || (matches!(self.preset, LookPresetId::Custom) && self.custom.is_neutral());
        look_off
            && self.purkinje <= 1e-4
            && self.bloomy_fog <= 1e-4
            && self.hdr_mode == HdrMode::Sdr
            && self.cas_sharpness <= 1e-4
            && self.film_grain <= 1e-4
            && self.lut_strength <= 1e-4
            && self.grade.is_neutral()
    }

    pub(in super::super) fn clamp(&mut self) {
        let fin = |v: f32, lo: f32, hi: f32, or: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                or
            }
        };
        self.strength = fin(self.strength, 0.0, 1.0, 1.0);
        self.custom.clamp();
        self.grade.clamp();
        self.purkinje = fin(self.purkinje, 0.0, 1.0, 0.0);
        self.bloomy_fog = fin(self.bloomy_fog, 0.0, 1.0, 0.0);
        self.cas_sharpness = fin(self.cas_sharpness, 0.0, 1.0, 0.0);
        self.film_grain = fin(self.film_grain, 0.0, 1.0, 0.0);
        self.lut_strength = fin(self.lut_strength, 0.0, 1.0, 0.0);
        self.lut_path = self.lut_path.trim().to_owned();
    }
}
