//! 端到端像素皮肤渲染管线集成测试：
//! 验证纯 `Primitive::Mesh`（零 `Primitive::Callback`）、三外观切换、`IconKind` 像素/矢量回退与 `PaintCache` 稳定性。

use egui::epaint::Primitive;
use egui::{vec2, Context, LayerId, Order, RawInput, Rect as ERect, TextureId};
use mw_ui::draw::{Color, DrawList, IconKind, Rect};
use mw_ui::skin::Look;
use mw_uipaint::{paint_with_skin, FlatIcons, GuiSkin, PaintCache};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_pack(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("mw-skinpipe-{tag}-{}-{nanos}", std::process::id()));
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

fn run_frame(
    ctx: &Context,
    ppp: f32,
    mut draw_fn: impl FnMut(&egui::Painter),
) -> (Vec<egui::ClippedPrimitive>, egui::TexturesDelta) {
    let mut input = RawInput {
        screen_rect: Some(ERect::from_min_size(
            egui::pos2(0.0, 0.0),
            vec2(400.0, 300.0),
        )),
        ..Default::default()
    };
    input
        .viewports
        .entry(input.viewport_id)
        .or_default()
        .native_pixels_per_point = Some(ppp);
    let out = ctx.run_ui(input, |ui| {
        let layer = LayerId::new(Order::Foreground, egui::Id::new("skin_pipe_test"));
        let painter = ui.ctx().layer_painter(layer);
        draw_fn(&painter);
    });
    let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
    (prims, out.textures_delta)
}

fn textured_mesh_ids(prims: &[egui::ClippedPrimitive]) -> Vec<TextureId> {
    let mut ids = Vec::new();
    for p in prims {
        match &p.primitive {
            Primitive::Mesh(mesh) => {
                if mesh.texture_id != TextureId::default() {
                    ids.push(mesh.texture_id);
                }
            }
            Primitive::Callback(_) => panic!("皮肤管线禁止产出 Primitive::Callback"),
        }
    }
    ids
}

#[test]
fn default_pack_renders_dark_and_light_variants_and_falls_back_in_classic() {
    let ctx = Context::default();
    let default = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default"
    ));
    let skin = GuiSkin::load(&ctx, std::slice::from_ref(&default), Some(&default));
    let icons = FlatIcons;

    let mut dark_list = DrawList::default();
    dark_list.set_look(Look::Dark);
    dark_list.skin("panel_console", Rect::new(10.0, 10.0, 120.0, 64.0), |out| {
        out.fill(Rect::new(10.0, 10.0, 120.0, 64.0), Color::rgb(0x112233));
    });
    let (dark_prims, _) = run_frame(&ctx, 2.0, |p| {
        paint_with_skin(p, &dark_list, 1.5, egui::Vec2::ZERO, &icons, Some(&skin));
    });
    let dark_ids = textured_mesh_ids(&dark_prims);
    assert!(
        !dark_ids.is_empty(),
        "暗色外观下 panel_console 应激活默认包 panel_console.png 并产出带纹理的 Mesh"
    );

    let mut light_list = DrawList::default();
    light_list.set_look(Look::Light);
    light_list.skin("panel_console", Rect::new(10.0, 10.0, 120.0, 64.0), |out| {
        out.fill(Rect::new(10.0, 10.0, 120.0, 64.0), Color::rgb(0xF0EEEA));
    });
    let (light_prims, _) = run_frame(&ctx, 2.0, |p| {
        paint_with_skin(p, &light_list, 1.5, egui::Vec2::ZERO, &icons, Some(&skin));
    });
    let light_ids = textured_mesh_ids(&light_prims);
    assert!(
        !light_ids.is_empty() && light_ids != dark_ids,
        "浅色外观下 panel_console 应切换到专属 porcelain light 变体纹理"
    );

    let mut classic_list = DrawList::default();
    classic_list.set_look(Look::Classic);
    classic_list.skin("panel_console", Rect::new(10.0, 10.0, 120.0, 64.0), |out| {
        out.fill(Rect::new(10.0, 10.0, 120.0, 64.0), Color::rgb(0xC6C6C6));
    });
    let (classic_prims, _) = run_frame(&ctx, 2.0, |p| {
        paint_with_skin(p, &classic_list, 1.5, egui::Vec2::ZERO, &icons, Some(&skin));
    });
    assert!(
        textured_mesh_ids(&classic_prims).is_empty(),
        "默认包无 classic 变体时应安全回退纯几何 Mesh"
    );
}

