//! S16 整包换肤、默认像素皮肤全覆盖、热切换缓存失效与 v1 旧包向后兼容端到端验收测试。

mod pack_e2e_fixtures;

use egui::Context;
use mw_ui::draw::Color;
use mw_ui::skin::Look;
use mw_uipaint::{paint_with_skin, FlatIcons, GuiSkin, PaintCache};
use pack_e2e_fixtures::{
    build_scene_and_icons_list, default_pack_dir, paint_cached, run_frame, temp_pack,
    textured_mesh_ids, write_png, ALL_24_ICONS, ALL_SCENE_ELEMENTS,
};
use std::fs;

fn element_tex_id(skin: &GuiSkin, elem: &str, look: Look) -> Option<egui::TextureId> {
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(64.0, 32.0));
    match skin.element_shape_for_look(rect, elem, look, 1.0, 2.0)? {
        egui::Shape::Mesh(m) => Some(m.texture_id),
        _ => None,
    }
}

#[test]
fn default_pack_activates_all_scene_keys_and_24_icons_pure_mesh() {
    let ctx = Context::default();
    let default = default_pack_dir();
    let skin = GuiSkin::load(&ctx, std::slice::from_ref(&default), Some(&default));
    let icons = FlatIcons;
    assert!(skin.revision() > 0);

    for &elem in ALL_SCENE_ELEMENTS {
        let dark_id = element_tex_id(&skin, elem, Look::Dark);
        let light_id = element_tex_id(&skin, elem, Look::Light);
        assert!(dark_id.is_some(), "默认包 Dark 缺少场景皮肤元素 {elem}");
        if !matches!(elem, "bar_energy" | "bar_fluid_fill" | "bar_progress") {
            assert!(light_id.is_some(), "默认包 Light 缺少场景皮肤元素 {elem}");
        }
        assert!(
            element_tex_id(&skin, elem, Look::Classic).is_none(),
            "默认包 Classic 应回退几何绘制: {elem}"
        );
    }
    for &scene in &ALL_SCENE_ELEMENTS[..6] {
        assert_ne!(
            element_tex_id(&skin, scene, Look::Dark),
            element_tex_id(&skin, scene, Look::Light),
            "{scene} 应区分暗色暮锻与浅色瓷昼纹理"
        );
    }

    for look in [Look::Dark, Look::Light] {
        let (prims, _) = run_frame(&ctx, 2.0, |p| {
            let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(16.0, 16.0));
            for &kind in &ALL_24_ICONS {
                assert!(
                    skin.paint_icon_for_look(p, rect, kind, egui::Color32::WHITE, look),
                    "默认包 {look:?} 缺少语义图标 {kind:?}"
                );
            }
            paint_with_skin(
                p,
                &build_scene_and_icons_list(look),
                1.0,
                egui::Vec2::ZERO,
                &icons,
                Some(&skin),
            );
        });
        assert!(!textured_mesh_ids(&prims).is_empty());
    }

    let mut classic_panels = mw_ui::draw::DrawList::default();
    classic_panels.set_look(Look::Classic);
    for (i, &elem) in ALL_SCENE_ELEMENTS.iter().enumerate() {
        let r = mw_ui::draw::Rect::new(
            8.0 + (i % 6) as f32 * 96.0,
            8.0 + (i / 6) as f32 * 52.0,
            84.0,
            40.0,
        );
        classic_panels.skin(elem, r, |out| out.fill(r, Color::rgb(0xc6c6c6)));
    }
    let (classic_prims, _) = run_frame(&ctx, 2.0, |p| {
        paint_with_skin(
            p,
            &classic_panels,
            1.0,
            egui::Vec2::ZERO,
            &icons,
            Some(&skin),
        );
    });
    assert!(
        textured_mesh_ids(&classic_prims).is_empty(),
        "经典外观下默认包无 classic 面板变体应回退几何绘制"
    );
}

