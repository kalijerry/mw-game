//! 纯底座 16 色染料色板与混凝土粉末遇水硬化规则。
//!
//! 铜氧化状态机、带釉陶瓦四向朝向与海绵吸水判定见 `building_palette_rules`。

pub use crate::building_palette_rules::{
    sponge_absorb_cells, GlazedFacing, OxidationStage, SPONGE_ABSORB_LIMIT, SPONGE_ABSORB_RADIUS,
};

/// 纯底座完整 16 色色板（保留既有 `dye_violet` 作为紫色槽位，避免扰动历史编号）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DyeColor {
    /// 白色。
    White,
    /// 浅灰色。
    LightGray,
    /// 灰色。
    Gray,
    /// 黑色。
    Black,
    /// 棕色。
    Brown,
    /// 红色。
    Red,
    /// 橙色。
    Orange,
    /// 黄色。
    Yellow,
    /// 黄绿色。
    Lime,
    /// 绿色。
    Green,
    /// 青色。
    Cyan,
    /// 淡蓝色。
    LightBlue,
    /// 蓝色。
    Blue,
    /// 紫色（对应既有物品键 `dye_violet`）。
    Violet,
    /// 品红色。
    Magenta,
    /// 粉色。
    Pink,
}

impl DyeColor {
    /// 全部 16 色，按固定顺序排列。
    pub const ALL: [Self; 16] = [
        Self::White,
        Self::LightGray,
        Self::Gray,
        Self::Black,
        Self::Brown,
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Lime,
        Self::Green,
        Self::Cyan,
        Self::LightBlue,
        Self::Blue,
        Self::Violet,
        Self::Magenta,
        Self::Pink,
    ];

    /// 颜色短标识（与物品/方块命名后缀一致）。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::LightGray => "light_gray",
            Self::Gray => "gray",
            Self::Black => "black",
            Self::Brown => "brown",
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Lime => "lime",
            Self::Green => "green",
            Self::Cyan => "cyan",
            Self::LightBlue => "light_blue",
            Self::Blue => "blue",
            Self::Violet => "violet",
            Self::Magenta => "magenta",
            Self::Pink => "pink",
        }
    }

    /// 对应的染料物品键。
    pub const fn dye_key(self) -> &'static str {
        match self {
            Self::White => "dye_white",
            Self::LightGray => "dye_light_gray",
            Self::Gray => "dye_gray",
            Self::Black => "dye_black",
            Self::Brown => "dye_brown",
            Self::Red => "dye_red",
            Self::Orange => "dye_orange",
            Self::Yellow => "dye_yellow",
            Self::Lime => "dye_lime",
            Self::Green => "dye_green",
            Self::Cyan => "dye_cyan",
            Self::LightBlue => "dye_light_blue",
            Self::Blue => "dye_blue",
            Self::Violet => "dye_violet",
            Self::Magenta => "dye_magenta",
            Self::Pink => "dye_pink",
        }
    }

    /// 色板标准 RGB 颜色值（`0xRRGGBB`）。
    pub const fn rgb(self) -> u32 {
        match self {
            Self::White => 0xE8E8E2,
            Self::LightGray => 0x9D9D97,
            Self::Gray => 0x474F52,
            Self::Black => 0x2C2C30,
            Self::Brown => 0x835432,
            Self::Red => 0xB83836,
            Self::Orange => 0xD97B2A,
            Self::Yellow => 0xE0C13A,
            Self::Lime => 0x80C71F,
            Self::Green => 0x4E893C,
            Self::Cyan => 0x169C9C,
            Self::LightBlue => 0x3AB3DA,
            Self::Blue => 0x3C64B0,
            Self::Violet => 0x7E49A8,
            Self::Magenta => 0xC74EBD,
            Self::Pink => 0xF38BAA,
        }
    }

    /// 从颜色短标识解析色板枚举。
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.slug() == slug)
    }

    /// 对应的混凝土粉末方块名。
    pub fn concrete_powder_block(self) -> String {
        format!("base:concrete_powder_{}", self.slug())
    }

    /// 对应的硬化混凝土方块名。
    pub fn concrete_block(self) -> String {
        format!("base:concrete_{}", self.slug())
    }

    /// 对应的染色陶瓦方块名。
    pub fn terracotta_block(self) -> String {
        format!("base:terracotta_{}", self.slug())
    }

    /// 对应的带釉陶瓦方块名。
    pub fn glazed_terracotta_block(self) -> String {
        format!("base:glazed_terracotta_{}", self.slug())
    }
}

/// 混凝土粉末在任意相邻格为水时硬化为同色混凝土方块。
pub fn harden_concrete_powder(block: &str, adjacent_water: bool) -> Option<String> {
    if !adjacent_water {
        return None;
    }
    let slug = block.strip_prefix("base:concrete_powder_")?;
    let color = DyeColor::from_slug(slug)?;
    Some(color.concrete_block())
}
