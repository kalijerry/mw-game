//! 色板 WCAG 2.1 对比度门禁、禁用纯黑/纯白、`gui.json` 映射与响应式断点单测。

use super::*;
use crate::draw::Color;
use crate::skin::Look;

fn rel_lum(c: Color) -> f64 {
    let lin = |v: u8| {
        let x = f64::from(v) / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.0) + 0.7152 * lin(c.1) + 0.0722 * lin(c.2)
}

fn contrast(a: Color, b: Color) -> f64 {
    let (la, lb) = (rel_lum(a), rel_lum(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn assert_theme_wcag(name: &str, t: &ThemeTokens) {
    let surfaces = [
        ("surface.base", t.surface_base),
        ("surface.console", t.surface_console),
        ("surface.elevated", t.surface_elevated),
    ];
    let fgs = [
        ("text.primary", t.text_primary),
        ("text.secondary", t.text_secondary),
        ("accent.primary", t.accent_primary.fg),
        ("func.power", t.func_power.fg),
        ("func.logistics", t.func_logistics.fg),
        ("func.fluid", t.func_fluid.fg),
        ("func.process", t.func_process.fg),
        ("func.vault", t.func_vault.fg),
        ("func.danger", t.func_danger.fg),
    ];

    for (fn_name, fg) in fgs {
        for (sn_name, bg) in surfaces {
            let ratio = contrast(fg, bg);
            assert!(
                ratio >= 4.5,
                "{name}: {fn_name} vs {sn_name} contrast={ratio:.2} < 4.5"
            );
        }
    }
    let on_accent = contrast(t.text_on_accent, t.accent_primary.fg);
    assert!(
        on_accent >= 4.5,
        "{name}: text.on_accent vs accent.primary contrast={on_accent:.2} < 4.5"
    );
    for (sn_name, bg) in surfaces {
        let focus = contrast(t.border_focus, bg);
        assert!(
            focus >= 3.0,
            "{name}: border.focus vs {sn_name} contrast={focus:.2} < 3.0"
        );
    }
    let rec = contrast(t.text_primary, t.surface_recessed);
    assert!(
        rec >= 4.5,
        "{name}: text.primary vs surface.recessed contrast={rec:.2} < 4.5"
    );
}

#[test]
fn all_themes_pass_wcag_2_1_contrast_gate() {
    assert_theme_wcag("暮锻 Dark", &ThemeTokens::DARK);
    assert_theme_wcag("瓷昼 Light", &ThemeTokens::LIGHT);
    assert_theme_wcag("经典 Classic", &ThemeTokens::CLASSIC);
    assert_theme_wcag("玻璃 Glass", &ThemeTokens::GLASS);
    assert_theme_wcag("高对比 HighContrast", &ThemeTokens::HIGH_CONTRAST);
    assert_eq!(ThemeTokens::for_look(Look::Dark), &ThemeTokens::DARK);
    assert_eq!(ThemeTokens::for_look(Look::Raw), &ThemeTokens::DARK);
    assert_eq!(ThemeTokens::for_look(Look::Light), &ThemeTokens::LIGHT);
    assert_eq!(ThemeTokens::for_look(Look::Glass), &ThemeTokens::GLASS);
    assert_eq!(ThemeTokens::for_look(Look::Classic), &ThemeTokens::CLASSIC);
    assert_eq!(
        ThemeTokens::for_look(Look::HighContrast),
        &ThemeTokens::HIGH_CONTRAST
    );
}

#[test]
fn solid_tokens_forbid_pure_black_and_pure_white() {
    let pure_black = Color::rgb(0x000000);
    let pure_white = Color::rgb(0xffffff);
    for t in [
        &ThemeTokens::DARK,
        &ThemeTokens::LIGHT,
        &ThemeTokens::CLASSIC,
        &ThemeTokens::GLASS,
        &ThemeTokens::HIGH_CONTRAST,
    ] {
        let solids = [
            t.surface_base,
            t.surface_console,
            t.surface_elevated,
            t.surface_recessed,
            t.border_subtle,
            t.border_default,
            t.border_focus,
            t.text_primary,
            t.text_secondary,
            t.text_disabled,
            t.text_on_accent,
            t.accent_primary.fg,
            t.accent_dim,
            t.func_power.fg,
            t.func_logistics.fg,
            t.func_fluid.fg,
            t.func_process.fg,
            t.func_vault.fg,
            t.func_danger.fg,
        ];
        for c in solids {
            assert_ne!(c, pure_black, "禁止纯黑 #000000");
            assert_ne!(c, pure_white, "禁止纯白 #FFFFFF");
        }
    }
}

#[test]
fn semantic_derivatives_use_16_percent_bg_and_55_percent_border() {
    let s = ThemeTokens::DARK.func_power;
    assert_eq!(s.bg.3, 41);
    assert_eq!(s.border.3, 140);
    assert_eq!((s.bg.0, s.bg.1, s.bg.2), (s.fg.0, s.fg.1, s.fg.2));
    assert_eq!(
        (s.border.0, s.border.1, s.border.2),
        (s.fg.0, s.fg.1, s.fg.2)
    );
}

#[test]
fn gui_json_standard_and_extended_keys_map_cleanly() {
    let mut tokens = ThemeTokens::DARK;
    for key in GUI_JSON_STANDARD_COLORS {
        assert!(!gui_json_color_tokens(key).is_empty(), "缺少映射: {key}");
    }
    let custom_accent = Color::rgb(0x33ccff);
    assert!(tokens.apply_gui_json_color("accent", custom_accent));
    assert_eq!(tokens.color(ColorToken::AccentPrimary), custom_accent);
    assert_eq!(tokens.color(ColorToken::BorderFocus), custom_accent);
    assert_eq!(
        tokens.color(ColorToken::AccentBg),
        custom_accent.with_alpha(41)
    );
    assert!(tokens.apply_gui_json_color("energy", Color::rgb(0xffdd44)));
    assert_eq!(tokens.func_power.fg, Color::rgb(0xffdd44));
    assert!(tokens.apply_gui_json_color("good", Color::rgb(0x44cc66)));
    assert_eq!(tokens.func_logistics.fg, Color::rgb(0x44cc66));
    assert!(tokens.apply_gui_json_color("warn", Color::rgb(0xee5555)));
    assert_eq!(tokens.func_danger.fg, Color::rgb(0xee5555));
    assert!(tokens.apply_gui_json_color("shadow", Color::rgb(0x111820)));
    assert_eq!(tokens.border_default, Color::rgb(0x111820));
    assert!(tokens.apply_gui_json_color("text", Color::rgb(0xf0ece0)));
    assert_eq!(tokens.text_primary, Color::rgb(0xf0ece0));
    assert!(tokens.apply_gui_json_color("text_dim", Color::rgb(0x98a8b2)));
    assert_eq!(tokens.text_secondary, Color::rgb(0x98a8b2));
    assert!(tokens.apply_gui_json_color("panel", Color::rgb(0x18222a)));
    assert_eq!(tokens.surface_base, Color::rgb(0x18222a));
    assert_eq!(tokens.surface_console, Color::rgb(0x18222a));
    assert!(!tokens.apply_gui_json_color("unknown_key", custom_accent));
    assert_eq!(GUI_JSON_ELEMENTS.len(), 18);
}

#[test]
fn breakpoints_and_metrics_follow_spec() {
    assert_eq!(Breakpoint::from_size(640.0, 480.0), Breakpoint::Compact);
    assert_eq!(Breakpoint::from_size(800.0, 390.0), Breakpoint::Compact);
    assert_eq!(Breakpoint::from_size(720.0, 420.0), Breakpoint::Standard);
    assert_eq!(Breakpoint::from_size(1280.0, 800.0), Breakpoint::Standard);
    assert_eq!(Breakpoint::from_size(1920.0, 1080.0), Breakpoint::Wide);
    assert_eq!(TypeScale::Body.size(), 12.5);
    assert_eq!(Radius::R2.px(), 4.0);
    assert!(Elevation::E2.shadow(Radius::R2.corners()).is_none());
    assert!(Elevation::E3.shadow(Radius::R3.corners()).is_some());
}
