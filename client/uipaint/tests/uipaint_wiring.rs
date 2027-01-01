//! 纯 CPU 接线与边界集成测试：九宫格几何对齐、皮肤清单解析、字体测宽、输入翻译与裁切确定性。

use egui::epaint::Primitive;
use egui::{
    pos2, vec2, Event, FontDefinitions, FontFamily, ImeEvent, Key as EKey, LayerId, Modifiers,
    MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, TouchPhase, Vec2,
};
use mw_ui::draw::{Color, DrawList, FontStyle, IconKind, Rect as UiRect};
use mw_ui::measure::TextMeasure;
use mw_ui::{Button, Key as UiKey, Modifiers as UiMods, UiEvent};
use mw_uipaint::{
    element_fallback, font_id_for, icon_kind_key, nine_slice_quads, nine_slice_quads_snapped,
    paint, parse_hex_color, parse_manifest, EguiTextMeasure, FlatIcons, Translator,
    SEMIBOLD_FONT_FAMILY,
};
use std::collections::HashSet;

#[test]
fn nine_slice_handles_empty_full_normal_narrow_and_bad_ppp() {
    let tex = [32, 32];
    let empty_rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 10.0));
    assert!(nine_slice_quads(empty_rect, tex, Some([4, 4, 4, 4]), 1.0).is_empty());
    let box40 = Rect::from_min_size(pos2(0.0, 0.0), vec2(40.0, 40.0));
    assert!(nine_slice_quads(box40, [0, 32], None, 1.0).is_empty());

    let rect = Rect::from_min_size(pos2(10.2, 20.4), vec2(60.0, 40.0));
    let full = nine_slice_quads_snapped(rect, tex, None, 1.0, 2.0);
    assert_eq!(full.len(), 1);
    assert_eq!(
        full[0].1,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
    );

    let quads = nine_slice_quads_snapped(rect, tex, Some([4, 6, 4, 6]), 1.0, 1.0);
    assert_eq!(quads.len(), 9);
    for (dst, uv) in &quads {
        assert!(dst.width() > 0.0 && dst.height() > 0.0);
        assert!(uv.min.x >= 0.0 && uv.max.x <= 1.0 && uv.min.y >= 0.0 && uv.max.y <= 1.0);
        assert!(uv.width() > 0.0 && uv.height() > 0.0);
    }

    // 窄矩形触发切边等比收缩，不应翻转或产出 NaN。
    let narrow = Rect::from_min_size(pos2(0.0, 0.0), vec2(6.0, 5.0));
    let shrunk = nine_slice_quads_snapped(narrow, [16, 16], Some([6, 6, 6, 6]), 2.0, 1.0);
    assert!(!shrunk.is_empty());
    for (dst, uv) in shrunk {
        assert!(dst.left() >= 0.0 && dst.right() <= 6.0 && dst.top() >= 0.0 && dst.bottom() <= 5.0);
        assert!(dst.width().is_finite() && dst.height().is_finite() && uv.width().is_finite());
    }

    // 非法像素密度退回 1.0，不 panic、不产出 NaN。
    for bad_ppp in [0.0, -2.0, f32::NAN, f32::INFINITY] {
        let out = nine_slice_quads_snapped(rect, tex, Some([4, 4, 4, 4]), 0.1, bad_ppp);
        assert_eq!(out.len(), 9);
        assert!(out.iter().all(|(d, _)| d.is_finite()));
    }
}

