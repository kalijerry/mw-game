//! 界面外观的唯一出处：经典浅灰、现代亮、现代暗、玻璃（实验）。窗口只用 [`crate::theme`] 的
//! 颜色名画；画到带外观的 [`DrawList`] 上时，在这里换成对应配色。
//! 快捷栏、准星和提示框用 [`Look::Raw`]，不换色。

use crate::draw::Color;
use crate::pixel::{RAISED, SUNKEN};
use crate::theme::*;
use crate::tokens::ThemeTokens;

/// 浅灰底上的正文与次要文字。
pub const INK: Color = Color::rgb(0x2b2e35);
pub const INK_DIM: Color = Color::rgb(0x44474f);
pub const BAD_INK: Color = Color::rgb(0x8f1d19);
pub const GOOD_INK: Color = Color::rgb(0x1d5c27);
/// 条带、未选中页签一类的次级底色。
pub const BAND: Color = Color::rgb(0x9a9da5);
pub const SLOT_LIT: Color = Color::rgb(0xbfc2ca);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// 按调用方给的颜色原样画。
    #[default]
    Raw,
    /// 浅灰立体边框、凹陷格子。
    Classic,
    /// 扁平浅色。
    Light,
    /// 扁平深色。
    Dark,
    /// 实验性深色磨砂玻璃：大圆角、细亮边。
    Glass,
    /// 高对比度色盲友好深色主题。
    HighContrast,
}

/// 一套外观的颜色。
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub panel: Color,
    pub well: Color,
    pub well_hover: Color,
    pub button: Color,
    pub band: Color,
    pub edge: Color,
    pub border: Color,
    pub ink: Color,
    pub dim: Color,
    pub accent: Color,
    pub accent_dim: Color,
    pub good: Color,
    pub warn: Color,
    pub energy_ink: Color,
    pub plate: Color,
    pub plate_edge: Color,
    pub plate_ink: Color,
}

mod glass;
mod high_contrast;
use glass::GLASS;
use high_contrast::HIGH_CONTRAST;

const CLASSIC: Palette = Palette {
    panel: RAISED.fill,
    well: SUNKEN.fill,
    well_hover: SLOT_LIT,
    button: RAISED.fill,
    band: BAND,
    edge: Color::rgb(0x44474f),
    border: Color::rgb(0x6d7078),
    ink: INK,
    dim: INK_DIM,
    accent: INK,
    accent_dim: Color::rgb(0x52565f),
    good: GOOD_INK,
    warn: BAD_INK,
    energy_ink: Color::rgb(0x5c4200),
    plate: Color::rgb(0xb8aa7a),
    plate_edge: Color::rgb(0x6d7078),
    plate_ink: INK,
};
const LIGHT: Palette = Palette {
    panel: ThemeTokens::LIGHT.surface_base,
    well: ThemeTokens::LIGHT.surface_recessed,
    well_hover: ThemeTokens::LIGHT.surface_elevated,
    button: ThemeTokens::LIGHT.surface_elevated,
    band: ThemeTokens::LIGHT.surface_console,
    edge: ThemeTokens::LIGHT.border_default,
    border: ThemeTokens::LIGHT.border_subtle,
    ink: ThemeTokens::LIGHT.text_primary,
    dim: ThemeTokens::LIGHT.text_secondary,
    accent: ThemeTokens::LIGHT.accent_primary.fg,
    accent_dim: ThemeTokens::LIGHT.accent_dim,
    good: ThemeTokens::LIGHT.func_logistics.fg,
    warn: ThemeTokens::LIGHT.func_danger.fg,
    energy_ink: ThemeTokens::LIGHT.func_power.fg,
    plate: Color::rgb(0xe8deb8),
    plate_edge: Color::rgb(0xb8a870),
    plate_ink: Color::rgb(0x3f3314),
};
const DARK: Palette = Palette {
    panel: ThemeTokens::DARK.surface_base,
    well: ThemeTokens::DARK.surface_recessed,
    well_hover: ThemeTokens::DARK.surface_elevated,
    button: ThemeTokens::DARK.surface_elevated,
    band: ThemeTokens::DARK.surface_console,
    edge: ThemeTokens::DARK.border_default,
    border: ThemeTokens::DARK.border_subtle,
    ink: ThemeTokens::DARK.text_primary,
    dim: ThemeTokens::DARK.text_secondary,
    accent: ThemeTokens::DARK.accent_primary.fg,
    accent_dim: ThemeTokens::DARK.accent_dim,
    good: ThemeTokens::DARK.func_logistics.fg,
    warn: ThemeTokens::DARK.func_danger.fg,
    energy_ink: ThemeTokens::DARK.func_power.fg,
    plate: Color::rgb(0x5c5132),
    plate_edge: Color::rgb(0x9c8b56),
    plate_ink: Color::rgb(0xf4ecd0),
};

impl Look {
    /// 这套外观的颜色；[`Look::Raw`] 没有。
    pub fn palette(self) -> Option<Palette> {
        match self {
            Look::Raw => None,
            Look::Classic => Some(CLASSIC),
            Look::Light => Some(LIGHT),
            Look::Dark => Some(DARK),
            Look::Glass => Some(GLASS),
            Look::HighContrast => Some(HIGH_CONTRAST),
        }
    }

