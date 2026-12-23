//! `Screen::External` 专用「暮锻曜仪」工控模态外框与控件主题桥（彻底替代裸 `egui::Window`）。
//!
//! 全部色值直接来自 `Look::tokens()`（暗色「暮锻」、浅色「瓷昼」、「经典」三档一致），
//! 保留 `egui::TextEdit::multiline` 原生光标、选区、剪贴板与系统输入法零回退。

use mw_ui::draw::Color;
use mw_ui::skin::Look;
use mw_ui::tokens::{SemanticColor, ThemeTokens};

/// 将 `mw_ui::draw::Color` 转为 `egui::Color32`。
pub(super) fn c32(c: Color) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c.0, c.1, c.2, c.3)
}

/// 在全屏绘制工控模态遮罩压暗，并在中央呈现带暖铜细强调线与自定义标题栏的工控弹窗。
///
/// 返回 `false` 表示玩家点击了标题栏关闭按钮（外层负责关闭 `Screen::External`）。
pub(super) fn show_console_modal(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    look: Look,
    max_width: f32,
    body: impl FnOnce(&mut egui::Ui, &ThemeTokens, bool),
) -> bool {
    let tokens = look.tokens();
    let classic = look == Look::Classic;
    let screen = ctx.content_rect();
    let modal_w = (screen.width() - 24.0).clamp(300.0, max_width);
    let corner = if classic { 0.0 } else { 6.0 };

    // 统一遮罩压暗层（不拦截前景模态交互）。
    egui::Area::new(egui::Id::new((id, "scrim")))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .interactable(false)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::hover());
            ui.painter().rect_filled(rect, 0.0, c32(tokens.bg_scrim));
        });

    let mut keep_open = true;
    egui::Area::new(egui::Id::new(id))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            apply_console_visuals(ui, tokens, classic);
            let frame = egui::Frame::new()
                .fill(c32(tokens.surface_console))
                .stroke(egui::Stroke::new(1.0, c32(tokens.border_default)))
                .corner_radius(corner)
                .inner_margin(egui::Margin::same(12))
                .shadow(egui::Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 2,
                    color: egui::Color32::from_black_alpha(if classic { 60 } else { 110 }),
                });
            let resp = frame.show(ui, |ui| {
                ui.set_width(modal_w);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(title)
                            .strong()
                            .size(15.0)
                            .color(c32(tokens.text_primary)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let close = console_button(ui, "×", tokens, classic, BtnTone::Ghost);
                        if close.clicked() {
                            keep_open = false;
                        }
                    });
                });
                let sep = ui.allocate_rect(
                    egui::Rect::from_min_size(
                        ui.cursor().min,
                        egui::vec2(ui.available_width(), 1.0),
                    ),
                    egui::Sense::hover(),
                );
                ui.painter()
                    .rect_filled(sep.rect, 0.0, c32(tokens.border_subtle));
                ui.add_space(6.0);
                body(ui, tokens, classic);
            });
            // 顶部 2px 暖铜细强调线与左上受光边。
            let top = egui::Rect::from_min_size(
                egui::pos2(
                    resp.response.rect.left() + 1.0,
                    resp.response.rect.top() + 1.0,
                ),
                egui::vec2((resp.response.rect.width() - 2.0).max(0.0), 2.0),
            );
            ui.painter()
                .rect_filled(top, 0.0, c32(tokens.accent_primary.fg));
        });
    keep_open
}

fn apply_console_visuals(ui: &mut egui::Ui, tokens: &ThemeTokens, classic: bool) {
    let v = ui.visuals_mut();
    v.override_text_color = Some(c32(tokens.text_primary));
    v.extreme_bg_color = c32(tokens.surface_recessed);
    v.faint_bg_color = c32(tokens.surface_base);
    v.selection.bg_fill = c32(tokens.accent_primary.bg);
    v.selection.stroke = egui::Stroke::new(1.0, c32(tokens.accent_primary.fg));
    let cr = egui::CornerRadius::same(if classic { 0 } else { 4 });
    v.widgets.inactive.bg_fill = c32(tokens.surface_recessed);
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, c32(tokens.border_subtle));
    v.widgets.inactive.corner_radius = cr;
    v.widgets.hovered.bg_fill = c32(tokens.surface_elevated);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, c32(tokens.border_focus));
    v.widgets.hovered.corner_radius = cr;
    v.widgets.active.bg_fill = c32(tokens.accent_primary.bg);
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0, c32(tokens.accent_primary.fg));
    v.widgets.active.corner_radius = cr;
}

