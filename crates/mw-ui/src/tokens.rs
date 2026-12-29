//! 「暮锻曜仪」结构化语义 Token 体系与 `gui.json` 向后兼容映射。
//!
//! 取代旧版按 RGB 三元组精确反查的脆弱换色方式，统一暗色默认「暮锻」、浅色变体「瓷昼」
//! 与复古兼容档「经典」，并确保全部前景与三层主底面满足 WCAG 2.1 对比度门禁。

pub mod compat;
mod glass;
mod high_contrast;
pub mod metrics;
#[cfg(test)]
mod tests;

pub use compat::{gui_json_color_tokens, GUI_JSON_ELEMENTS, GUI_JSON_STANDARD_COLORS};
pub use metrics::{
    Breakpoint, Elevation, Radius, TypeScale, FONT_BODY, FONT_CAPTION, FONT_DISPLAY,
    FONT_DISPLAY_MAX, FONT_DISPLAY_MIN, FONT_H1, FONT_H2, FONT_MICRO, FONT_TITLE, RADIUS_R0,
    RADIUS_R1, RADIUS_R2, RADIUS_R3, RADIUS_R4, SLOT_MIN, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL,
    SPACE_XS, TOUCH_TARGET_MIN,
};

use crate::draw::Color;
use crate::pixel::{RAISED, SUNKEN};
use crate::skin::Look;

/// 二阶衍生语义色组：主前景、16% 浅底（`alpha = 41`）、55% 描边（`alpha = 140`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SemanticColor {
    /// 主前景色（正文/图标/读数）。
    pub fg: Color,
    /// 16% 不透明度浅衬底。
    pub bg: Color,
    /// 55% 不透明度语义描边。
    pub border: Color,
}

impl SemanticColor {
    /// 由主前景色自动派生 16% 浅底与 55% 描边。
    pub const fn from_fg(fg: Color) -> Self {
        Self {
            fg,
            bg: fg.with_alpha(41),
            border: fg.with_alpha(140),
        }
    }
}

/// 结构化颜色语义 Token ID。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColorToken {
    /// 模态与全屏压暗遮罩。
    BgScrim,
    /// HUD 胶囊、小地图与聊天浮层底。
    SurfaceHud,
    /// 主窗口工台/菜单面板底。
    SurfaceBase,
    /// 工业/机器/库网工控底（冷钢向）。
    SurfaceConsole,
    /// 浮起卡片、Tooltip、弹窗与次级按钮底。
    SurfaceElevated,
    /// 内凹槽位、输入框与进度/液柱槽底。
    SurfaceRecessed,
    /// 内部分隔发丝线。
    BorderSubtle,
    /// 外框基准描边。
    BorderDefault,
    /// 左上 45° 1px 受光高光边。
    BorderHighlight,
    /// 聚焦态、手柄焦点环与选中槽位。
    BorderFocus,
    /// 主标题、正文与关键读数。
    TextPrimary,
    /// 副标、单位与说明文字。
    TextSecondary,
    /// 禁用控件与空槽占位。
    TextDisabled,
    /// 暖铜实底主按钮上的反色文字。
    TextOnAccent,
    /// 主强调前景。
    AccentPrimary,
    /// 主强调 16% 浅底。
    AccentBg,
    /// 主强调 55% 描边。
    AccentBorder,
    /// 主强调次级底色。
    AccentDim,
    /// 电力前景 / 浅底 / 描边。
    FuncPower,
    FuncPowerBg,
    FuncPowerBorder,
    /// 物流与正向前景 / 浅底 / 描边。
    FuncLogistics,
    FuncLogisticsBg,
    FuncLogisticsBorder,
    /// 流体与生命维生前景 / 浅底 / 描边。
    FuncFluid,
    FuncFluidBg,
    FuncFluidBorder,
    /// 加工与科研前景 / 浅底 / 描边。
    FuncProcess,
    FuncProcessBg,
    FuncProcessBorder,
    /// 库网与谐质前景 / 浅底 / 描边。
    FuncVault,
    FuncVaultBg,
    FuncVaultBorder,
    /// 告警与危险前景 / 浅底 / 描边。
    FuncDanger,
    FuncDangerBg,
    FuncDangerBorder,
}

