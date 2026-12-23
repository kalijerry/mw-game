//! 全局 `egui::Visuals` 主题桥：将「暮锻曜仪」结构化 Token 与可选材质包覆盖同步到 `egui`。
//!
//! 在 `storage::fonts(&ctx)`（含 `metal_backend/preview.rs`）、`storage::init_gui(&ctx)` 与
//! 外观设置切换时无条件执行，消除残留宿主浮层与开发预览窗的默认灰黑裸态。

pub(super) use super::hud_style::{
    modal_button, modal_button_skin, paint_hud_panel, paint_hud_skin, paint_modal_card,
    paint_modal_card_skin,
};
pub(crate) use super::hud_style::{mono_font, semibold_font, HudPalette};
use egui::{Color32, CornerRadius, Stroke, Visuals};
use mw_ui::draw::Color;
use mw_ui::skin::Look;
use mw_ui::tokens::{ThemeTokens, RADIUS_R2, RADIUS_R3};
use mw_uipaint::GuiSkin;

fn c32(c: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0, c.1, c.2, c.3)
}

/// 依据当前生效外观 [`Look`] 与可选材质包 [`GuiSkin`] 生成完整 `egui::Visuals`。
pub fn visuals_for(look: Look, skin: Option<&GuiSkin>) -> Visuals {
    let mut t = *ThemeTokens::for_look(look);
    if let Some(s) = skin {
        for (k, &v) in s.color_overrides() {
            t.apply_gui_json_color(k, v);
        }
    }
    let light = matches!(look, Look::Light | Look::Classic);
    let mut v = if light {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    let base = c32(t.surface_base);
    let elevated = c32(t.surface_elevated);
    let recessed = c32(t.surface_recessed);
    let console = c32(t.surface_console);
    let border_subtle = c32(t.border_subtle);
    let border_default = c32(t.border_default);
    let focus = c32(t.border_focus);
    let text = c32(t.text_primary);
    let text_dim = c32(t.text_secondary);
    let accent = c32(t.accent_primary.fg);
    let accent_dim = c32(t.accent_dim);

    let r_win = CornerRadius::same(RADIUS_R3 as u8);
    let r_ctrl = CornerRadius::same(RADIUS_R2 as u8);

    v.panel_fill = base;
    v.window_fill = base;
    v.window_stroke = Stroke::new(1.0, border_default);
    v.window_corner_radius = r_win;
    v.faint_bg_color = console;
    v.extreme_bg_color = recessed;
    v.override_text_color = Some(text);
    v.hyperlink_color = accent;
    v.warn_fg_color = c32(t.func_power.fg);
    v.error_fg_color = c32(t.func_danger.fg);
    v.selection.bg_fill = accent_dim;
    v.selection.stroke = Stroke::new(1.0, focus);

    v.widgets.noninteractive.bg_fill = base;
    v.widgets.noninteractive.weak_bg_fill = base;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border_subtle);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, text);
    v.widgets.noninteractive.corner_radius = r_ctrl;

    v.widgets.inactive.bg_fill = elevated;
    v.widgets.inactive.weak_bg_fill = console;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, border_subtle);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, text_dim);
    v.widgets.inactive.corner_radius = r_ctrl;

    v.widgets.hovered.bg_fill = elevated;
    v.widgets.hovered.weak_bg_fill = elevated;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, focus);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, text);
    v.widgets.hovered.corner_radius = r_ctrl;

    v.widgets.active.bg_fill = accent_dim;
    v.widgets.active.weak_bg_fill = accent_dim;
    v.widgets.active.bg_stroke = Stroke::new(1.5, accent);
    v.widgets.active.fg_stroke = Stroke::new(1.5, text);
    v.widgets.active.corner_radius = r_ctrl;

    v.widgets.open.bg_fill = elevated;
    v.widgets.open.weak_bg_fill = elevated;
    v.widgets.open.bg_stroke = Stroke::new(1.0, focus);
    v.widgets.open.fg_stroke = Stroke::new(1.0, text);
    v.widgets.open.corner_radius = r_ctrl;

    v
}

/// 将「暮锻曜仪」主题桥同步应用到 `egui::Context`。
pub fn apply_egui_theme(ctx: &egui::Context, look: Look, skin: Option<&GuiSkin>) {
    ctx.set_visuals(visuals_for(look, skin));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn dark_light_and_classic_themes_bridge_without_pure_black_or_white() {
        for (look, expected_dark) in [
            (Look::Dark, true),
            (Look::Light, false),
            (Look::Classic, false),
        ] {
            let t = ThemeTokens::for_look(look);
            let v = visuals_for(look, None);
            assert_eq!(v.dark_mode, expected_dark);
            assert_eq!(v.window_fill, c32(t.surface_base));
            assert_eq!(v.panel_fill, c32(t.surface_base));
            assert_eq!(v.extreme_bg_color, c32(t.surface_recessed));
            assert_eq!(v.override_text_color, Some(c32(t.text_primary)));
            assert_eq!(v.hyperlink_color, c32(t.accent_primary.fg));
            assert_ne!(v.window_fill, Color32::BLACK);
            assert_ne!(v.window_fill, Color32::WHITE);
        }
    }

    #[test]
    fn storage_fonts_applies_default_dark_theme_for_preview_windows() {
        let ctx = egui::Context::default();
        crate::storage::fonts(&ctx);
        let visuals = ctx.global_style().visuals.clone();
        assert!(visuals.dark_mode);
        assert_eq!(visuals.window_fill, c32(ThemeTokens::DARK.surface_base));
    }

    #[test]
    fn custom_gui_skin_color_override_propagates_to_egui_visuals() {
        let ctx = egui::Context::default();
        let default = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default");
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let custom = std::env::temp_dir().join(format!("mw-bridge-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&custom).unwrap();
        fs::write(
            custom.join("gui.json"),
            r##"{"colors":{"accent":"#33ccff","panel":"#18222a"}}"##,
        )
        .unwrap();
        let skin = GuiSkin::load(&ctx, &[default.clone(), custom.clone()], Some(&default));
        let v = visuals_for(Look::Dark, Some(&skin));
        assert_eq!(v.hyperlink_color, Color32::from_rgb(0x33, 0xcc, 0xff));
        assert_eq!(v.panel_fill, Color32::from_rgb(0x18, 0x22, 0x2a));
        let _ = fs::remove_dir_all(&custom);
    }
}