/// 按钮语义变体。
#[derive(Clone, Copy)]
pub(super) enum BtnTone {
    Primary,
    Danger,
    Ghost,
}

/// 绘制工控主题按钮（返回标准 `egui::Response` 供音效与点击接线）。
pub(super) fn console_button(
    ui: &mut egui::Ui,
    label: &str,
    tokens: &ThemeTokens,
    classic: bool,
    tone: BtnTone,
) -> egui::Response {
    let (fill, stroke, text) = match tone {
        BtnTone::Primary => (
            tokens.accent_primary.fg,
            tokens.accent_primary.fg,
            tokens.text_on_accent,
        ),
        BtnTone::Danger => (
            tokens.func_danger.bg,
            tokens.func_danger.border,
            tokens.func_danger.fg,
        ),
        BtnTone::Ghost => (
            tokens.surface_console,
            tokens.border_subtle,
            tokens.text_secondary,
        ),
    };
    let btn = egui::Button::new(egui::RichText::new(label).color(c32(text)).strong())
        .fill(c32(fill))
        .stroke(egui::Stroke::new(1.0, c32(stroke)))
        .corner_radius(if classic { 0.0 } else { 4.0 });
    ui.add(btn)
}

/// 绘制内凹代码编辑区外框（`surface.recessed`）。
pub(super) fn code_well_frame(tokens: &ThemeTokens, classic: bool) -> egui::Frame {
    egui::Frame::new()
        .fill(c32(tokens.surface_recessed))
        .stroke(egui::Stroke::new(1.0, c32(tokens.border_subtle)))
        .corner_radius(if classic { 0.0 } else { 4.0 })
        .inner_margin(egui::Margin::same(6))
}

/// 绘制底部语义校验状态栏（通过翠绿 / 警示琥珀 / 报错绯红）。
pub(super) fn status_strip(ui: &mut egui::Ui, classic: bool, sem: SemanticColor, text: &str) {
    let frame = egui::Frame::new()
        .fill(c32(sem.bg))
        .stroke(egui::Stroke::new(1.0, c32(sem.border)))
        .corner_radius(if classic { 0.0 } else { 4.0 })
        .inner_margin(egui::Margin::symmetric(8, 5));
    frame.show(ui, |ui| {
        ui.set_width((ui.available_width() - 4.0).max(80.0));
        ui.label(egui::RichText::new(text).size(12.5).color(c32(sem.fg)));
    });
}

/// 绘制分段切换条（两段式：如句式 / Luau）。
pub(super) fn segmented_pair(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    classic: bool,
    left_label: &str,
    right_label: &str,
    right_active: bool,
) -> (egui::Response, egui::Response) {
    let frame = egui::Frame::new()
        .fill(c32(tokens.surface_recessed))
        .stroke(egui::Stroke::new(1.0, c32(tokens.border_subtle)))
        .corner_radius(if classic { 0.0 } else { 4.0 })
        .inner_margin(egui::Margin::same(2));
    frame
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let a = console_button(
                    ui,
                    left_label,
                    tokens,
                    classic,
                    if !right_active {
                        BtnTone::Primary
                    } else {
                        BtnTone::Ghost
                    },
                );
                let b = console_button(
                    ui,
                    right_label,
                    tokens,
                    classic,
                    if right_active {
                        BtnTone::Primary
                    } else {
                        BtnTone::Ghost
                    },
                );
                (a, b)
            })
            .inner
        })
        .inner
}