/// 完整主题语义色板。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeTokens {
    pub bg_scrim: Color,
    pub surface_hud: Color,
    pub surface_base: Color,
    pub surface_console: Color,
    pub surface_elevated: Color,
    pub surface_recessed: Color,
    pub border_subtle: Color,
    pub border_default: Color,
    pub border_highlight: Color,
    pub border_focus: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_disabled: Color,
    pub text_on_accent: Color,
    pub accent_primary: SemanticColor,
    pub accent_dim: Color,
    pub func_power: SemanticColor,
    pub func_logistics: SemanticColor,
    pub func_fluid: SemanticColor,
    pub func_process: SemanticColor,
    pub func_vault: SemanticColor,
    pub func_danger: SemanticColor,
}

impl ThemeTokens {
    /// 暗色默认「暮锻」色板（全局默认）。
    pub const DARK: Self = Self {
        bg_scrim: Color::rgba(10, 15, 20, 148),
        surface_hud: Color::rgba(20, 28, 34, 189),
        surface_base: Color::rgb(0x172027),
        surface_console: Color::rgb(0x1c232a),
        surface_elevated: Color::rgb(0x232f39),
        surface_recessed: Color::rgb(0x10171d),
        border_subtle: Color::rgb(0x26333d),
        border_default: Color::rgb(0x0e1418),
        border_highlight: Color::rgba(116, 144, 164, 89),
        border_focus: Color::rgb(0xe48b3c),
        text_primary: Color::rgb(0xece7dc),
        text_secondary: Color::rgb(0x94a3ad),
        text_disabled: Color::rgb(0x5b6973),
        text_on_accent: Color::rgb(0x172027),
        accent_primary: SemanticColor::from_fg(Color::rgb(0xe48b3c)),
        accent_dim: Color::rgb(0x8c5120),
        func_power: SemanticColor::from_fg(Color::rgb(0xe8b93c)),
        func_logistics: SemanticColor::from_fg(Color::rgb(0x5ac278)),
        func_fluid: SemanticColor::from_fg(Color::rgb(0x4aa3e8)),
        func_process: SemanticColor::from_fg(Color::rgb(0x35d2e0)),
        func_vault: SemanticColor::from_fg(Color::rgb(0xac90f2)),
        func_danger: SemanticColor::from_fg(Color::rgb(0xf06a6a)),
    };

    /// 浅色变体「瓷昼」色板。
    pub const LIGHT: Self = Self {
        bg_scrim: Color::rgba(20, 24, 28, 97),
        surface_hud: Color::rgba(242, 240, 234, 214),
        surface_base: Color::rgb(0xe8e5de),
        surface_console: Color::rgb(0xe2dfd7),
        surface_elevated: Color::rgb(0xf4f2ec),
        surface_recessed: Color::rgb(0xd7d3c9),
        border_subtle: Color::rgb(0xcfcbc0),
        border_default: Color::rgb(0xb5b0a4),
        border_highlight: Color::rgba(255, 255, 255, 191),
        border_focus: Color::rgb(0x9a4d10),
        text_primary: Color::rgb(0x1d242b),
        text_secondary: Color::rgb(0x535e67),
        text_disabled: Color::rgb(0x989e9f),
        text_on_accent: Color::rgb(0xf4f2ec),
        accent_primary: SemanticColor::from_fg(Color::rgb(0x9a4d10)),
        accent_dim: Color::rgb(0xe5c4a6),
        func_power: SemanticColor::from_fg(Color::rgb(0x7d5a00)),
        func_logistics: SemanticColor::from_fg(Color::rgb(0x1b6b36)),
        func_fluid: SemanticColor::from_fg(Color::rgb(0x175c99)),
        func_process: SemanticColor::from_fg(Color::rgb(0x0a6873)),
        func_vault: SemanticColor::from_fg(Color::rgb(0x5d3db3)),
        func_danger: SemanticColor::from_fg(Color::rgb(0xb02424)),
    };