    /// 这套外观对应的结构化语义色板（见 [`crate::tokens::ThemeTokens`]）。
    pub const fn tokens(self) -> &'static ThemeTokens {
        ThemeTokens::for_look(self)
    }

    /// 扁平外观：单色细边，不画斜面。
    pub fn flat(self) -> bool {
        matches!(
            self,
            Look::Light | Look::Dark | Look::Glass | Look::HighContrast
        )
    }

    pub(crate) fn text(self, c: Color) -> Color {
        let Some(p) = self.palette() else { return c };
        match c {
            TEXT | INK => p.ink,
            TEXT_DIM | INK_DIM => p.dim,
            ACCENT | ACCENT_DIM | CYAN => p.accent,
            WARN | BAD_INK => p.warn,
            GOOD | GOOD_INK => p.good,
            ENERGY => p.energy_ink,
            PLATE_TEXT => p.plate_ink,
            other => other,
        }
    }

    pub(crate) fn fill(self, c: Color) -> Color {
        let Some(p) = self.palette() else { return c };
        match c {
            PANEL | STEEL => p.panel,
            PANEL_EDGE => p.edge,
            SLOT | WELL => p.well,
            SLOT_HOVER | WELL_HOVER => p.well_hover,
            STEEL_DARK | PANEL_LIGHT => p.band,
            STEEL_LIGHT => p.border,
            ACCENT | CYAN => p.accent,
            ACCENT_DIM | CYAN_DIM => p.accent_dim,
            PLATE => p.plate,
            TIP_BG => p.panel.with_alpha(TIP_BG.3),
            c if !self.flat() => c,
            c if c == RAISED.fill => p.panel,
            c if c == SUNKEN.fill => p.well,
            SLOT_LIT => p.well_hover,
            BAND => p.band,
            INK => p.ink,
            INK_DIM | TEXT => p.dim,
            other => other,
        }
    }

    pub(crate) fn frame(self, c: Color) -> Color {
        let Some(p) = self.palette() else { return c };
        match c {
            PANEL_EDGE | STEEL_DARK => p.edge,
            PANEL_LIGHT | STEEL_LIGHT => p.border,
            ACCENT | CYAN => p.accent,
            ACCENT_DIM => p.accent_dim,
            CYAN_DIM => {
                if self.flat() {
                    p.accent
                } else {
                    RAISED.light
                }
            }
            PLATE_EDGE => p.plate_edge,
            INK | TEXT => p.ink,
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: Color) -> f32 {
        let ch = |v: u8| {
            let x = v as f32 / 255.0;
            if x <= 0.03928 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c.0) + 0.7152 * ch(c.1) + 0.0722 * ch(c.2)
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (la, lb) = (lum(a), lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn light_fill_remaps_edge_accent_and_steel_tokens() {
        let p = Look::Light.palette().unwrap();
        assert_eq!(Look::Light.fill(PANEL_EDGE), p.edge);
        assert_ne!(Look::Light.fill(PANEL_EDGE), PANEL_EDGE);
        assert_eq!(Look::Light.fill(ACCENT), p.accent);
        assert_eq!(Look::Light.fill(ACCENT_DIM), p.accent_dim);
        assert_eq!(Look::Light.fill(STEEL_LIGHT), p.border);
        assert_eq!(Look::Light.fill(CYAN), p.accent);
        assert_eq!(Look::Light.fill(CYAN_DIM), p.accent_dim);
        assert_eq!(Look::Light.fill(PLATE), p.plate);
        assert_eq!(Look::Light.frame(ACCENT), p.accent);
        assert_eq!(Look::Light.frame(TEXT), p.ink);
        assert_ne!(
            Look::Light.fill(PANEL_LIGHT),
            Look::Light.fill(PANEL),
            "选中底色与主面板应有明暗层级"
        );
    }

    #[test]
    fn raw_look_leaves_all_tokens_untouched() {
        for c in [
            PANEL,
            PANEL_EDGE,
            PANEL_LIGHT,
            ACCENT,
            ACCENT_DIM,
            STEEL,
            STEEL_LIGHT,
            CYAN,
            TIP_BG,
        ] {
            assert_eq!(Look::Raw.fill(c), c);
            assert_eq!(Look::Raw.frame(c), c);
            assert_eq!(Look::Raw.text(c), c);
        }
    }

    #[test]
    fn all_non_raw_palettes_have_readable_contrast() {
        for look in [
            Look::Classic,
            Look::Light,
            Look::Dark,
            Look::Glass,
            Look::HighContrast,
        ] {
            let p = look.palette().unwrap();
            assert!(contrast(p.ink, p.panel) >= 4.5, "{look:?} ink/panel");
            assert!(contrast(p.dim, p.panel) >= 4.0, "{look:?} dim/panel");
            assert!(contrast(p.accent, p.panel) >= 4.5, "{look:?} accent/panel");
            assert!(contrast(p.ink, p.band) >= 4.5, "{look:?} ink/band");
            assert!(contrast(p.ink, p.well) >= 4.0, "{look:?} ink/well");
            assert!(contrast(p.plate_ink, p.plate) >= 4.5, "{look:?} plate");
        }
    }
}
