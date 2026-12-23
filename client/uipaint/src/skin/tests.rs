//! `GuiSkin` 解析、默认包像素激活、三外观变体路由、图标图集与九宫格物理像素对齐单元测试。

use super::*;
use egui::{pos2, vec2, Rect};
use mw_ui::draw::IconKind;
use mw_ui::theme;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("mw-uiskin-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(dir.join("textures/gui")).unwrap();
    dir
}

fn write_png(path: &Path, w: u32, h: u32, rgba: [u8; 4]) {
    let file = fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let data: Vec<u8> = std::iter::repeat_n(rgba, (w * h) as usize)
        .flatten()
        .collect();
    writer.write_image_data(&data).unwrap();
}

#[test]
fn parses_default_gui_manifest() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default/gui.json"
    );
    let text = fs::read_to_string(path).unwrap();
    let m = parse_manifest(&text).unwrap();
    assert_eq!(m.scale, 2.0);
    assert_eq!(m.colors.get("accent"), Some(&theme::ACCENT));
    assert_eq!(m.elements.get("panel").unwrap().slice, Some([6, 6, 6, 6]));
    assert_eq!(m.elements.get("crosshair").unwrap().slice, None);
    assert_eq!(m.icons.len(), 24);
    assert!(m.variants.contains_key("light"));
}

#[test]
fn default_pack_activates_pixel_skin_with_zero_color_overrides() {
    let ctx = egui::Context::default();
    let default = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default"
    ));
    let skin = GuiSkin::load(&ctx, std::slice::from_ref(&default), Some(&default));
    assert!(
        skin.revision() > 0,
        "默认包像素皮肤应默认激活并分配非零 revision"
    );
    assert_eq!(skin.color_override_count(), 0);
    assert!(skin.has_element_for_look("panel", Look::Dark));
    assert!(skin.has_element_for_look("panel_console", Look::Dark));
    assert!(skin.has_element_for_look("toast_frame", Look::Dark));
    assert!(skin.has_element_for_look("button_primary", Look::Dark));
    assert!(skin.has_element_for_look("bar_fluid_frame", Look::Dark));
    assert!(skin.has_element_for_look("bar_fluid_fill", Look::Dark));
    assert!(skin.has_element_for_look("hotbar_selected", Look::Dark));
    assert!(skin.has_element_for_look("title_emblem", Look::Dark));
    assert!(skin.has_element_for_look("toggle_on", Look::Dark));
    assert!(skin.has_element_for_look("scroll_thumb", Look::Dark));
    assert!(skin.has_element_for_look("vital_heart_full", Look::Dark));
    assert!(skin.has_icon_for_look(IconKind::Gear, Look::Dark));
    assert!(skin.has_icon_for_look(IconKind::Power, Look::Light));
    assert!(!skin.has_element_for_look("corner_ornament", Look::Dark));
    // 默认包已提供瓷昼浅色变体贴图，Light 下激活专属浅色贴图；Classic 无专属变体时安全回退几何绘制。
    assert!(skin.has_element_for_look("panel", Look::Light));
    assert!(skin.has_element_for_look("panel_console", Look::Light));
    assert!(!skin.has_element_for_look("panel", Look::Classic));
    assert_eq!(skin.remap_color(Look::Raw, theme::ACCENT), theme::ACCENT);
}

#[test]
fn custom_gui_colors_and_texture_override_activate() {
    let ctx = egui::Context::default();
    let default = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default"
    ));
    let custom = temp_dir("override");
    fs::write(
        custom.join("gui.json"),
        r##"{"scale":1,"colors":{"accent":"#33ccff","text":"#112233"},"elements":{"panel":{"texture":"panel","slice":[4,4,4,4]}}}"##,
    )
    .unwrap();
    write_png(
        &custom.join("textures/gui/panel.png"),
        16,
        16,
        [20, 80, 140, 255],
    );
    let skin = GuiSkin::load(&ctx, &[default.clone(), custom.clone()], Some(&default));
    assert_eq!(skin.color_override_count(), 2);
    assert!(skin.has_element_for_look("panel", Look::Dark));
    assert!(skin.has_element_for_look("panel", Look::Light));
    assert!(skin.has_element_for_look("panel", Look::Classic));
    assert_eq!(
        skin.remap_color(Look::Raw, theme::ACCENT),
        Color(0x33, 0xcc, 0xff, 255)
    );
    assert_eq!(
        skin.remap_color(Look::Raw, theme::ACCENT.with_alpha(120)),
        Color(0x33, 0xcc, 0xff, 120)
    );
    let _ = fs::remove_dir_all(&custom);
}