    /// 兼容档「经典」色板（浅灰斜面基准，同样通过全量 WCAG 2.1 对比度门禁）。
    pub const CLASSIC: Self = Self {
        bg_scrim: Color::rgba(16, 20, 24, 128),
        surface_hud: Color::rgba(20, 28, 34, 189),
        surface_base: RAISED.fill,
        surface_console: Color::rgb(0xbabdc4),
        surface_elevated: Color::rgb(0xd2d5db),
        surface_recessed: SUNKEN.fill,
        border_subtle: Color::rgb(0x6d7078),
        border_default: Color::rgb(0x44474f),
        border_highlight: Color::rgba(244, 245, 247, 210),
        border_focus: Color::rgb(0x733606),
        text_primary: Color::rgb(0x1f2228),
        text_secondary: Color::rgb(0x3b3f48),
        text_disabled: Color::rgb(0x5c606a),
        text_on_accent: Color::rgb(0xf4f2ec),
        accent_primary: SemanticColor::from_fg(Color::rgb(0x733606)),
        accent_dim: Color::rgb(0x9a9da5),
        func_power: SemanticColor::from_fg(Color::rgb(0x5c4200)),
        func_logistics: SemanticColor::from_fg(Color::rgb(0x125025)),
        func_fluid: SemanticColor::from_fg(Color::rgb(0x0f4678)),
        func_process: SemanticColor::from_fg(Color::rgb(0x06505a)),
        func_vault: SemanticColor::from_fg(Color::rgb(0x452a8e)),
        func_danger: SemanticColor::from_fg(Color::rgb(0x8f1d19)),
    };

    /// 返回指定 [`Look`] 对应的标准语义色板。
    pub const fn for_look(look: Look) -> &'static Self {
        match look {
            Look::Raw | Look::Dark => &Self::DARK,
            Look::Light => &Self::LIGHT,
            Look::Classic => &Self::CLASSIC,
            Look::Glass => &Self::GLASS,
            Look::HighContrast => &Self::HIGH_CONTRAST,
        }
    }

    /// 按结构化 [`ColorToken`] 查询对应颜色。
    pub const fn color(&self, token: ColorToken) -> Color {
        match token {
            ColorToken::BgScrim => self.bg_scrim,
            ColorToken::SurfaceHud => self.surface_hud,
            ColorToken::SurfaceBase => self.surface_base,
            ColorToken::SurfaceConsole => self.surface_console,
            ColorToken::SurfaceElevated => self.surface_elevated,
            ColorToken::SurfaceRecessed => self.surface_recessed,
            ColorToken::BorderSubtle => self.border_subtle,
            ColorToken::BorderDefault => self.border_default,
            ColorToken::BorderHighlight => self.border_highlight,
            ColorToken::BorderFocus => self.border_focus,
            ColorToken::TextPrimary => self.text_primary,
            ColorToken::TextSecondary => self.text_secondary,
            ColorToken::TextDisabled => self.text_disabled,
            ColorToken::TextOnAccent => self.text_on_accent,
            ColorToken::AccentPrimary => self.accent_primary.fg,
            ColorToken::AccentBg => self.accent_primary.bg,
            ColorToken::AccentBorder => self.accent_primary.border,
            ColorToken::AccentDim => self.accent_dim,
            ColorToken::FuncPower => self.func_power.fg,
            ColorToken::FuncPowerBg => self.func_power.bg,
            ColorToken::FuncPowerBorder => self.func_power.border,
            ColorToken::FuncLogistics => self.func_logistics.fg,
            ColorToken::FuncLogisticsBg => self.func_logistics.bg,
            ColorToken::FuncLogisticsBorder => self.func_logistics.border,
            ColorToken::FuncFluid => self.func_fluid.fg,
            ColorToken::FuncFluidBg => self.func_fluid.bg,
            ColorToken::FuncFluidBorder => self.func_fluid.border,
            ColorToken::FuncProcess => self.func_process.fg,
            ColorToken::FuncProcessBg => self.func_process.bg,
            ColorToken::FuncProcessBorder => self.func_process.border,
            ColorToken::FuncVault => self.func_vault.fg,
            ColorToken::FuncVaultBg => self.func_vault.bg,
            ColorToken::FuncVaultBorder => self.func_vault.border,
            ColorToken::FuncDanger => self.func_danger.fg,
            ColorToken::FuncDangerBg => self.func_danger.bg,
            ColorToken::FuncDangerBorder => self.func_danger.border,
        }
    }
}
