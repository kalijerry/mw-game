//! 实验性「玻璃」色板：深色磨砂玻璃底、细亮边、天蓝强调。
//!
//! 游戏里没有背景模糊，面板底色按“关掉模糊”的厚度取值，保证亮草地上也读得清。

use super::{SemanticColor, ThemeTokens};
use crate::draw::Color;

impl ThemeTokens {
    /// 实验性「玻璃」色板。
    pub const GLASS: Self = Self {
        bg_scrim: Color::rgba(6, 10, 18, 112),
        surface_hud: Color::rgba(17, 24, 37, 196),
        surface_base: Color::rgba(17, 24, 37, 242),
        surface_console: Color::rgba(20, 28, 43, 244),
        surface_elevated: Color::rgb(0x202b3d),
        surface_recessed: Color::rgb(0x0b111c),
        border_subtle: Color::rgb(0x263144),
        border_default: Color::rgb(0x313d52),
        border_highlight: Color::rgba(255, 255, 255, 46),
        border_focus: Color::rgb(0x7dd3fc),
        text_primary: Color::rgb(0xeef0f2),
        text_secondary: Color::rgb(0xa9b6c5),
        text_disabled: Color::rgb(0x66748a),
        text_on_accent: Color::rgb(0x04263a),
        accent_primary: SemanticColor::from_fg(Color::rgb(0x7dd3fc)),
        accent_dim: Color::rgb(0x1f4d68),
        func_power: SemanticColor::from_fg(Color::rgb(0xfbbf24)),
        func_logistics: SemanticColor::from_fg(Color::rgb(0x34d399)),
        func_fluid: SemanticColor::from_fg(Color::rgb(0x60a5fa)),
        func_process: SemanticColor::from_fg(Color::rgb(0x38bdf8)),
        func_vault: SemanticColor::from_fg(Color::rgb(0xc4b5fd)),
        func_danger: SemanticColor::from_fg(Color::rgb(0xfb7185)),
    };
}