#[test]
fn custom_overlay_pack_full_reskin_hot_swap_and_cache_invalidation() {
    let (ctx, default, custom) = (Context::default(), default_pack_dir(), temp_pack("custom"));
    fs::write(
        custom.join("gui.json"),
        r##"{
            "scale": 2,
            "colors": { "accent": "#28d4b4", "panel": "#1a2b34", "text": "#f4f7fa" },
            "elements": {
                "panel_workbench": { "texture": "c_wb", "slice": [4, 4, 4, 4] },
                "panel_enchant": { "texture": "c_en", "slice": [4, 4, 4, 4] },
                "panel_forge": { "texture": "c_fg", "slice": [4, 4, 4, 4] },
                "panel_console": { "texture": "c_cn", "slice": [4, 4, 4, 4] },
                "panel_cockpit": { "texture": "c_cp", "slice": [4, 4, 4, 4] },
                "panel_hud": { "texture": "c_hd", "slice": [4, 4, 4, 4] },
                "panel_inset": { "texture": "c_in", "slice": [3, 3, 3, 3] }
            },
            "icons": {
                "star": { "texture": "icons/c_star", "tint": false },
                "gear": { "texture": "icons/c_gear", "tint": true }
            }
        }"##,
    )
    .unwrap();
    for (name, rgba) in [
        ("c_wb.png", [72, 48, 32, 255]),
        ("c_en.png", [52, 34, 88, 255]),
        ("c_fg.png", [92, 42, 24, 255]),
        ("c_cn.png", [30, 56, 68, 255]),
        ("c_cp.png", [24, 62, 54, 255]),
        ("c_hd.png", [20, 40, 48, 230]),
        ("c_in.png", [16, 28, 34, 255]),
        ("icons/c_star.png", [40, 212, 180, 255]),
        ("icons/c_gear.png", [255, 255, 255, 255]),
    ] {
        write_png(&custom.join("textures/gui").join(name), 16, 16, rgba);
    }

    let skin_def = GuiSkin::load(&ctx, std::slice::from_ref(&default), Some(&default));
    let skin_cus = GuiSkin::load(&ctx, &[default.clone(), custom.clone()], Some(&default));
    let skin_rev = GuiSkin::load(&ctx, std::slice::from_ref(&default), Some(&default));
    assert!(skin_cus.revision() > skin_def.revision());
    assert!(skin_rev.revision() > skin_cus.revision());
    assert_eq!(
        skin_cus.color_overrides().get("accent").copied(),
        Some(Color::rgb(0x28d4b4))
    );
    assert_eq!(skin_rev.color_overrides().get("accent"), None);

    let mut cache = PaintCache::default();
    let list = build_scene_and_icons_list(Look::Dark);
    let (ids_def, _) = paint_cached(&ctx, &mut cache, &list, &skin_def);
    let (ids_cus, _) = paint_cached(&ctx, &mut cache, &list, &skin_cus);
    assert_ne!(
        ids_cus[..7],
        ids_def[..7],
        "自定义叠层包必须覆盖 7 项场景外壳"
    );

    let (ids_cus2, delta2) = paint_cached(&ctx, &mut cache, &list, &skin_cus);
    assert_eq!(ids_cus2, ids_cus);
    assert!(delta2.set.is_empty(), "静止帧应命中 PaintCache");

    let (ids_back, _) = paint_cached(&ctx, &mut cache, &list, &skin_rev);
    assert_ne!(
        ids_back[..7],
        ids_cus[..7],
        "热切换回默认包后缓存必须立即失效"
    );

    for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
        let (ids, _) = paint_cached(
            &ctx,
            &mut cache,
            &build_scene_and_icons_list(look),
            &skin_cus,
        );
        assert!(!ids.is_empty(), "自定义覆写应在 {look:?} 下生效");
    }
    let _ = fs::remove_dir_all(&custom);
}

