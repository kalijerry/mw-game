//! 「暮锻曜仪」设计系统终验回归测试（Issue #3272）。
//!
//! 覆盖：暗/浅/经典全量前景×底面 WCAG 2.1 对比度门禁、3 档外观 Token 映射与 `LookCard`
//! 渲染、旧 `gui.json` 7 标准色键与默认包 18 元素键兼容、无头 `TextMeasure` 与响应式断点。

use mw_items::ItemRegistry;
use mw_ui::draw::Color;
use mw_ui::look_card::{card_rect, draw as draw_look_card, LookCard};
use mw_ui::measure::{FallbackMeasure, TextMeasure};
use mw_ui::skin::Look;
use mw_ui::theme::TEXT_SIZE;
use mw_ui::tokens::{
    gui_json_color_tokens, Breakpoint, ColorToken, Elevation, Radius, ThemeTokens, TypeScale,
    GUI_JSON_ELEMENTS, GUI_JSON_STANDARD_COLORS, SLOT_MIN, TOUCH_TARGET_MIN,
};
use mw_ui::{DrawList, FontStyle};
use serde_json::Value;
use std::path::Path;

mod design_system_helpers;
use design_system_helpers::{assert_theme_wcag, is_hex6_or_8, solid_tokens};

#[test]
fn wcag_2_1_contrast_matrix_covers_all_dark_light_and_classic_pairs() {
    let dark = assert_theme_wcag("暮锻 Dark", &ThemeTokens::DARK);
    let light = assert_theme_wcag("瓷昼 Light", &ThemeTokens::LIGHT);
    let classic = assert_theme_wcag("经典 Classic", &ThemeTokens::CLASSIC);
    assert_eq!(dark + light, 54, "暗/浅主矩阵应完整校验 54 组前景×底面");
    assert_eq!(
        dark + light + classic,
        81,
        "含经典档合计应完整校验 81 组前景×底面"
    );
}

#[test]
fn solid_tokens_ban_pure_black_white_and_keep_derivative_alphas() {
    let (black, white) = (Color::rgb(0x000000), Color::rgb(0xffffff));
    for t in [
        &ThemeTokens::DARK,
        &ThemeTokens::LIGHT,
        &ThemeTokens::CLASSIC,
    ] {
        for c in solid_tokens(t) {
            assert_ne!(c, black, "禁止纯黑 #000000");
            assert_ne!(c, white, "禁止纯白 #FFFFFF");
        }
        for s in [
            t.accent_primary,
            t.func_power,
            t.func_logistics,
            t.func_fluid,
            t.func_process,
            t.func_vault,
            t.func_danger,
        ] {
            assert_eq!((s.bg.3, s.border.3), (41, 140), "衍生底 16% / 边 55%");
            assert_eq!((s.bg.0, s.bg.1, s.bg.2), (s.fg.0, s.fg.1, s.fg.2));
            assert_eq!(
                (s.border.0, s.border.1, s.border.2),
                (s.fg.0, s.fg.1, s.fg.2)
            );
        }
    }
}

#[test]
fn three_look_token_mapping_and_look_card_stay_consistent() {
    assert!(Look::Raw.palette().is_none() && !Look::Raw.flat() && !Look::Classic.flat());
    assert!(Look::Light.flat() && Look::Dark.flat());
    assert_eq!(Look::Dark.tokens(), &ThemeTokens::DARK);
    assert_eq!(Look::Raw.tokens(), &ThemeTokens::DARK);
    assert_eq!(Look::Light.tokens(), &ThemeTokens::LIGHT);
    assert_eq!(Look::Classic.tokens(), &ThemeTokens::CLASSIC);

    for (look, t) in [
        (Look::Dark, &ThemeTokens::DARK),
        (Look::Light, &ThemeTokens::LIGHT),
    ] {
        let p = look.palette().expect("非 Raw 外观必须有 Palette");
        assert_eq!(
            (p.panel, p.well, p.well_hover, p.band),
            (
                t.surface_base,
                t.surface_recessed,
                t.surface_elevated,
                t.surface_console
            )
        );
        assert_eq!(
            (p.edge, p.border, p.ink, p.dim),
            (
                t.border_default,
                t.border_subtle,
                t.text_primary,
                t.text_secondary
            )
        );
        assert_eq!(
            (p.accent, p.accent_dim, p.good, p.warn, p.energy_ink),
            (
                t.accent_primary.fg,
                t.accent_dim,
                t.func_logistics.fg,
                t.func_danger.fg,
                t.func_power.fg
            )
        );
    }

    let reg = ItemRegistry::default();
    let card = LookCard {
        icon: None,
        lines: vec![
            "精炼炉".into(),
            "base:refiner · 工业".into(),
            "速率 60/分 · 功率 30 W".into(),
        ],
    };
    for size in [(1280.0, 720.0), (640.0, 360.0)] {
        let r = card_rect(&card, size);
        assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= size.0 && r.bottom() <= size.1);
        for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
            let mut out = DrawList::default();
            out.set_look(look);
            draw_look_card(&card, &reg, size, &mut out);
            assert!(out.clips_balanced() && out.look() == look);
            assert!(out.skins.iter().any(|s| s.element == "look_card"));
        }
    }
}

