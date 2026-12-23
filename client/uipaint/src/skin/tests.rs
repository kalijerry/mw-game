//! `GuiSkin` 解析、默认包零改动回退、颜色覆盖与九宫格几何单元测试。

use super::*;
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
    let data: Vec<u8> = std::iter::repeat(rgba)
        .take((w * h) as usize)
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
    assert_eq!(m.elements.get("panel").unwrap().slice, Some([4, 4, 4, 4]));
    assert_eq!(m.elements.get("crosshair").unwrap().slice, None);
}

#[test]
fn unmodified_default_pack_has_zero_overrides() {
    let ctx = egui::Context::default();
    let default = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default"
    ));
    let skin = GuiSkin::load(&ctx, &[default.clone()], Some(&default));
    assert_eq!(skin.color_override_count(), 0);
    assert!(!skin.has_element_override("panel"));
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
    assert!(skin.has_element_override("panel"));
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
fn nine_slice_clamps_on_small_rects_without_inverting() {
    let r = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(6.0, 6.0));
    let quads = nine_slice_quads(r, [16, 16], Some([4, 4, 4, 4]), 2.0);
    assert!(!quads.is_empty());
    for (dst, uv) in quads {
        assert!(dst.width() > 0.0 && dst.height() > 0.0);
        assert!(uv.width() > 0.0 && uv.height() > 0.0);
        assert!(dst.left() >= r.left() - 1e-4 && dst.right() <= r.right() + 1e-4);
    }
}
