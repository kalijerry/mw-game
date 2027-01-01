//! 画面风格（Look）：10 档独立预设、9 项自定义调色、浦肯野暗视偏移、雾化泛光、
//! HDR 显示模式、自适应锐化（CAS）、胶片颗粒与 `.cube` 3D LUT。

pub(crate) mod cube;
mod pass;
pub(crate) mod presets;

pub use cube::{CubeLut, CubeLutError, MAX_LUT_BYTES, MAX_LUT_DIM};
pub(crate) use pass::LookPass;
#[cfg(test)]
pub(crate) use pass::SOURCE;
pub use presets::{preset_params, LookPreset, LookPresetId, PRESETS};

/// HDR 显示输出模式。默认 SDR，与原有五档画面逐像素一致。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HdrMode {
    #[default]
    Sdr,
    Hdr400,
    Hdr1000,
}

impl HdrMode {
    pub const fn as_f32(self) -> f32 {
        match self {
            Self::Sdr => 0.0,
            Self::Hdr400 => 1.0,
            Self::Hdr1000 => 2.0,
        }
    }
}

/// 9 项调色参数。默认值为中性恒等变换。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookParams {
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

impl Default for LookParams {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

impl LookParams {
    pub const NEUTRAL: Self = Self {
        contrast: 1.0,
        saturation: 1.0,
        vibrance: 0.0,
        temperature: 0.0,
        tint: 0.0,
        shoulder: 0.0,
        shadow_lift: 0.0,
        split_warmth: 0.0,
        bleach: 0.0,
    };

    pub fn clamped(self) -> Self {
        let fin = |v: f32, lo: f32, hi: f32, or: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                or
            }
        };
        Self {
            contrast: fin(self.contrast, 0.5, 1.8, 1.0),
            saturation: fin(self.saturation, 0.0, 2.0, 1.0),
            vibrance: fin(self.vibrance, -1.0, 1.0, 0.0),
            temperature: fin(self.temperature, -1.0, 1.0, 0.0),
            tint: fin(self.tint, -1.0, 1.0, 0.0),
            shoulder: fin(self.shoulder, -0.5, 0.5, 0.0),
            shadow_lift: fin(self.shadow_lift, -0.5, 0.5, 0.0),
            split_warmth: fin(self.split_warmth, -1.0, 1.0, 0.0),
            bleach: fin(self.bleach, 0.0, 1.0, 0.0),
        }
    }

    pub fn is_neutral(self) -> bool {
        let n = Self::NEUTRAL;
        (self.contrast - n.contrast).abs() < 1e-4
            && (self.saturation - n.saturation).abs() < 1e-4
            && self.vibrance.abs() < 1e-4
            && self.temperature.abs() < 1e-4
            && self.tint.abs() < 1e-4
            && self.shoulder.abs() < 1e-4
            && self.shadow_lift.abs() < 1e-4
            && self.split_warmth.abs() < 1e-4
            && self.bleach.abs() < 1e-4
    }
}

/// 画面风格与后处理扩展设置。完全独立于画质档位，默认中性且零额外通道开销。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookSettings {
    pub grade: super::grade::GradeSettings,
    pub preset: LookPresetId,
    pub strength: f32,
    pub custom: LookParams,
    pub purkinje: f32,
    pub bloomy_fog: f32,
    pub hdr_mode: HdrMode,
    pub cas_sharpness: f32,
    pub film_grain: f32,
    pub lut_strength: f32,
}

impl Default for LookSettings {
    fn default() -> Self {
        Self {
            grade: Default::default(),
            preset: LookPresetId::Natural,
            strength: 1.0,
            custom: LookParams::NEUTRAL,
            purkinje: 0.0,
            bloomy_fog: 0.0,
            hdr_mode: HdrMode::Sdr,
            cas_sharpness: 0.0,
            film_grain: 0.0,
            lut_strength: 0.0,
        }
    }
}

impl LookSettings {
    pub fn clamped(self) -> Self {
        let fin = |v: f32, lo: f32, hi: f32, or: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                or
            }
        };
        Self {
            grade: self.grade,
            preset: self.preset,
            strength: fin(self.strength, 0.0, 1.0, 1.0),
            custom: self.custom.clamped(),
            purkinje: fin(self.purkinje, 0.0, 1.0, 0.0),
            bloomy_fog: fin(self.bloomy_fog, 0.0, 1.0, 0.0),
            hdr_mode: self.hdr_mode,
            cas_sharpness: fin(self.cas_sharpness, 0.0, 1.0, 0.0),
            film_grain: fin(self.film_grain, 0.0, 1.0, 0.0),
            lut_strength: fin(self.lut_strength, 0.0, 1.0, 0.0),
        }
    }

    pub fn effective_params(&self) -> LookParams {
        match self.preset {
            LookPresetId::Custom => self.custom.clamped(),
            preset => preset_params(preset),
        }
    }

    /// 是否完全处于中性关闭态（此时不建 `LookPass`，直接走原 `post.wgsl` 合成）。
    pub fn is_neutral(&self) -> bool {
        let s = self.clamped();
        let look_off = s.strength <= 1e-4 || s.effective_params().is_neutral();
        look_off
            && s.purkinje <= 1e-4
            && s.bloomy_fog <= 1e-4
            && s.hdr_mode == HdrMode::Sdr
            && s.cas_sharpness <= 1e-4
            && s.film_grain <= 1e-4
            && s.lut_strength <= 1e-4
            && s.grade.mask() == 0
    }
}

#[cfg(test)]
pub(super) mod tests;
