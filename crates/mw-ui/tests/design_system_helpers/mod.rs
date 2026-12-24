//! `design_system_regression` 辅助函数：色板 WCAG 2.1 对比度计算与默认值校验表。

use mw_ui::draw::Color;
use mw_ui::tokens::ThemeTokens;

pub fn rel_lum(c: Color) -> f64 {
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

pub fn contrast(a: Color, b: Color) -> f64 {
    let (la, lb) = (rel_lum(a), rel_lum(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

pub fn is_hex6_or_8(s: &str) -> bool {
    matches!(s.len(), 7 | 9)
        && s.starts_with('#')
        && s.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
}

pub fn assert_theme_wcag(name: &str, t: &ThemeTokens) -> usize {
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
    let mut pairs = 0usize;
    for (fg_n, fg) in fgs {
        for (bg_n, bg) in surfaces {
            let r = contrast(fg, bg);
            assert!(r >= 4.5, "{name}: {fg_n} vs {bg_n} contrast={r:.2} < 4.5");
            pairs += 1;
        }
    }
    assert!(
        contrast(t.text_on_accent, t.accent_primary.fg) >= 4.5,
        "{name}: on_accent"
    );
    assert!(
        contrast(t.text_primary, t.surface_recessed) >= 4.5,
        "{name}: recessed"
    );
    for (bg_n, bg) in surfaces {
        assert!(
            contrast(t.border_focus, bg) >= 3.0,
            "{name}: focus vs {bg_n}"
        );
    }
    pairs
}

pub fn solid_tokens(t: &ThemeTokens) -> [Color; 19] {
    [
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
    ]
}
