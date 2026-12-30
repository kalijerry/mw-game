//! 纯底座织布机花纹模板目录与 6 层叠加旗帜纹章编解码规则。
//!
//! 复用 `building_palette::DyeColor` 作为 16 色标准色板，提供紧凑字节序列化与非法数据防护。
//! 花纹模板目录定义在 `loom_banner_patterns`。

use crate::building_palette::DyeColor;

pub use crate::loom_banner_patterns::{BannerPattern, PatternTier};

/// 单面旗帜允许叠加的最大图案层数。
pub const MAX_BANNER_LAYERS: usize = 6;

/// 旗帜纹章紧凑二进制编码版本号。
pub const BANNER_CODEC_VERSION: u8 = 1;

/// 单层旗帜叠加图案。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BannerLayer {
    /// 花纹模板。
    pub pattern: BannerPattern,
    /// 图层染料颜色。
    pub color: DyeColor,
}

/// 旗帜完整纹章设计（底色 + 至多 6 层叠加图案）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BannerDesign {
    base: DyeColor,
    layers: Vec<BannerLayer>,
}

/// 旗帜纹章校验与编解码错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerError {
    /// 图案层数超过 6 层上限。
    LayerLimitExceeded,
    /// 未知编码版本号。
    InvalidVersion(u8),
    /// 非法染料颜色字节。
    InvalidColor(u8),
    /// 非法花纹模板编号。
    InvalidPattern(u8),
    /// 字节流不完整（截断）。
    Truncated,
    /// 字节流尾部包含多余数据。
    TrailingBytes,
}

fn color_to_id(color: DyeColor) -> u8 {
    DyeColor::ALL
        .iter()
        .position(|&c| c == color)
        .expect("every DyeColor is in DyeColor::ALL") as u8
}

fn color_from_id(id: u8) -> Result<DyeColor, BannerError> {
    DyeColor::ALL
        .get(id as usize)
        .copied()
        .ok_or(BannerError::InvalidColor(id))
}

impl BannerDesign {
    /// 创建纯底色旗帜纹章。
    pub fn new(base: DyeColor) -> Self {
        Self {
            base,
            layers: Vec::new(),
        }
    }

    /// 从底色与层列表构建并校验层数上限。
    pub fn from_parts(base: DyeColor, layers: Vec<BannerLayer>) -> Result<Self, BannerError> {
        if layers.len() > MAX_BANNER_LAYERS {
            return Err(BannerError::LayerLimitExceeded);
        }
        Ok(Self { base, layers })
    }

    /// 返回旗帜底色。
    pub fn base(&self) -> DyeColor {
        self.base
    }

    /// 返回按叠加顺序排列的图案层。
    pub fn layers(&self) -> &[BannerLayer] {
        &self.layers
    }

    /// 追加一层图案，超过 6 层上限时拒绝。
    pub fn add_layer(
        &mut self,
        pattern: BannerPattern,
        color: DyeColor,
    ) -> Result<(), BannerError> {
        if self.layers.len() >= MAX_BANNER_LAYERS {
            return Err(BannerError::LayerLimitExceeded);
        }
        self.layers.push(BannerLayer { pattern, color });
        Ok(())
    }

    /// 移除并返回最顶层图案。
    pub fn pop_layer(&mut self) -> Option<BannerLayer> {
        self.layers.pop()
    }

    /// 紧凑二进制序列化：`[version, base_id, count, (pattern_id, color_id)...]`。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(3 + self.layers.len() * 2);
        out.push(BANNER_CODEC_VERSION);
        out.push(color_to_id(self.base));
        out.push(self.layers.len() as u8);
        for layer in &self.layers {
            out.push(layer.pattern.id());
            out.push(color_to_id(layer.color));
        }
        out
    }

    /// 严格反序列化并拒绝截断、尾随字节、超层与非法编号。
    pub fn decode(bytes: &[u8]) -> Result<Self, BannerError> {
        if bytes.len() < 3 {
            return Err(BannerError::Truncated);
        }
        if bytes[0] != BANNER_CODEC_VERSION {
            return Err(BannerError::InvalidVersion(bytes[0]));
        }
        let base = color_from_id(bytes[1])?;
        let count = bytes[2] as usize;
        if count > MAX_BANNER_LAYERS {
            return Err(BannerError::LayerLimitExceeded);
        }
        let expected = 3 + count * 2;
        if bytes.len() < expected {
            return Err(BannerError::Truncated);
        }
        if bytes.len() > expected {
            return Err(BannerError::TrailingBytes);
        }
        let mut layers = Vec::with_capacity(count);
        for i in 0..count {
            let pat_id = bytes[3 + i * 2];
            let pattern =
                BannerPattern::from_id(pat_id).ok_or(BannerError::InvalidPattern(pat_id))?;
            let color = color_from_id(bytes[3 + i * 2 + 1])?;
            layers.push(BannerLayer { pattern, color });
        }
        Ok(Self { base, layers })
    }
}
