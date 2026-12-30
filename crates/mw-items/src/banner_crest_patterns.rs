//! 旗帜与盾牌纹章载荷共用的花纹模板目录。
//!
//! 编号与标识和 `mw-sandbox` 织布机规则保持一致，避免物品层反向依赖沙盒层。

use serde::{Deserialize, Serialize};

/// 纹章花纹模板的获取来源层级。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrestPatternTier {
    /// 织布机默认自带的基础几何花纹。
    Basic,
    /// 需探索或遗迹收集解锁的花纹模板。
    Collectible,
}

/// 旗帜与盾牌纹章花纹模板枚举（28 种自有独立命名纹样）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrestPattern {
    /// 细边框。
    Border,
    /// 顶部横条。
    StripeTop,
    /// 底部横条。
    StripeBottom,
    /// 左侧竖条。
    StripeLeft,
    /// 右侧竖条。
    StripeRight,
    /// 中央竖条。
    StripeCenter,
    /// 中央横条。
    StripeMiddle,
    /// 正十字。
    Cross,
    /// 斜十字。
    DiagonalCross,
    /// 左半覆盖。
    HalfLeft,
    /// 右半覆盖。
    HalfRight,
    /// 上半覆盖。
    HalfTop,
    /// 下半覆盖。
    HalfBottom,
    /// 圆形。
    Circle,
    /// 菱形。
    Diamond,
    /// 顶部三角。
    TriangleTop,
    /// 底部三角。
    TriangleBottom,
    /// 顶部渐变。
    GradientTop,
    /// 底部渐变。
    GradientBottom,
    /// 细竖条纹。
    StripesSmall,
    /// 星纹（可收集）。
    Star,
    /// 王冠（可收集）。
    Crown,
    /// 锚纹（可收集）。
    Anchor,
    /// 罗盘（可收集）。
    Compass,
    /// 海浪（可收集）。
    Wave,
    /// 火焰（可收集）。
    Flame,
    /// 符结（可收集）。
    RunicKnot,
    /// 日徽（可收集）。
    SunCrest,
}

impl CrestPattern {
    /// 全部已收录花纹模板（固定顺序）。
    pub const ALL: [Self; 28] = [
        Self::Border,
        Self::StripeTop,
        Self::StripeBottom,
        Self::StripeLeft,
        Self::StripeRight,
        Self::StripeCenter,
        Self::StripeMiddle,
        Self::Cross,
        Self::DiagonalCross,
        Self::HalfLeft,
        Self::HalfRight,
        Self::HalfTop,
        Self::HalfBottom,
        Self::Circle,
        Self::Diamond,
        Self::TriangleTop,
        Self::TriangleBottom,
        Self::GradientTop,
        Self::GradientBottom,
        Self::StripesSmall,
        Self::Star,
        Self::Crown,
        Self::Anchor,
        Self::Compass,
        Self::Wave,
        Self::Flame,
        Self::RunicKnot,
        Self::SunCrest,
    ];

    const fn spec(self) -> (u8, &'static str, CrestPatternTier) {
        use CrestPatternTier::{Basic, Collectible};
        match self {
            Self::Border => (1, "border", Basic),
            Self::StripeTop => (2, "stripe_top", Basic),
            Self::StripeBottom => (3, "stripe_bottom", Basic),
            Self::StripeLeft => (4, "stripe_left", Basic),
            Self::StripeRight => (5, "stripe_right", Basic),
            Self::StripeCenter => (6, "stripe_center", Basic),
            Self::StripeMiddle => (7, "stripe_middle", Basic),
            Self::Cross => (8, "cross", Basic),
            Self::DiagonalCross => (9, "diagonal_cross", Basic),
            Self::HalfLeft => (10, "half_left", Basic),
            Self::HalfRight => (11, "half_right", Basic),
            Self::HalfTop => (12, "half_top", Basic),
            Self::HalfBottom => (13, "half_bottom", Basic),
            Self::Circle => (14, "circle", Basic),
            Self::Diamond => (15, "diamond", Basic),
            Self::TriangleTop => (16, "triangle_top", Basic),
            Self::TriangleBottom => (17, "triangle_bottom", Basic),
            Self::GradientTop => (18, "gradient_top", Basic),
            Self::GradientBottom => (19, "gradient_bottom", Basic),
            Self::StripesSmall => (20, "stripes_small", Basic),
            Self::Star => (21, "star", Collectible),
            Self::Crown => (22, "crown", Collectible),
            Self::Anchor => (23, "anchor", Collectible),
            Self::Compass => (24, "compass", Collectible),
            Self::Wave => (25, "wave", Collectible),
            Self::Flame => (26, "flame", Collectible),
            Self::RunicKnot => (27, "runic_knot", Collectible),
            Self::SunCrest => (28, "sun_crest", Collectible),
        }
    }

    /// 稳定的紧凑编码编号（从 1 起，0 保留为非法）。
    pub const fn id(self) -> u8 {
        self.spec().0
    }

    /// 稳定的短标识（用于存档与配方引用）。
    pub const fn slug(self) -> &'static str {
        self.spec().1
    }

    /// 获取模板所属层级。
    pub const fn tier(self) -> CrestPatternTier {
        self.spec().2
    }

    /// 是否需要额外花纹模板物品才能织入。
    pub const fn requires_template(self) -> bool {
        matches!(self.tier(), CrestPatternTier::Collectible)
    }

    /// 从短标识解析花纹模板。
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.slug() == slug)
    }

    /// 从紧凑编码编号解析花纹模板。
    pub fn from_id(id: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }
}
