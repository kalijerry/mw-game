//! 10 档原创 Look 预设（9 档内置风格 + 1 档自定义 9 项参数），完全独立于画质预设。

use super::LookParams;

/// 固定下标 0–9 的 Look 预设标识。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum LookPresetId {
    #[default]
    Natural = 0,
    CrispBright = 1,
    ClearDay = 2,
    SummerSky = 3,
    GoldenDusk = 4,
    CinemaTeal = 5,
    SilverBleach = 6,
    CrossProcess = 7,
    VividReadable = 8,
    Custom = 9,
}

impl LookPresetId {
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

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Natural,
            1 => Self::CrispBright,
            2 => Self::ClearDay,
            3 => Self::SummerSky,
            4 => Self::GoldenDusk,
            5 => Self::CinemaTeal,
            6 => Self::SilverBleach,
            7 => Self::CrossProcess,
            8 => Self::VividReadable,
            _ => Self::Custom,
        }
    }
}

/// 单个原创 Look 预设的说明与 9 项基础参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookPreset {
    pub id: LookPresetId,
    pub key: &'static str,
    pub params: LookParams,
}

/// 10 档原创 Look 预设表（不含任何第三方胶片或品牌名称）。
pub const PRESETS: [LookPreset; 10] = [
    LookPreset {
        id: LookPresetId::Natural,
        key: "natural",
        params: LookParams::NEUTRAL,
    },
    LookPreset {
        id: LookPresetId::CrispBright,
        key: "crisp_bright",
        params: LookParams {
            contrast: 1.08,
            saturation: 1.06,
            vibrance: 0.12,
            temperature: 0.02,
            tint: 0.0,
            shoulder: 0.12,
            shadow_lift: 0.08,
            split_warmth: 0.05,
            bleach: 0.0,
        },
    },
    LookPreset {
        id: LookPresetId::ClearDay,
        key: "clear_day",
        params: LookParams {
            contrast: 1.06,
            saturation: 1.08,
            vibrance: 0.18,
            temperature: -0.06,
            tint: -0.02,
            shoulder: 0.08,
            shadow_lift: 0.04,
            split_warmth: 0.0,
            bleach: 0.0,
        },
    },
    LookPreset {
        id: LookPresetId::SummerSky,
        key: "summer_sky",
        params: LookParams {
            contrast: 1.12,
            saturation: 1.18,
            vibrance: 0.25,
            temperature: 0.08,
            tint: -0.04,
            shoulder: 0.15,
            shadow_lift: 0.06,
            split_warmth: 0.12,
            bleach: 0.0,
        },
    },
    LookPreset {
        id: LookPresetId::GoldenDusk,
        key: "golden_dusk",
        params: LookParams {
            contrast: 1.10,
            saturation: 1.14,
            vibrance: 0.14,
            temperature: 0.34,
            tint: 0.06,
            shoulder: 0.22,
            shadow_lift: 0.05,
            split_warmth: 0.26,
            bleach: 0.0,
        },
    },
    LookPreset {
        id: LookPresetId::CinemaTeal,
        key: "cinema_teal",
        params: LookParams {
            contrast: 1.16,
            saturation: 1.04,
            vibrance: 0.08,
            temperature: 0.04,
            tint: -0.03,
            shoulder: 0.18,
            shadow_lift: -0.04,
            split_warmth: 0.62,
            bleach: 0.0,
        },
    },
    LookPreset {
        id: LookPresetId::SilverBleach,
        key: "silver_bleach",
        params: LookParams {
            contrast: 1.28,
            saturation: 0.72,
            vibrance: -0.10,
            temperature: -0.04,
            tint: 0.0,
            shoulder: 0.20,
            shadow_lift: -0.08,
            split_warmth: 0.08,
            bleach: 0.58,
        },
    },
    LookPreset {
        id: LookPresetId::CrossProcess,
        key: "cross_process",
        params: LookParams {
            contrast: 1.22,
            saturation: 1.24,
            vibrance: 0.20,
            temperature: -0.10,
            tint: -0.16,
            shoulder: -0.08,
            shadow_lift: 0.10,
            split_warmth: -0.45,
            bleach: 0.0,
        },
    },
    LookPreset {
        id: LookPresetId::VividReadable,
        key: "vivid_readable",
        params: LookParams {
            contrast: 1.14,
            saturation: 1.28,
            vibrance: 0.35,
            temperature: 0.0,
            tint: 0.0,
            shoulder: 0.05,
            shadow_lift: 0.14,
            split_warmth: 0.0,
            bleach: 0.0,
        },
    },
    LookPreset {
        id: LookPresetId::Custom,
        key: "custom",
        params: LookParams::NEUTRAL,
    },
];

/// 按标识读取预设的 9 项参数。
pub const fn preset_params(id: LookPresetId) -> LookParams {
    PRESETS[id.index()].params
}
