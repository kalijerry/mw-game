//! 自由混色染色护甲纯规则（RGB 颜色、16 色调色板、叠加混色均值与炼药锅洗色）。
//!
//! 全程使用纯整数 `u64` 累加与四舍五入，保证防溢出、跨平台一致且确定性可复现。

use serde::{Deserialize, Serialize};

/// 附加数据中存放护甲染色 RGB 的键名（小端 3 字节 `[r, g, b]`）。
pub const ARMOR_DYE_KEY: &str = "armor.dye";

/// 24 位 RGB 颜色值。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RgbColor {
    /// 红色通道（`0..=255`）。
    pub r: u8,
    /// 绿色通道（`0..=255`）。
    pub g: u8,
    /// 蓝色通道（`0..=255`）。
    pub b: u8,
}

impl RgbColor {
    /// 构造 RGB 颜色。
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// 打包为 `0x00RR_GGBB` 整数。
    pub const fn to_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    /// 从 `0x00RR_GGBB` 整数解包（高位自动忽略）。
    pub const fn from_u32(rgb: u32) -> Self {
        Self {
            r: ((rgb >> 16) & 0xFF) as u8,
            g: ((rgb >> 8) & 0xFF) as u8,
            b: (rgb & 0xFF) as u8,
        }
    }

    /// 编码为 3 字节 `[r, g, b]`。
    pub const fn to_bytes(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }

    /// 从 3 字节 `[r, g, b]` 解码。
    pub const fn from_bytes(bytes: [u8; 3]) -> Self {
        Self {
            r: bytes[0],
            g: bytes[1],
            b: bytes[2],
        }
    }
}

/// 16 色标准染料调色板。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StandardDye {
    /// 白色。
    White,
    /// 橙色。
    Orange,
    /// 品红。
    Magenta,
    /// 浅蓝。
    LightBlue,
    /// 黄色。
    Yellow,
    /// 黄绿。
    Lime,
    /// 粉红。
    Pink,
    /// 灰色。
    Gray,
    /// 浅灰。
    LightGray,
    /// 青色。
    Cyan,
    /// 紫色。
    Purple,
    /// 蓝色。
    Blue,
    /// 棕色。
    Brown,
    /// 绿色。
    Green,
    /// 红色。
    Red,
    /// 黑色。
    Black,
}

impl StandardDye {
    /// 全部 16 色标准染料的固定顺序表。
    pub const ALL: [Self; 16] = [
        Self::White,
        Self::Orange,
        Self::Magenta,
        Self::LightBlue,
        Self::Yellow,
        Self::Lime,
        Self::Pink,
        Self::Gray,
        Self::LightGray,
        Self::Cyan,
        Self::Purple,
        Self::Blue,
        Self::Brown,
        Self::Green,
        Self::Red,
        Self::Black,
    ];

    /// 返回稳定小写 `slug` 标识。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Orange => "orange",
            Self::Magenta => "magenta",
            Self::LightBlue => "light_blue",
            Self::Yellow => "yellow",
            Self::Lime => "lime",
            Self::Pink => "pink",
            Self::Gray => "gray",
            Self::LightGray => "light_gray",
            Self::Cyan => "cyan",
            Self::Purple => "purple",
            Self::Blue => "blue",
            Self::Brown => "brown",
            Self::Green => "green",
            Self::Red => "red",
            Self::Black => "black",
        }
    }

    /// 由 `slug` 解析标准染料，未知标识返回 `None`。
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.slug() == slug)
    }

    /// 返回该标准染料对应的 RGB 色值。
    pub const fn color(self) -> RgbColor {
        match self {
            Self::White => RgbColor::new(0xF9, 0xFF, 0xFE),
            Self::Orange => RgbColor::new(0xF9, 0x80, 0x1D),
            Self::Magenta => RgbColor::new(0xC7, 0x4E, 0xBD),
            Self::LightBlue => RgbColor::new(0x3A, 0xB3, 0xDA),
            Self::Yellow => RgbColor::new(0xFE, 0xD8, 0x3D),
            Self::Lime => RgbColor::new(0x80, 0xC7, 0x1F),
            Self::Pink => RgbColor::new(0xF3, 0x8B, 0xAA),
            Self::Gray => RgbColor::new(0x47, 0x4F, 0x52),
            Self::LightGray => RgbColor::new(0x9D, 0x9D, 0x97),
            Self::Cyan => RgbColor::new(0x16, 0x9C, 0x9C),
            Self::Purple => RgbColor::new(0x89, 0x32, 0xB8),
            Self::Blue => RgbColor::new(0x3C, 0x44, 0xAA),
            Self::Brown => RgbColor::new(0x83, 0x54, 0x32),
            Self::Green => RgbColor::new(0x5E, 0x7C, 0x16),
            Self::Red => RgbColor::new(0xB0, 0x2E, 0x26),
            Self::Black => RgbColor::new(0x1D, 0x1D, 0x21),
        }
    }
}

/// 使用叠加均值算法对护甲执行单次或多次自由混色。
///
/// - `dyes` 为空时直接返回原色 `base`。
/// - `base` 为 `Some(c)` 时，`c` 与所有 `dyes` 等权参与分通道均值计算。
/// - 使用 `u64` 整数累加与四舍五入 `(sum + count / 2) / count`，防溢出且确定性一致。
pub fn mix_armor_dye(base: Option<RgbColor>, dyes: &[RgbColor]) -> Option<RgbColor> {
    if dyes.is_empty() {
        return base;
    }
    let mut sum_r: u64 = 0;
    let mut sum_g: u64 = 0;
    let mut sum_b: u64 = 0;
    let mut count: u64 = 0;

    if let Some(c) = base {
        sum_r = sum_r.saturating_add(u64::from(c.r));
        sum_g = sum_g.saturating_add(u64::from(c.g));
        sum_b = sum_b.saturating_add(u64::from(c.b));
        count = count.saturating_add(1);
    }
    for d in dyes {
        sum_r = sum_r.saturating_add(u64::from(d.r));
        sum_g = sum_g.saturating_add(u64::from(d.g));
        sum_b = sum_b.saturating_add(u64::from(d.b));
        count = count.saturating_add(1);
    }

    let half = count / 2;
    let avg = |sum: u64| ((sum.saturating_add(half)) / count).min(255) as u8;
    Some(RgbColor::new(avg(sum_r), avg(sum_g), avg(sum_b)))
}

/// 使用 16 色标准染料切片对护甲进行混色。
pub fn mix_standard_dyes(base: Option<RgbColor>, dyes: &[StandardDye]) -> Option<RgbColor> {
    if dyes.is_empty() {
        return base;
    }
    let rgb_list: Vec<RgbColor> = dyes.iter().map(|d| d.color()).collect();
    mix_armor_dye(base, &rgb_list)
}

/// 在盛水炼药锅中将已染色护甲洗回原色。
///
/// 返回 `(洗后颜色, 剩余水位, 是否成功清洗)`：
/// 仅当护甲已染色（`Some`）且水位大于 `0` 时清洗成功并消耗 1 格水位。
pub const fn wash_armor_dye(
    current: Option<RgbColor>,
    cauldron_water_level: u8,
) -> (Option<RgbColor>, u8, bool) {
    if current.is_some() && cauldron_water_level > 0 {
        (None, cauldron_water_level - 1, true)
    } else {
        (current, cauldron_water_level, false)
    }
}
