//! 材质包 `gui.json` 既有配色键与元素键到「暮锻曜仪」结构化 Token 的向后兼容映射。

use super::{ColorToken, SemanticColor, ThemeTokens};
use crate::draw::Color;

/// 既有材质包 `gui.json` 的 7 个标准配色键。
pub const GUI_JSON_STANDARD_COLORS: [&str; 7] = [
    "accent", "energy", "good", "shadow", "text", "text_dim", "warn",
];

/// 既有默认包 `assets/packs/default/gui.json` 登记的全部 18 个元素键（10 九宫格 + 8 整图）。
pub const GUI_JSON_ELEMENTS: [&str; 18] = [
    "bar_bg",
    "bar_energy",
    "bar_good",
    "bar_progress",
    "bar_warn",
    "button",
    "button_disabled",
    "button_hover",
    "button_pressed",
    "crosshair",
    "panel",
    "panel_inset",
    "slot",
    "slot_hover",
    "slot_selected",
    "tab",
    "tab_active",
    "tooltip",
];

/// 查询旧版 `gui.json` 配色键对应的结构化 [`ColorToken`] 映射目标。
pub const fn gui_json_color_tokens(key: &str) -> &'static [ColorToken] {
    match key.as_bytes() {
        b"accent" => &[ColorToken::AccentPrimary, ColorToken::BorderFocus],
        b"accent_dim" => &[ColorToken::AccentDim],
        b"energy" => &[ColorToken::FuncPower],
        b"good" => &[ColorToken::FuncLogistics],
        b"shadow" => &[ColorToken::BorderDefault],
        b"text" => &[ColorToken::TextPrimary],
        b"text_dim" => &[ColorToken::TextSecondary],
        b"warn" => &[ColorToken::FuncDanger],
        b"panel" => &[ColorToken::SurfaceBase, ColorToken::SurfaceConsole],
        b"panel_light" => &[ColorToken::BorderSubtle],
        b"slot" => &[ColorToken::SurfaceRecessed],
        b"slot_hover" | b"tip_bg" => &[ColorToken::SurfaceElevated],
        _ => &[],
    }
}

impl ThemeTokens {
    /// 将材质包 `gui.json` 的旧配色键投影到当前色板，未知键返回 `false`。
    pub fn apply_gui_json_color(&mut self, key: &str, color: Color) -> bool {
        match key {
            "accent" => {
                self.accent_primary = SemanticColor::from_fg(color);
                self.border_focus = color;
            }
            "accent_dim" => self.accent_dim = color,
            "energy" => self.func_power = SemanticColor::from_fg(color),
            "good" => self.func_logistics = SemanticColor::from_fg(color),
            "warn" => self.func_danger = SemanticColor::from_fg(color),
            "shadow" => self.border_default = color,
            "text" => self.text_primary = color,
            "text_dim" => self.text_secondary = color,
            "panel" => {
                self.surface_base = color;
                self.surface_console = color;
            }
            "panel_light" => self.border_subtle = color,
            "slot" => self.surface_recessed = color,
            "slot_hover" | "tip_bg" => self.surface_elevated = color,
            _ => return false,
        }
        true
    }
}
