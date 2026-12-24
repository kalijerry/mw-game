//! S16 整包换肤与 v1 兼容端到端测试共享辅助函数与临时包构建器。

use egui::epaint::Primitive;
use egui::{vec2, Context, LayerId, Order, RawInput, Rect as ERect, TextureId};
use mw_ui::draw::{Color, DrawList, IconKind, Rect};
use mw_ui::skin::Look;
use mw_uipaint::{FlatIcons, GuiSkin, PaintCache};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const ALL_SCENE_ELEMENTS: &[&str] = &[
    "panel_workbench",
    "panel_enchant",
    "panel_forge",
    "panel_console",
    "panel_cockpit",
    "panel_hud",
    "panel_inset",
    "panel_menu",
    "panel_modal",
    "bar_bg",
    "bar_energy_frame",
    "bar_energy",
    "bar_fluid_frame",
    "bar_fluid_fill",
    "bar_progress",
    "slot",
    "slot_hover",
    "slot_selected",
    "tab",
    "tab_active",
    "button",
    "button_primary",
    "button_danger",
];

pub const ALL_24_ICONS: [IconKind; 24] = [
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

pub fn default_pack_dir() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default"
    ))
}

pub fn temp_pack(tag: &str) -> PathBuf {
    let ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("mw-s16-{tag}-{}-{ns}", std::process::id()));
    fs::create_dir_all(dir.join("textures/gui/icons")).unwrap();
    dir
}

pub fn write_png(path: &Path, w: u32, h: u32, rgba: [u8; 4]) {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).unwrap();
    }
    let mut enc = png::Encoder::new(fs::File::create(path).unwrap(), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = std::iter::repeat_n(rgba, (w * h) as usize)
        .flatten()
        .collect();
    enc.write_header().unwrap().write_image_data(&data).unwrap();
}

pub fn run_frame(
    ctx: &Context,
    ppp: f32,
    mut draw_fn: impl FnMut(&egui::Painter),
) -> (Vec<egui::ClippedPrimitive>, egui::TexturesDelta) {
    let mut input = RawInput {
        screen_rect: Some(ERect::from_min_size(
            egui::pos2(0.0, 0.0),
            vec2(640.0, 480.0),
        )),
        ..Default::default()
    };
    input
        .viewports
        .entry(input.viewport_id)
        .or_default()
        .native_pixels_per_point = Some(ppp);
    let out = ctx.run_ui(input, |ui| {
        let layer = LayerId::new(Order::Foreground, egui::Id::new("s16_pack_e2e"));
        draw_fn(&ui.ctx().layer_painter(layer));
    });
    (
        ctx.tessellate(out.shapes, out.pixels_per_point),
        out.textures_delta,
    )
}

pub fn textured_mesh_ids(prims: &[egui::ClippedPrimitive]) -> Vec<TextureId> {
    let mut ids = Vec::new();
    for p in prims {
        match &p.primitive {
            Primitive::Mesh(m) if m.texture_id != TextureId::default() => ids.push(m.texture_id),
            Primitive::Mesh(_) => {}
            Primitive::Callback(_) => panic!("像素皮肤整包管线严禁产出 Primitive::Callback"),
        }
    }
    ids
}

pub fn build_scene_and_icons_list(look: Look) -> DrawList {
    let mut list = DrawList::default();
    list.set_look(look);
    for (i, &elem) in ALL_SCENE_ELEMENTS.iter().enumerate() {
        let r = Rect::new(
            8.0 + (i % 6) as f32 * 96.0,
            8.0 + (i / 6) as f32 * 52.0,
            84.0,
            40.0,
        );
        list.skin(elem, r, |out| out.fill(r, Color::rgb(0x1e2430)));
    }
    for (i, &kind) in ALL_24_ICONS.iter().enumerate() {
        let r = Rect::new(
            8.0 + (i % 12) as f32 * 24.0,
            260.0 + (i / 12) as f32 * 24.0,
            16.0,
            16.0,
        );
        list.icon(r, kind, Color::rgb(0xe09b4b));
    }
    list
}

pub fn paint_cached(
    ctx: &Context,
    cache: &mut PaintCache,
    list: &DrawList,
    skin: &GuiSkin,
) -> (Vec<TextureId>, egui::TexturesDelta) {
    let icons = FlatIcons;
    let (prims, delta) = run_frame(ctx, 1.0, |p| {
        let mut frame = list.clone();
        cache.paint_with_skin(p, &mut frame, 1.0, egui::Vec2::ZERO, &icons, Some(skin));
    });
    (textured_mesh_ids(&prims), delta)
}
