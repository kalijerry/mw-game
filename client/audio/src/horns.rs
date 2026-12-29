//! 8 种远程号角定义：纯自有命名、稳定键名、中文描述与远距衰减契约。

/// 远程号角种类，全部使用原创名称与原创合成音色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HornCall {
    /// 晨曦号角。
    DawnCall,
    /// 雪岭回响。
    PeakEcho,
    /// 潮汐长号。
    TideSong,
    /// 炉火召集。
    HearthRally,
    /// 疾风急哨。
    GaleSignal,
    /// 琥珀暮角。
    AmberDusk,
    /// 峡谷沉角。
    CanyonRoar,
    /// 星标引角。
    StarBeacon,
}

impl HornCall {
    /// 全部 8 种远程号角。
    pub const ALL: [Self; 8] = [
        Self::DawnCall,
        Self::PeakEcho,
        Self::TideSong,
        Self::HearthRally,
        Self::GaleSignal,
        Self::AmberDusk,
        Self::CanyonRoar,
        Self::StarBeacon,
    ];

    /// 号角的默认最大听距（格）。
    pub const MAX_DISTANCE: f32 = 256.0;

    /// 短键名后缀（不含 `horn_call.` 前缀）。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::DawnCall => "dawn_call",
            Self::PeakEcho => "peak_echo",
            Self::TideSong => "tide_song",
            Self::HearthRally => "hearth_rally",
            Self::GaleSignal => "gale_signal",
            Self::AmberDusk => "amber_dusk",
            Self::CanyonRoar => "canyon_roar",
            Self::StarBeacon => "star_beacon",
        }
    }

    /// 资源表与合成器短键名，如 `horn_call.dawn_call`。
    pub fn key(self) -> String {
        format!("horn_call.{}", self.slug())
    }

    /// 规范化命名空间音效 ID。
    pub fn id(self) -> String {
        format!("base:{}", self.key())
    }

    /// 中文显示名。
    pub const fn name_zh(self) -> &'static str {
        match self {
            Self::DawnCall => "晨曦号角",
            Self::PeakEcho => "雪岭回响",
            Self::TideSong => "潮汐长号",
            Self::HearthRally => "炉火召集",
            Self::GaleSignal => "疾风急哨",
            Self::AmberDusk => "琥珀暮角",
            Self::CanyonRoar => "峡谷沉角",
            Self::StarBeacon => "星标引角",
        }
    }

    /// 按后缀键解析号角种类。
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|h| h.slug() == slug)
    }
}
