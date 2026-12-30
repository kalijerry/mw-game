//! 纯底座 16 色染料混色/漂白、染色建筑变体查询与带釉陶瓦状态打包规则。
//!
//! 铜建材 4 档氧化、涂蜡锁定、刮除与单字节存档编解码见 `copper_oxidation_rules`。

pub use crate::copper_oxidation_rules::{
    advance_copper_block, parse_copper_block, scrape_copper_block, wax_copper_block, CopperFamily,
    CopperState,
};

use crate::building_palette::{DyeColor, GlazedFacing};

/// 纯底座 16 色染料可着色的建筑方块家族。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DyedBlockFamily {
    /// 羊毛整块。
    Wool,
    /// 羊毛楼梯。
    WoolStairs,
    /// 羊毛半砖。
    WoolSlab,
    /// 混凝土粉末。
    ConcretePowder,
    /// 硬化混凝土整块。
    Concrete,
    /// 混凝土楼梯。
    ConcreteStairs,
    /// 混凝土半砖。
    ConcreteSlab,
    /// 染色陶瓦。
    Terracotta,
    /// 带釉陶瓦。
    GlazedTerracotta,
    /// 染色玻璃。
    StainedGlass,
    /// 染色玻璃板。
    StainedGlassPane,
}

impl DyedBlockFamily {
    /// 全部染色建筑方块家族（固定顺序）。
    pub const ALL: [Self; 11] = [
        Self::Wool,
        Self::WoolStairs,
        Self::WoolSlab,
        Self::ConcretePowder,
        Self::Concrete,
        Self::ConcreteStairs,
        Self::ConcreteSlab,
        Self::Terracotta,
        Self::GlazedTerracotta,
        Self::StainedGlass,
        Self::StainedGlassPane,
    ];

    /// 方块名前缀（含 `base:` 命名空间与末尾下划线）。
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Wool => "base:wool_",
            Self::WoolStairs => "base:wool_stairs_",
            Self::WoolSlab => "base:wool_slab_",
            Self::ConcretePowder => "base:concrete_powder_",
            Self::Concrete => "base:concrete_",
            Self::ConcreteStairs => "base:concrete_stairs_",
            Self::ConcreteSlab => "base:concrete_slab_",
            Self::Terracotta => "base:terracotta_",
            Self::GlazedTerracotta => "base:glazed_terracotta_",
            Self::StainedGlass => "base:stained_glass_",
            Self::StainedGlassPane => "base:stained_glass_pane_",
        }
    }

    /// 拼接指定颜色的完整方块名。
    pub fn block_name(self, color: DyeColor) -> String {
        format!("{}{}", self.prefix(), color.slug())
    }
}

/// 按无序颜色对返回纯底座 16 色染料的混色结果；无标准混色规则时返回 `None`。
pub const fn mix_dyes(a: DyeColor, b: DyeColor) -> Option<DyeColor> {
    use DyeColor as D;
    match (a, b) {
        (D::Red, D::Yellow) | (D::Yellow, D::Red) => Some(D::Orange),
        (D::Red, D::White) | (D::White, D::Red) => Some(D::Pink),
        (D::Red, D::Blue) | (D::Blue, D::Red) => Some(D::Violet),
        (D::Red, D::Green) | (D::Green, D::Red) => Some(D::Brown),
        (D::Blue, D::Green) | (D::Green, D::Blue) => Some(D::Cyan),
        (D::Blue, D::White) | (D::White, D::Blue) => Some(D::LightBlue),
        (D::Yellow, D::Green) | (D::Green, D::Yellow) => Some(D::Lime),
        (D::Black, D::White) | (D::White, D::Black) => Some(D::Gray),
        (D::Gray, D::White) | (D::White, D::Gray) => Some(D::LightGray),
        (D::Violet, D::Pink) | (D::Pink, D::Violet) => Some(D::Magenta),
        (D::Orange, D::White) | (D::White, D::Orange) => Some(D::Yellow),
        _ => None,
    }
}

/// 解析染色建筑方块名为 `(家族, 颜色)`；长前缀优先匹配避免歧义。
pub fn parse_dyed_block(block: &str) -> Option<(DyedBlockFamily, DyeColor)> {
    const ORDER: [DyedBlockFamily; 11] = [
        DyedBlockFamily::StainedGlassPane,
        DyedBlockFamily::StainedGlass,
        DyedBlockFamily::GlazedTerracotta,
        DyedBlockFamily::Terracotta,
        DyedBlockFamily::ConcretePowder,
        DyedBlockFamily::ConcreteStairs,
        DyedBlockFamily::ConcreteSlab,
        DyedBlockFamily::Concrete,
        DyedBlockFamily::WoolStairs,
        DyedBlockFamily::WoolSlab,
        DyedBlockFamily::Wool,
    ];
    for family in ORDER {
        if let Some(slug) = block.strip_prefix(family.prefix()) {
            if let Some(color) = DyeColor::from_slug(slug) {
                return Some((family, color));
            }
        }
    }
    None
}

/// 将任意已识别的染色建筑方块改染为目标颜色；若颜色未变化或方块不属于染色家族则返回 `None`。
pub fn redye_block(block: &str, target: DyeColor) -> Option<String> {
    let (family, current) = parse_dyed_block(block)?;
    if current == target {
        return None;
    }
    Some(family.block_name(target))
}

/// 将染色建筑方块漂白为白色变体；已经是白色或不属于染色家族则返回 `None`。
pub fn bleach_to_white(block: &str) -> Option<String> {
    redye_block(block, DyeColor::White)
}

/// 将带釉陶瓦的颜色索引（低 4 位）与水平朝向（第 4..5 位）打包为单字节存档值。
pub fn pack_glazed_state(color: DyeColor, facing: GlazedFacing) -> u8 {
    let color_idx = DyeColor::ALL.iter().position(|c| *c == color).unwrap_or(0) as u8;
    color_idx | (facing.to_u8() << 4)
}

/// 从单字节存档值解包带釉陶瓦的颜色与水平朝向；高位非零或朝向非法时返回 `None`。
pub fn unpack_glazed_state(value: u8) -> Option<(DyeColor, GlazedFacing)> {
    if (value & 0b1100_0000) != 0 {
        return None;
    }
    let color_idx = usize::from(value & 0b0000_1111);
    let color = *DyeColor::ALL.get(color_idx)?;
    let facing = GlazedFacing::from_u8((value >> 4) & 0b11)?;
    Some((color, facing))
}
