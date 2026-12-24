//! 俯视指挥台工程工具坞标准微控件（键帽动作按钮、等宽步进钮、保护站点胶囊 Toggle）。
use crate::overlay::theme_bridge::{mono_font, semibold_font, HudPalette};
use egui::{Align2, Color32, Pos2, Rect, Stroke, StrokeKind};
use mw_ui::skin::Look;

pub(super) fn keycap_button(
    ui: &mut egui::Ui,
    pal: &HudPalette,
    label: &str,
    keycap: &str,
    accent: Color32,
) -> bool {
    let keycap = shown(keycap);
    let w = (label.chars().count() as f32 * 13.0 + cap_width(keycap) + 16.0).max(66.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), egui::Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    p.rect_filled(
        rect,
        pal.r2,
        if hovered {
            pal.surface_elevated
        } else {
            pal.surface_recessed
        },
    );
    p.rect_stroke(
        rect,
        pal.r2,
        Stroke::new(1.0, if hovered { accent } else { pal.border_default }),
        StrokeKind::Inside,
    );
    let cap_w = cap_width(keycap);
    let cap = Rect::from_min_size(
        Pos2::new(rect.right() - cap_w - 4.0, rect.top() + 5.0),
        egui::vec2(cap_w, 18.0),
    );
    p.rect_filled(cap, pal.r1, pal.surface_base);
    p.rect_stroke(
        cap,
        pal.r1,
        Stroke::new(1.0, pal.border_subtle),
        StrokeKind::Inside,
    );
    p.text(
        cap.center(),
        Align2::CENTER_CENTER,
        keycap,
        mono_font(10.5),
        accent,
    );
    p.text(
        Pos2::new(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        semibold_font(ui.ctx(), 12.0),
        pal.text_primary,
    );
    resp.clicked()
}

/// 没绑键的按钮仍能点，键帽画一道横线。
fn shown(keycap: &str) -> &str {
    if keycap.is_empty() {
        "—"
    } else {
        keycap
    }
}

/// 键帽宽度：汉字键名（如“空格”）比字母宽。
fn cap_width(keycap: &str) -> f32 {
    let text: f32 = keycap
        .chars()
        .map(|c| if c.is_ascii() { 7.0 } else { 11.0 })
        .sum();
    (text + 10.0).max(18.0)
}

/// `w` 是最小宽度，键名长时按键名加宽。
pub(super) fn mini_btn(ui: &mut egui::Ui, pal: &HudPalette, text: &str, w: f32) -> bool {
    let text = shown(text);
    let w = w.max(cap_width(text));
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), egui::Sense::click());
    let p = ui.painter();
    p.rect_filled(
        rect,
        pal.r1,
        if resp.hovered() {
            pal.surface_elevated
        } else {
            pal.surface_recessed
        },
    );
    p.rect_stroke(
        rect,
        pal.r1,
        Stroke::new(
            1.0,
            if resp.hovered() {
                pal.accent
            } else {
                pal.border_subtle
            },
        ),
        StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        mono_font(12.0),
        pal.text_primary,
    );
    resp.clicked()
}

pub(super) fn keep_toggle(ui: &mut egui::Ui, pal: &HudPalette, on: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(38.0, 20.0), egui::Sense::click());
    let p = ui.painter();
    let r = if pal.look == Look::Classic { 0.0 } else { 10.0 };
    p.rect_filled(rect, r, if on { pal.accent } else { pal.surface_recessed });
    p.rect_stroke(
        rect,
        r,
        Stroke::new(
            1.0,
            if on || resp.hovered() {
                pal.accent
            } else {
                pal.border_subtle
            },
        ),
        StrokeKind::Inside,
    );
    let cx = if on {
        rect.right() - 10.0
    } else {
        rect.left() + 10.0
    };
    p.circle_filled(
        Pos2::new(cx, rect.center().y),
        7.0,
        if on {
            pal.text_on_accent
        } else {
            pal.text_primary
        },
    );
    resp.clicked()
}
