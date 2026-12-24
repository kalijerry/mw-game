//! 从 `hud_style` 拆出：`modal_button_skin`、`modal_button`、`paint_modal_button_bg`。

use super::*;

/// 优先按材质包四态按钮皮肤绘制模态按钮，无贴图时无损回退几何样式（单次 `allocate_rect`）。
pub(in super::super) fn modal_button_skin(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    pal: &HudPalette,
    skin: Option<&GuiSkin>,
    primary: bool,
    focused: bool,
) -> egui::Response {
    let resp = ui.allocate_rect(rect, egui::Sense::click());
    let hovered = resp.hovered();
    let elem = match (primary, hovered || focused) {
        (true, true) => "button_primary_hover",
        (true, false) => "button_primary",
        (false, true) => "button_hover",
        (false, false) => "button",
    };
    let p = ui.painter();
    let fg = if primary {
        pal.text_on_accent
    } else {
        pal.text_primary
    };
    if skin.is_some_and(|s| s.paint_element_for_look(p, rect, elem, pal.look, 2.0)) {
        if focused {
            p.rect_stroke(
                rect,
                pal.r2,
                Stroke::new(2.0, pal.border_focus),
                StrokeKind::Inside,
            );
        }
    } else {
        paint_modal_button_bg(p, rect, pal, primary, focused, hovered);
    }
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        semibold_font(p.ctx(), 14.0),
        fg,
    );
    resp
}

/// 绘制统一主题模态按钮，返回交互响应。
pub(in super::super) fn modal_button(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    pal: &HudPalette,
    primary: bool,
    focused: bool,
) -> egui::Response {
    modal_button_skin(ui, rect, label, pal, None, primary, focused)
}

pub(super) fn paint_modal_button_bg(
    p: &Painter,
    rect: Rect,
    pal: &HudPalette,
    primary: bool,
    focused: bool,
    hovered: bool,
) {
    let (bg, border) = if primary {
        let bg = if hovered {
            pal.accent.gamma_multiply(1.08)
        } else {
            pal.accent
        };
        let border = if focused {
            pal.text_primary
        } else {
            pal.accent
        };
        (bg, border)
    } else {
        let bg = if hovered || focused {
            pal.surface_base
        } else {
            pal.surface_recessed
        };
        let border = if focused || hovered {
            pal.border_focus
        } else {
            pal.border_subtle
        };
        (bg, border)
    };
    p.rect_filled(rect, pal.r2, bg);
    p.rect_stroke(
        rect,
        pal.r2,
        Stroke::new(if focused { 2.0 } else { 1.0 }, border),
        StrokeKind::Inside,
    );
}