#[test]
fn icon_pixel_override_and_vector_fallback_with_cache_stability() {
    let ctx = Context::default();
    let pack = temp_pack("icon_cache");
    fs::write(
        pack.join("gui.json"),
        r##"{
            "scale": 2,
            "elements": { "panel": { "texture": "panel", "slice": [4, 4, 4, 4] } },
            "icons": {
                "close": "icon_close",
                "gear": { "texture": "icon_gear", "tint": true }
            },
            "variants": {
                "light": {
                    "elements": { "panel": { "texture": "panel_light", "slice": [4, 4, 4, 4] } }
                }
            }
        }"##,
    )
    .unwrap();
    write_png(
        &pack.join("textures/gui/panel.png"),
        16,
        16,
        [24, 30, 40, 255],
    );
    write_png(
        &pack.join("textures/gui/panel_light.png"),
        16,
        16,
        [238, 234, 226, 255],
    );
    write_png(
        &pack.join("textures/gui/icon_close.png"),
        12,
        12,
        [220, 60, 60, 255],
    );
    write_png(
        &pack.join("textures/gui/icon_gear.png"),
        12,
        12,
        [255, 255, 255, 255],
    );

    let skin = GuiSkin::load(&ctx, std::slice::from_ref(&pack), Some(&pack));
    let icons = FlatIcons;
    let mut cache = PaintCache::default();

    let mut list = DrawList::default();
    list.set_look(Look::Dark);
    list.skin("panel_menu", Rect::new(8.0, 8.0, 140.0, 80.0), |out| {
        out.fill(Rect::new(8.0, 8.0, 140.0, 80.0), Color::rgb(0x10141C));
    });
    list.icon(
        Rect::new(16.0, 16.0, 16.0, 16.0),
        IconKind::Close,
        Color::rgb(0x33AAFF),
    );
    list.icon(
        Rect::new(40.0, 16.0, 16.0, 16.0),
        IconKind::Gear,
        Color::rgb(0xE09B4B),
    );
    list.icon(
        Rect::new(64.0, 16.0, 16.0, 16.0),
        IconKind::Search,
        Color::rgb(0xCCCCCC),
    );

    let (prims1, _delta1) = run_frame(&ctx, 1.0, |p| {
        let mut frame_list = list.clone();
        cache.paint_with_skin(
            p,
            &mut frame_list,
            1.0,
            egui::Vec2::ZERO,
            &icons,
            Some(&skin),
        );
    });
    let ids_dark = textured_mesh_ids(&prims1);
    assert!(ids_dark.len() >= 3, "panel + close + gear 均应走纹理 Mesh");

    // 静止第二帧命中 PaintCache，不应产生任何额外纹理上传。
    let (prims2, delta2) = run_frame(&ctx, 1.0, |p| {
        let mut frame_list = list.clone();
        cache.paint_with_skin(
            p,
            &mut frame_list,
            1.0,
            egui::Vec2::ZERO,
            &icons,
            Some(&skin),
        );
    });
    assert_eq!(textured_mesh_ids(&prims2), ids_dark);
    assert!(delta2.set.is_empty(), "静止帧不应重复上传皮肤贴图");

    // 切换至 Light 外观后 PaintCache 立即失效并切换到 panel_light 纹理。
    list.set_look(Look::Light);
    let (prims3, _) = run_frame(&ctx, 1.0, |p| {
        let mut frame_list = list.clone();
        cache.paint_with_skin(
            p,
            &mut frame_list,
            1.0,
            egui::Vec2::ZERO,
            &icons,
            Some(&skin),
        );
    });
    let ids_light = textured_mesh_ids(&prims3);
    assert_ne!(
        ids_light[0], ids_dark[0],
        "切换 Light 外观应切换到 light 面板纹理"
    );

    let _ = fs::remove_dir_all(&pack);
}
