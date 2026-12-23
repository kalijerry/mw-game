//! 空间音频渲染模式。存盘使用稳定字符串键，未知值回退到自动模式。

use serde::{Deserialize, Serialize};

/// 空间音频渲染模式，供玩家在设置页“声音”页签切换。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum SpatialAudioMode {
    /// 自动：双声道设备采用双耳渲染，多声道设备采用环绕渲染。
    #[default]
    Auto,
    /// 双耳三维渲染，适合耳机聆听。
    Binaural,
    /// 多声道环绕（如 4.0 / 5.1 / 7.1）。
    Surround,
    /// 经典立体声。
    Stereo,
}

impl SpatialAudioMode {
    /// 全部模式，按设置页点击循环顺序排列。
    pub const ALL: [Self; 4] = [Self::Auto, Self::Binaural, Self::Surround, Self::Stereo];

    /// 序列化与配置使用的稳定键名。
    pub fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Binaural => "binaural",
            Self::Surround => "surround",
            Self::Stereo => "stereo",
        }
    }

    /// 按稳定键名解析模式；无法识别时返回 `None`。
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "auto" => Some(Self::Auto),
            "binaural" => Some(Self::Binaural),
            "surround" => Some(Self::Surround),
            "stereo" => Some(Self::Stereo),
            _ => None,
        }
    }

    /// 面向玩家的本地化选项标签键。
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Auto => "settings.audio.spatial_auto",
            Self::Binaural => "settings.audio.spatial_binaural",
            Self::Surround => "settings.audio.spatial_surround",
            Self::Stereo => "settings.audio.spatial_stereo",
        }
    }

    /// 点击切换时的下一个模式：`Auto -> Binaural -> Surround -> Stereo -> Auto`。
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Binaural,
            Self::Binaural => Self::Surround,
            Self::Surround => Self::Stereo,
            Self::Stereo => Self::Auto,
        }
    }

    /// 在 [`Self::ALL`] 中的归一化位置（`0.0..=1.0`）。
    pub(super) fn fraction(self) -> f32 {
        let idx = Self::ALL.iter().position(|m| *m == self).unwrap_or(0);
        idx as f32 / (Self::ALL.len() - 1) as f32
    }
}

impl From<String> for SpatialAudioMode {
    fn from(name: String) -> Self {
        Self::from_key(&name).unwrap_or(Self::Auto)
    }
}