#[test]
fn parse_hex_color_and_manifest_validate_defaults_and_reject_invalid() {
    assert_eq!(
        parse_hex_color("#1a2b3c").unwrap(),
        Color(0x1a, 0x2b, 0x3c, 255)
    );
    assert_eq!(
        parse_hex_color("#AABBCC80").unwrap(),
        Color(0xaa, 0xbb, 0xcc, 0x80)
    );
    assert!(parse_hex_color("1a2b3c").is_err());
    assert!(parse_hex_color("#12345").is_err());
    assert!(parse_hex_color("#12345g").is_err());

    let empty = parse_manifest("{}").unwrap();
    assert_eq!((empty.scale, empty.pad, empty.border), (2.0, None, None));

    let raw = r##"{"scale":-1,"pad":-4,"border":1.5,"colors":{"accent":"#336699cc"},
        "elements":{"bad_slice":{"texture":"panel","slice":[1,2]},
                    "good":{"texture":"panel","slice":[2,3,4,5]}},
        "icons":{"close":"icon_close","gear":{"texture":"icon_gear","tint":true}},
        "variants":{"light":{"elements":{"good":{"texture":"panel_light"}},
                             "icons":{"close":"icon_close_light"}}}}"##;
    let m = parse_manifest(raw).unwrap();
    assert_eq!((m.scale, m.pad, m.border), (2.0, None, Some(1.5)));
    assert_eq!(m.colors.get("accent"), Some(&Color(0x33, 0x66, 0x99, 0xcc)));
    assert_eq!(m.elements["bad_slice"].slice, None);
    assert_eq!(m.elements["good"].slice, Some([2, 3, 4, 5]));
    assert!(!m.icons["close"].tint && m.icons["gear"].tint);
    assert_eq!(m.variants["light"].elements["good"].texture, "panel_light");
    assert_eq!(
        m.variants["light"].icons["close"].texture,
        "icon_close_light"
    );
    assert!(parse_manifest("{invalid").is_err());
}

#[test]
fn icon_keys_are_unique_and_element_fallback_chain_terminates() {
    use IconKind as I;
    let all_icons = [
        I::Close,
        I::Search,
        I::Lock,
        I::Unlock,
        I::Gear,
        I::Power,
        I::Logistics,
        I::Fluid,
        I::Process,
        I::Vault,
        I::Warn,
        I::Success,
        I::Info,
        I::ArrowUp,
        I::ArrowDown,
        I::ArrowLeft,
        I::ArrowRight,
        I::Star,
        I::Copy,
        I::Plus,
        I::Minus,
        I::Check,
        I::Menu,
        I::Refresh,
    ];
    let keys: HashSet<_> = all_icons.into_iter().map(icon_kind_key).collect();
    assert_eq!(keys.len(), 24);
    assert!(keys.iter().all(|k| !k.is_empty()));

    for start in [
        "toast_frame",
        "panel_menu",
        "hotbar_selected",
        "button_primary",
        "button_danger_hover",
        "button_primary_pressed",
        "bar_fluid_frame",
        "bar_xp_fill",
        "toggle_off",
    ] {
        let (mut cur, mut steps) = (start, 0);
        while let Some(next) = element_fallback(cur) {
            cur = next;
            steps += 1;
            assert!(steps < 8, "回退链超过深度上限: {start}");
        }
    }
    assert_eq!(element_fallback("toast_frame"), Some("panel_hud"));
    assert_eq!(element_fallback("panel_hud"), Some("panel"));
    assert_eq!(element_fallback("panel"), None);
}

#[test]
fn font_id_and_text_measure_handle_semibold_and_zero_boundaries() {
    let ctx = egui::Context::default();
    let _ = ctx.run_ui(RawInput::default(), |root| {
        let c = root.ctx();
        let fallback = font_id_for(c, FontStyle::Semibold, 0.0);
        assert_eq!(
            (fallback.size, fallback.family),
            (1.0, FontFamily::Proportional)
        );
        let mono = font_id_for(c, FontStyle::MonoNumeric, 14.0);
        assert_eq!(mono.family, FontFamily::Monospace);
    });

    let mut defs = FontDefinitions::default();
    let base = defs.families[&FontFamily::Proportional].clone();
    defs.families
        .insert(FontFamily::Name(SEMIBOLD_FONT_FAMILY.into()), base);
    let ctx_sb = egui::Context::default();
    ctx_sb.set_fonts(defs);
    let measure = EguiTextMeasure::new(ctx_sb.clone());
    assert_eq!(measure.width("", FontStyle::Regular, 12.0), 0.0);
    assert_eq!(measure.width("abc", FontStyle::Regular, 0.0), 0.0);
    assert_eq!(measure.line_height(FontStyle::Regular, -1.0), 0.0);
    let _ = ctx_sb.run_ui(RawInput::default(), |root| {
        let id = font_id_for(root.ctx(), FontStyle::Semibold, 13.0);
        assert_eq!(id.family, FontFamily::Name(SEMIBOLD_FONT_FAMILY.into()));
    });
}

