//! 局内 HUD 共享视觉样式原语（E1 轻盈透视层面板、E4 模态卡片与按钮、等宽数字与半粗字体）。
//!
//! 派生自 `mw_ui::tokens::ThemeTokens`，暗色「暮锻」、浅色「瓷昼」与「经典」实时同步切换。

use egui::{Color32, FontId, Painter, Rect, Stroke, StrokeKind};
use mw_ui::draw::{Color, FontStyle};
use mw_ui::skin::Look;
use mw_ui::tokens::{ThemeTokens, RADIUS_R1, RADIUS_R2, RADIUS_R3};
use mw_uipaint::GuiSkin;
mod modal_button_skin_ops;
pub(super) use modal_button_skin_ops::modal_button;
pub(super) use modal_button_skin_ops::modal_button_skin;

fn c32(c: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0, c.1, c.2, c.3)
}

/// 等宽数字字体（用于 FPS、坐标、时钟、延迟、速度、帧耗时与血量/护盾比）。
pub(crate) fn mono_font(size: f32) -> FontId {
    FontId::monospace(size)
}

/// 半粗标题字体（未注册 `semibold` 族时自动安全回退 `Proportional`）。
pub(crate) fn semibold_font(ctx: &egui::Context, size: f32) -> FontId {
    mw_uipaint::font_id_for(ctx, FontStyle::Semibold, size)
}

/// 从 `ThemeTokens` 派生的局内 HUD 运行期语义色板。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HudPalette {
    pub look: Look,
    pub is_light: bool,
    pub bg_scrim: Color32,
    pub surface_hud: Color32,
    pub surface_base: Color32,
    pub surface_elevated: Color32,
    pub surface_recessed: Color32,
    pub border_subtle: Color32,
    pub border_default: Color32,
    pub border_highlight: Color32,
    pub border_focus: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_disabled: Color32,
    pub text_on_accent: Color32,
    pub accent: Color32,
    pub accent_dim: Color32,
    pub power: Color32,
    pub logistics: Color32,
    pub fluid: Color32,
    pub process: Color32,
    pub vault: Color32,
    pub danger: Color32,
    pub r1: f32,
    pub r2: f32,
    pub r3: f32,
}

impl HudPalette {
    /// 依据当前 [`Look`] 生成完整 HUD 语义色板。
    pub(crate) fn for_look(look: Look) -> Self {
        let t = ThemeTokens::for_look(look);
        let [r1, r2, r3] = match look {
            Look::Classic => [0.0; 3],
            Look::Glass => [9.0, 9.0, 16.0],
            _ => [RADIUS_R1, RADIUS_R2, RADIUS_R3],
        };
        Self {
            look,
            is_light: matches!(look, Look::Light | Look::Classic),
            bg_scrim: c32(t.bg_scrim),
            surface_hud: c32(t.surface_hud),
            surface_base: c32(t.surface_base),
            surface_elevated: c32(t.surface_elevated),
            surface_recessed: c32(t.surface_recessed),
            border_subtle: c32(t.border_subtle),
            border_default: c32(t.border_default),
            border_highlight: c32(t.border_highlight),
            border_focus: c32(t.border_focus),
            text_primary: c32(t.text_primary),
            text_secondary: c32(t.text_secondary),
            text_disabled: c32(t.text_disabled),
            text_on_accent: c32(t.text_on_accent),
            accent: c32(t.accent_primary.fg),
            accent_dim: c32(t.accent_dim),
            power: c32(t.func_power.fg),
            logistics: c32(t.func_logistics.fg),
            fluid: c32(t.func_fluid.fg),
            process: c32(t.func_process.fg),
            vault: c32(t.func_vault.fg),
            danger: c32(t.func_danger.fg),
            r1,
            r2,
            r3,
        }
    }
}

/// 统一 E1 轻盈透视层面板：`surface.hud` 底、`R1` 微圆角、`border.default` 外框、
/// 左上 1px `border.highlight` 细受光边，以及可选左侧功能色强调条。
pub(crate) fn paint_hud_panel(
    p: &Painter,
    outer: Rect,
    pal: &HudPalette,
    radius: f32,
    accent_bar: Option<Color32>,
) {
    if outer.width() <= 0.0 || outer.height() <= 0.0 {
        return;
    }
    p.rect_filled(outer, radius, pal.surface_hud);
    let inner = outer.shrink(1.0);
    let square = !matches!(pal.look, Look::Classic | Look::Glass);
    if square && inner.width() > 2.0 && inner.height() > 2.0 {
        let hi = Stroke::new(1.0_f32, pal.border_highlight);
        p.line_segment([inner.left_top(), inner.right_top()], hi);
        p.line_segment([inner.left_top(), inner.left_bottom()], hi);
    }
    p.rect_stroke(
        outer,
        radius,
        Stroke::new(1.0_f32, pal.border_default),
        StrokeKind::Inside,
    );
    if pal.look == Look::Glass {
        paint_top_light(p, outer, pal, radius);
    }
    if let Some(color) = accent_bar.filter(|_| outer.height() > 2.0) {
        paint_accent_bar(p, outer, pal, color);
    }
}