#[test]
fn legacy_v1_pack_backward_compatibility_and_fallback_chain() {
    let (ctx, v1) = (Context::default(), temp_pack("legacy_v1"));
    fs::write(
        v1.join("gui.json"),
        r##"{
            "scale": 2,
            "colors": {
                "panel": "#2b2d34", "panel_edge": "#15161b", "slot": "#1f2128",
                "text": "#eceef2", "accent": "#d99242", "good": "#4aa865", "warn": "#d95757"
            },
            "elements": {
                "panel": { "texture": "panel", "slice": [4, 4, 4, 4] },
                "button": { "texture": "button", "slice": [3, 3, 3, 3] },
                "button_hover": { "texture": "button", "slice": [3, 3, 3, 3] },
                "button_pressed": { "texture": "button", "slice": [3, 3, 3, 3] },
                "button_disabled": { "texture": "button", "slice": [3, 3, 3, 3] },
                "slot": { "texture": "slot", "slice": [2, 2, 2, 2] },
                "slot_hover": { "texture": "slot", "slice": [2, 2, 2, 2] },
                "slot_selected": { "texture": "slot", "slice": [2, 2, 2, 2] },
                "tab": { "texture": "button", "slice": [3, 3, 3, 3] },
                "tab_active": { "texture": "button", "slice": [3, 3, 3, 3] },
                "bar_bg": { "texture": "bar_bg", "slice": [2, 2, 2, 2] },
                "bar_progress": { "texture": "bar_fill", "slice": [1, 1, 1, 1] },
                "bar_energy": { "texture": "bar_fill", "slice": [1, 1, 1, 1] },
                "bar_good": { "texture": "bar_fill", "slice": [1, 1, 1, 1] },
                "bar_warn": { "texture": "bar_fill", "slice": [1, 1, 1, 1] },
                "crosshair": { "texture": "slot" },
                "tooltip": { "texture": "panel", "slice": [4, 4, 4, 4] },
                "look_card": { "texture": "panel", "slice": [4, 4, 4, 4] }
            }
        }"##,
    )
    .unwrap();
    for (name, rgba) in [
        ("panel.png", [43, 45, 52, 255]),
        ("button.png", [64, 68, 78, 255]),
        ("slot.png", [31, 33, 40, 255]),
        ("bar_bg.png", [24, 26, 32, 255]),
        ("bar_fill.png", [217, 146, 66, 255]),
    ] {
        write_png(&v1.join("textures/gui").join(name), 16, 16, rgba);
    }

    let skin_v1 = GuiSkin::load(&ctx, std::slice::from_ref(&v1), None);
    let panel_id = element_tex_id(&skin_v1, "panel", Look::Dark).unwrap();
    for &scene in &ALL_SCENE_ELEMENTS[..6] {
        assert_eq!(
            element_tex_id(&skin_v1, scene, Look::Dark),
            Some(panel_id),
            "旧版 v1 包下 {scene} 应经回退链命中 panel 贴图"
        );
    }
    assert!(element_tex_id(&skin_v1, "panel_inset", Look::Dark).is_none());
    for &bar in &["bar_energy_frame", "bar_fluid_frame", "bar_fluid_fill"] {
        assert!(
            element_tex_id(&skin_v1, bar, Look::Dark).is_some(),
            "v1 回退缺失 {bar}"
        );
    }
    let icons = FlatIcons;
    let (prims_v1, _) = run_frame(&ctx, 1.0, |p| {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(16.0, 16.0));
        for &kind in &ALL_24_ICONS {
            assert!(!skin_v1.paint_icon_for_look(p, rect, kind, egui::Color32::WHITE, Look::Dark));
        }
        paint_with_skin(
            p,
            &build_scene_and_icons_list(Look::Dark),
            1.0,
            egui::Vec2::ZERO,
            &icons,
            Some(&skin_v1),
        );
    });
    assert!(!textured_mesh_ids(&prims_v1).is_empty());

    let default = default_pack_dir();
    let skin_overlay = GuiSkin::load(&ctx, &[default.clone(), v1.clone()], Some(&default));
    assert_eq!(
        skin_overlay.color_overrides().get("accent").copied(),
        Some(Color::rgb(0xd99242))
    );
    for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
        let (prims, _) = run_frame(&ctx, 1.0, |p| {
            paint_with_skin(
                p,
                &build_scene_and_icons_list(look),
                1.0,
                egui::Vec2::ZERO,
                &icons,
                Some(&skin_overlay),
            );
        });
        assert!(!textured_mesh_ids(&prims).is_empty());
    }
    let _ = fs::remove_dir_all(&v1);
}
