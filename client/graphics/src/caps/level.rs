//! 单项画质的取值。

/// 一项画质的高低。开关类的项只分 [`Level::Off`] 和其他。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// 关，或用基础画法。
    #[default]
    Off,
    /// 低。
    Low,
    /// 中。
    Medium,
    /// 高。
    High,
    /// 最高。
    Top,
    /// 影视。
    Cinema,
}

impl Level {
    /// 从低到高。
    pub const ALL: [Self; 6] = [
        Self::Off,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Top,
        Self::Cinema,
    ];

    /// 存盘和对照用的名字。
    pub const fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Top => "top",
            Self::Cinema => "cinema",
        }
    }

    /// 按名字找，认不出时为 `None`。
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.key() == key)
    }

    /// 开着没有。
    pub const fn on(self) -> bool {
        !matches!(self, Self::Off)
    }
}
