//! 实验性「玻璃」外观在旧颜色名下的配色，取值来自 [`ThemeTokens::GLASS`]。

use super::Palette;
use crate::draw::Color;
use crate::tokens::ThemeTokens;

const T: ThemeTokens = ThemeTokens::GLASS;

pub(super) const GLASS: Palette = Palette {
    panel: T.surface_base,
    well: T.surface_recessed,
    well_hover: Color::rgb(0x18283a),
    button: T.surface_elevated,
    band: T.surface_console,
    edge: T.border_default,
    border: T.border_subtle,
    ink: T.text_primary,
    dim: T.text_secondary,
    accent: T.accent_primary.fg,
    accent_dim: T.accent_dim,
    good: T.func_logistics.fg,
    warn: T.func_danger.fg,
    energy_ink: T.func_power.fg,
    plate: Color::rgb(0x202b3d),
    plate_edge: Color::rgb(0x3a4a63),
    plate_ink: T.text_primary,
};