#[test]
fn three_look_variants_and_suffix_routing() {
    let ctx = egui::Context::default();
    let pack = temp_dir("variants");
    fs::write(
        pack.join("gui.json"),
        r##"{
            "scale": 2,
            "elements": {
                "panel": { "texture": "panel", "slice": [4, 4, 4, 4] },
                "panel_classic": { "texture": "panel_classic", "slice": [3, 3, 3, 3] }
            },
            "variants": {
                "light": {
                    "elements": { "panel": { "texture": "panel_light", "slice": [2, 2, 2, 2] } }
                }
            }
        }"##,
    )
    .unwrap();
    write_png(
        &pack.join("textures/gui/panel.png"),
        16,
        16,
        [20, 24, 30, 255],
    );
    write_png(
        &pack.join("textures/gui/panel_light.png"),
        16,
        16,
        [235, 232, 224, 255],
    );
    write_png(
        &pack.join("textures/gui/panel_classic.png"),
        16,
        16,
        [150, 150, 150, 255],
    );
    let skin = GuiSkin::load(&ctx, std::slice::from_ref(&pack), Some(&pack));
    let (dark_el, _, _) = skin.resolve_element("panel_console", Look::Dark).unwrap();
    let (light_el, _, _) = skin.resolve_element("panel_console", Look::Light).unwrap();
    let (classic_el, _, _) = skin
        .resolve_element("panel_console", Look::Classic)
        .unwrap();
    assert_eq!(dark_el.texture, "panel");
    assert_eq!(light_el.texture, "panel_light");
    assert_eq!(classic_el.texture, "panel_classic");
    let _ = fs::remove_dir_all(&pack);
}

#[test]
fn parses_and_resolves_all_24_icons_with_variants() {
    let all_kinds = [
        IconKind::Close,
        IconKind::Search,
        IconKind::Lock,
        IconKind::Unlock,
        IconKind::Gear,
        IconKind::Power,
        IconKind::Logistics,
        IconKind::Fluid,
        IconKind::Process,
        IconKind::Vault,
        IconKind::Warn,
        IconKind::Success,
        IconKind::Info,
        IconKind::ArrowUp,
        IconKind::ArrowDown,
        IconKind::ArrowLeft,
        IconKind::ArrowRight,
        IconKind::Star,
        IconKind::Copy,
        IconKind::Plus,
        IconKind::Minus,
        IconKind::Check,
        IconKind::Menu,
        IconKind::Refresh,
    ];
    let unique: HashSet<&str> = all_kinds.iter().map(|&k| icon_kind_key(k)).collect();
    assert_eq!(unique.len(), 24);

    let ctx = egui::Context::default();
    let pack = temp_dir("icons");
    fs::write(
        pack.join("gui.json"),
        r##"{
            "scale": 2,
            "icons": {
                "close": "icon_close",
                "gear": { "texture": "icon_gear", "tint": true }
            },
            "variants": {
                "light": {
                    "icons": { "close": { "texture": "icon_close_light", "tint": true } }
                }
            }
        }"##,
    )
    .unwrap();
    write_png(
        &pack.join("textures/gui/icon_close.png"),
        12,
        12,
        [240, 240, 240, 255],
    );
    write_png(
        &pack.join("textures/gui/icon_close_light.png"),
        12,
        12,
        [40, 40, 40, 255],
    );
    write_png(
        &pack.join("textures/gui/icon_gear.png"),
        12,
        12,
        [255, 255, 255, 255],
    );

    let skin = GuiSkin::load(&ctx, std::slice::from_ref(&pack), Some(&pack));
    let (close_dark, _, _) = skin.resolve_icon(IconKind::Close, Look::Dark).unwrap();
    let (close_light, _, _) = skin.resolve_icon(IconKind::Close, Look::Light).unwrap();
    let (gear_dark, _, _) = skin.resolve_icon(IconKind::Gear, Look::Dark).unwrap();
    assert_eq!(close_dark.texture, "icon_close");
    assert!(!close_dark.tint);
    assert_eq!(close_light.texture, "icon_close_light");
    assert!(close_light.tint);
    assert!(gear_dark.tint);
    assert!(!skin.has_icon_for_look(IconKind::Search, Look::Dark));
    let _ = fs::remove_dir_all(&pack);
}

#[test]
fn nine_slice_snaps_to_physical_pixels_and_clamps_narrow_rects() {
    let narrow = Rect::from_min_size(pos2(0.0, 0.0), vec2(6.0, 6.0));
    let quads = nine_slice_quads(narrow, [16, 16], Some([4, 4, 4, 4]), 2.0);
    assert!(!quads.is_empty());
    for (dst, uv) in &quads {
        assert!(dst.width() > 0.0 && dst.height() > 0.0);
        assert!(uv.width() > 0.0 && uv.height() > 0.0);
        assert!(dst.left() >= narrow.left() - 1e-4 && dst.right() <= narrow.right() + 1e-4);
    }

    for &ppp in &[1.0_f32, 2.0] {
        for &scale in &[1.0_f32, 1.5, 2.0] {
            let r = Rect::from_min_size(pos2(10.3, 12.7), vec2(84.4, 38.6));
            let snapped = nine_slice_quads_snapped(r, [16, 16], Some([3, 4, 5, 2]), scale, ppp);
            assert_eq!(snapped.len(), 9);
            for (dst, _) in &snapped {
                for coord in [dst.left(), dst.right(), dst.top(), dst.bottom()] {
                    let px = coord * ppp;
                    assert!(
                        (px - px.round()).abs() < 1e-4,
                        "坐标 {coord} 在 ppp={ppp} scale={scale} 下未对齐物理像素"
                    );
                }
            }
            // 验证相邻九宫格共享精确边界，无缝隙。
            assert_eq!(snapped[0].0.right(), snapped[1].0.left());
            assert_eq!(snapped[1].0.right(), snapped[2].0.left());
            assert_eq!(snapped[0].0.bottom(), snapped[3].0.top());
            assert_eq!(snapped[3].0.bottom(), snapped[6].0.top());
        }
    }
}