#[test]
fn legacy_gui_json_keys_match_tokens_and_default_pack() {
    let mut tokens = ThemeTokens::DARK;
    for key in GUI_JSON_STANDARD_COLORS {
        assert!(
            !gui_json_color_tokens(key).is_empty(),
            "缺少 Token 映射: {key}"
        );
    }
    let accent = Color::rgb(0x40b8ff);
    assert!(tokens.apply_gui_json_color("accent", accent));
    assert_eq!(tokens.color(ColorToken::AccentPrimary), accent);
    assert_eq!(tokens.color(ColorToken::BorderFocus), accent);
    assert_eq!(tokens.color(ColorToken::AccentBg), accent.with_alpha(41));
    assert!(tokens.apply_gui_json_color("panel", Color::rgb(0x1b242c)));
    assert_eq!(
        (tokens.surface_base, tokens.surface_console),
        (Color::rgb(0x1b242c), Color::rgb(0x1b242c))
    );
    for key in ["panel_light", "slot", "slot_hover", "tip_bg", "accent_dim"] {
        assert!(tokens.apply_gui_json_color(key, Color::rgb(0x283540)));
    }
    assert!(!tokens.apply_gui_json_color("nonexistent_key", Color::rgb(0x112233)));

    let gui_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default/gui.json");
    let raw = std::fs::read_to_string(&gui_path).expect("读取默认包 gui.json");
    let doc: Value = serde_json::from_str(&raw).expect("解析默认包 gui.json");
    let colors = doc["colors"].as_object().expect("colors 应为对象");
    for key in GUI_JSON_STANDARD_COLORS {
        let val = colors[key].as_str().expect("颜色值应为字符串");
        assert!(is_hex6_or_8(val), "colors.{key} 格式非法: {val}");
    }
    let elements = doc["elements"].as_object().expect("elements 应为对象");
    for key in GUI_JSON_ELEMENTS {
        assert!(elements.contains_key(key), "默认包缺少旧版元素键: {key}");
    }
    let light_elems = doc["variants"]["light"]["elements"]
        .as_object()
        .expect("缺少 light 变体");
    assert!(!light_elems.is_empty());
}

#[test]
fn headless_text_measure_and_design_metrics_regressions() {
    let m = FallbackMeasure;
    assert_eq!(m.width("", FontStyle::Regular, TEXT_SIZE), 0.0);
    assert_eq!(m.width("abc", FontStyle::Regular, 0.0), 0.0);
    assert_eq!(m.width("abc", FontStyle::Regular, -4.0), 0.0);
    assert_eq!(m.width("铁锭", FontStyle::Regular, TEXT_SIZE), 26.0);
    assert!(
        m.width("标题", FontStyle::Semibold, TEXT_SIZE)
            > m.width("标题", FontStyle::Regular, TEXT_SIZE)
    );
    assert_eq!(
        m.width("12345.0", FontStyle::MonoNumeric, TypeScale::Body.size()),
        m.width("88888.9", FontStyle::MonoNumeric, TypeScale::Body.size())
    );
    assert!(m.line_height(FontStyle::Regular, 12.0) > m.line_height(FontStyle::MonoNumeric, 12.0));
    let cut = m.ellipsize("高温精炼机组参数模板", FontStyle::Regular, TEXT_SIZE, 60.0);
    assert!(cut.ends_with('…') && m.width(&cut, FontStyle::Regular, TEXT_SIZE) <= 60.0);
    assert_eq!(m.ellipsize("短", FontStyle::Regular, TEXT_SIZE, 60.0), "短");
    assert_eq!(m.ellipsize("abc", FontStyle::Regular, TEXT_SIZE, 0.0), "");

    let scales = [
        TypeScale::Display,
        TypeScale::H1,
        TypeScale::H2,
        TypeScale::Title,
        TypeScale::Body,
        TypeScale::Caption,
        TypeScale::Micro,
    ];
    for pair in scales.windows(2) {
        assert!(pair[0].size() > pair[1].size() && pair[0].line_height() > pair[0].size());
    }
    assert_eq!(
        [
            Radius::R0.px(),
            Radius::R1.px(),
            Radius::R2.px(),
            Radius::R3.px(),
            Radius::R4.px()
        ],
        [0.0, 2.0, 4.0, 6.0, 999.0]
    );
    assert!(Elevation::E0.shadow(Radius::R0.corners()).is_none());
    assert!(Elevation::E2.shadow(Radius::R2.corners()).is_none());
    assert!(Elevation::E3.shadow(Radius::R3.corners()).is_some());
    assert!(Elevation::E4.shadow(Radius::R3.corners()).is_some());
    assert_eq!(Breakpoint::from_size(640.0, 360.0), Breakpoint::Compact);
    assert_eq!(Breakpoint::from_size(844.0, 390.0), Breakpoint::Compact);
    assert_eq!(Breakpoint::from_size(960.0, 540.0), Breakpoint::Standard);
    assert_eq!(Breakpoint::from_size(1280.0, 800.0), Breakpoint::Standard);
    assert_eq!(Breakpoint::from_size(1920.0, 1080.0), Breakpoint::Wide);
    assert_eq!((TOUCH_TARGET_MIN, SLOT_MIN), (44.0, 36.0));
}