/// 「玻璃」外观的顶边受光线，两端让开圆角。
fn paint_top_light(p: &Painter, outer: Rect, pal: &HudPalette, radius: f32) {
    let inset = radius.min(outer.height() * 0.5);
    let (l, r) = (outer.left() + inset, outer.right() - inset);
    if r > l {
        let y = outer.top() + 0.5;
        p.line_segment(
            [egui::pos2(l, y), egui::pos2(r, y)],
            Stroke::new(1.0_f32, pal.border_highlight),
        );
    }
}

/// 左侧功能色条；「玻璃」外观里是一段离开边框的短圆条，单行胶囊里放不下就不画。
fn paint_accent_bar(p: &Painter, outer: Rect, pal: &HudPalette, color: Color32) {
    if pal.look == Look::Glass {
        if outer.height() < 30.0 {
            return;
        }
        let h = (outer.height() - 14.0).max(4.0);
        let min = egui::pos2(outer.left() + 3.0, outer.center().y - h * 0.5);
        p.rect_filled(Rect::from_min_size(min, egui::vec2(2.5, h)), 1.25, color);
    } else {
        let bar = Rect::from_min_size(outer.min, egui::vec2(2.5, outer.height()));
        p.rect_filled(bar, 0.0, color);
    }
}

/// 优先按材质包像素皮肤 `element` 绘制 E1 HUD 面板，无贴图时无损回退 [`paint_hud_panel`]。
pub(super) fn paint_hud_skin(
    p: &Painter,
    outer: Rect,
    pal: &HudPalette,
    skin: Option<&GuiSkin>,
    element: &str,
    radius: f32,
    accent_bar: Option<Color32>,
) {
    if outer.width() <= 0.0 || outer.height() <= 0.0 {
        return;
    }
    if skin.is_some_and(|s| s.paint_element_for_look(p, outer, element, pal.look, 2.0)) {
        if let Some(color) = accent_bar.filter(|_| outer.height() > 2.0) {
            paint_accent_bar(p, outer, pal, color);
        }
        return;
    }
    paint_hud_panel(p, outer, pal, radius, accent_bar);
}

/// 统一 E4 模态卡片背景与顶部警示条。
pub(super) fn paint_modal_card(p: &Painter, rect: Rect, pal: &HudPalette, top_bar: Color32) {
    p.rect_filled(rect, pal.r3, pal.surface_elevated);
    let inner = rect.shrink(1.0);
    if pal.look != Look::Classic && inner.width() > 2.0 && inner.height() > 2.0 {
        p.line_segment(
            [inner.left_top(), inner.right_top()],
            Stroke::new(1.0_f32, pal.border_highlight),
        );
    }
    p.rect_stroke(
        rect,
        pal.r3,
        Stroke::new(1.0_f32, pal.border_default),
        StrokeKind::Inside,
    );
    let bar = if pal.look == Look::Glass {
        let w = (rect.width() * 0.25).min(72.0);
        Rect::from_center_size(rect.center_top() + egui::vec2(0.0, 6.0), egui::vec2(w, 3.0))
    } else {
        Rect::from_min_size(rect.min, egui::vec2(rect.width(), 3.0))
    };
    p.rect_filled(bar, 0.0, top_bar);
}

/// 优先按 `panel_modal` 像素皮肤绘制 E4 模态卡片，缺图时回退 [`paint_modal_card`]。
pub(super) fn paint_modal_card_skin(
    p: &Painter,
    rect: Rect,
    pal: &HudPalette,
    skin: Option<&GuiSkin>,
    top_bar: Color32,
) {
    if skin.is_some_and(|s| s.paint_element_for_look(p, rect, "panel_modal", pal.look, 2.0)) {
        let bar = Rect::from_min_size(rect.min, egui::vec2(rect.width(), 3.0));
        p.rect_filled(bar, 0.0, top_bar);
        return;
    }
    paint_modal_card(p, rect, pal, top_bar);
}

/// 在右下角按避让布局绘制操作提示条（从 `hud.rs` 拆出以保持单文件 ≤ 300 行）。
pub(super) fn draw_prompt_chip(
    p: &Painter,
    stage: &mut mw_hudlayout::Stage,
    pal: &HudPalette,
    skin: Option<&GuiSkin>,
    screen: Rect,
    hint: &str,
) {
    let pad = super::goal::LABEL_PAD;
    let color = pal.text_secondary;
    let g = p.layout_no_wrap(hint.to_owned(), FontId::proportional(12.0), color);
    let sz = g.size() + pad * 2.0;
    let min = egui::Pos2::new(screen.right() - 12.0 - sz.x, screen.bottom() - 12.0 - sz.y);
    let want = super::stage::to_layout(Rect::from_min_size(min, sz));
    let placed = super::stage::from_layout(stage.place(
        "prompt_hint",
        mw_hudlayout::Layer::Info,
        want,
        mw_hudlayout::Shift::Up,
    ));
    paint_hud_skin(p, placed, pal, skin, "panel_hud", pal.r1, None);
    p.galley(placed.min + pad, g, color);
}
