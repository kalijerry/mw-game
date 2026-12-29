//! 高对比度色盲友好主题「朗照」语义色板。
//!
//! 避免红绿直接对立，采用明暗差极高的深底白字与蓝/青/琥珀/紫/朱橙语义色，
//! 同时遵循色板约定不使用纯黑 `#000000` 与纯白 `#FFFFFF`。

use super::{SemanticColor, ThemeTokens};
use crate::draw::Color;

impl ThemeTokens {
    /// 高对比度且色盲友好的无障碍深色色板。
    pub const HIGH_CONTRAST: Self = Self {
        bg_scrim: Color::rgba(4, 7, 10, 200),
        surface_hud: Color::rgba(8, 12, 16, 232),
        surface_base: Color::rgb(0x0a0f14),
        surface_console: Color::rgb(0x10171f),
        surface_elevated: Color::rgb(0x18222d),
        surface_recessed: Color::rgb(0x05080b),
        border_subtle: Color::rgb(0x6f8091),
        border_default: Color::rgb(0xdbe4ee),
        border_highlight: Color::rgba(245, 247, 250, 140),
        border_focus: Color::rgb(0xffd13b),
        text_primary: Color::rgb(0xf5f7fa),
        text_secondary: Color::rgb(0xcfd9e3),
        text_disabled: Color::rgb(0x8a98a6),
        text_on_accent: Color::rgb(0x0a0f14),
        accent_primary: SemanticColor::from_fg(Color::rgb(0xffd13b)),
        accent_dim: Color::rgb(0x5c4600),
        func_power: SemanticColor::from_fg(Color::rgb(0xffe45e)),
        func_logistics: SemanticColor::from_fg(Color::rgb(0x4ec5ff)),
        func_fluid: SemanticColor::from_fg(Color::rgb(0x7ce0ff)),
        func_process: SemanticColor::from_fg(Color::rgb(0xe39cff)),
        func_vault: SemanticColor::from_fg(Color::rgb(0xc8b4ff)),
        func_danger: SemanticColor::from_fg(Color::rgb(0xff7e38)),
    };
}
