//! 高对比度色盲友好外观（[`super::Look::HighContrast`]）旧色板映射。

use super::Palette;
use crate::draw::Color;
use crate::tokens::ThemeTokens;

pub(super) const HIGH_CONTRAST: Palette = Palette {
    panel: ThemeTokens::HIGH_CONTRAST.surface_base,
    well: ThemeTokens::HIGH_CONTRAST.surface_recessed,
    well_hover: ThemeTokens::HIGH_CONTRAST.surface_elevated,
    button: ThemeTokens::HIGH_CONTRAST.surface_elevated,
    band: ThemeTokens::HIGH_CONTRAST.surface_console,
    edge: ThemeTokens::HIGH_CONTRAST.border_default,
    border: ThemeTokens::HIGH_CONTRAST.border_subtle,
    ink: ThemeTokens::HIGH_CONTRAST.text_primary,
    dim: ThemeTokens::HIGH_CONTRAST.text_secondary,
    accent: ThemeTokens::HIGH_CONTRAST.accent_primary.fg,
    accent_dim: ThemeTokens::HIGH_CONTRAST.accent_dim,
    good: ThemeTokens::HIGH_CONTRAST.func_logistics.fg,
    warn: ThemeTokens::HIGH_CONTRAST.func_danger.fg,
    energy_ink: ThemeTokens::HIGH_CONTRAST.func_power.fg,
    plate: Color::rgb(0x4f4219),
    plate_edge: Color::rgb(0xe6c860),
    plate_ink: Color::rgb(0xf7f0d4),
};
