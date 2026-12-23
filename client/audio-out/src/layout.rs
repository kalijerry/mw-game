//! 扬声器布局检测与渲染模式解析。
//!
//! 约定的标准多声道顺序：
//! - `Quad`（4 声道）：`[FL, FR, RL, RR]`
//! - `Surround51`（6 声道）：`[FL, FR, FC, LFE, RL, RR]`
//! - `Surround71`（8 声道）：`[FL, FR, FC, LFE, RL, RR, SL, SR]`

use mw_audio::SpatialMode;

/// 输出设备的扬声器布局类别。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpeakerLayout {
    /// 单声道（1 声道）。
    Mono,
    /// 双声道立体声（2 声道）。
    #[default]
    Stereo,
    /// 四声道环绕（4 声道：`[FL, FR, RL, RR]`）。
    Quad,
    /// 5.1 声道环绕（6 声道：`[FL, FR, FC, LFE, RL, RR]`）。
    Surround51,
    /// 7.1 声道环绕（8 声道：`[FL, FR, FC, LFE, RL, RR, SL, SR]`）。
    Surround71,
}

impl SpeakerLayout {
    /// 根据设备报告的声道数推断扬声器布局；其余非标准值回退为 [`Self::Stereo`]。
    pub const fn from_channel_count(channels: u16) -> Self {
        match channels {
            1 => Self::Mono,
            2 => Self::Stereo,
            4..=5 => Self::Quad,
            6..=7 => Self::Surround51,
            8.. => Self::Surround71,
            _ => Self::Stereo,
        }
    }

    /// 该布局的标准声道数。
    pub const fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
        }
    }

    /// 按当前布局解析实际渲染模式。
    ///
    /// 当请求为 [`SpatialMode::Auto`] 时：单/双声道设备采用 [`SpatialMode::Binaural`]，
    /// 多声道设备采用 [`SpatialMode::Surround`]。显式指定的模式原样返回。
    pub const fn resolve_mode(self, mode: SpatialMode) -> SpatialMode {
        match mode {
            SpatialMode::Auto => match self {
                Self::Mono | Self::Stereo => SpatialMode::Binaural,
                Self::Quad | Self::Surround51 | Self::Surround71 => SpatialMode::Surround,
            },
            other => other,
        }
    }
}