#[test]
fn translator_clamps_scale_maps_point_wheel_ime_keys_and_is_deterministic() {
    let key = |k, repeat, modifiers| Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat,
        modifiers,
    };
    let events = [
        Event::PointerMoved(Pos2::new(10.0, 20.0)),
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -50.0),
            phase: TouchPhase::Move,
            modifiers: Modifiers::NONE,
        },
        Event::PointerButton {
            pos: Pos2::new(5.0, 5.0),
            button: PointerButton::Extra1,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
        Event::PointerButton {
            pos: Pos2::new(5.0, 5.0),
            button: PointerButton::Middle,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
        key(EKey::BrowserBack, false, Modifiers::NONE),
        key(EKey::ArrowLeft, true, Modifiers::NONE),
        key(EKey::Enter, true, Modifiers::NONE),
    ];
    let (mut a, mut b) = (Translator::new(0.1), Translator::new(0.5));
    let out_a = a.translate_in(&events, 0.0, false, false);
    assert_eq!(out_a, b.translate_in(&events, 0.0, false, false));
    assert_eq!(
        out_a,
        vec![
            UiEvent::Move { x: 20.0, y: 40.0 },
            UiEvent::Scroll(2),
            UiEvent::Move { x: 10.0, y: 10.0 },
            UiEvent::Press {
                button: Button::Middle,
                shift: false
            },
            UiEvent::Key(UiKey::Escape),
            UiEvent::Key(UiKey::Left),
        ]
    );

    a.set_scale(0.2);
    let ctrl = Modifiers {
        command: true,
        ctrl: true,
        ..Modifiers::NONE
    };
    let typed = a.translate_in(
        &[
            Event::Ime(ImeEvent::Commit("甲".into())),
            key(EKey::A, false, ctrl),
        ],
        0.5,
        true,
        true,
    );
    assert_eq!(
        typed,
        vec![
            UiEvent::Char('甲'),
            UiEvent::KeyMod {
                key: UiKey::SelectAll,
                mods: UiMods {
                    shift: false,
                    ctrl: true,
                    alt: false
                },
            },
        ]
    );
}

#[test]
fn paint_culls_disjoint_clip_and_stays_deterministic_without_callbacks() {
    let run = |list: &DrawList| {
        let ctx = egui::Context::default();
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))),
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |root| {
            let p = root.ctx().layer_painter(LayerId::background());
            paint(&p, list, 1.0, Vec2::ZERO, &FlatIcons);
        });
        let prims = ctx.tessellate(out.shapes.clone(), out.pixels_per_point);
        assert!(prims
            .iter()
            .all(|c| matches!(c.primitive, Primitive::Mesh(_))));
        out.shapes
    };

    let mut list = DrawList::default();
    assert!(run(&list).is_empty());
    list.with_clip(UiRect::new(0.0, 0.0, 10.0, 10.0), |out| {
        out.with_clip(UiRect::new(100.0, 100.0, 20.0, 20.0), |inner| {
            inner.fill(UiRect::new(100.0, 100.0, 10.0, 10.0), Color::rgb(0xff0000));
        });
    });
    list.fill(UiRect::new(20.0, 20.0, 30.0, 15.0), Color::rgb(0x00ff00));

    let (s1, s2) = (run(&list), run(&list));
    assert_eq!(s1.len(), 1, "不相交裁切区内的绘制应被跳过");
    assert_eq!(s1, s2, "相同命令列表应产出完全一致的图形");
}
