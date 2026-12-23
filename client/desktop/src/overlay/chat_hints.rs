//! 聊天框补全候选浮层：命令/选项横排标签行与名字候选竖列表。

use super::chat_style::{
    accent, highlight_bg, highlight_edge, paint_panel, panel_edge, slot_bg, text_dim, text_main,
    BORDER_WIDTH, CHIP_PAD_X, CHIP_PAD_Y, HIGHLIGHT_RADIUS, HINT_CHIP_GAP_X, HINT_CHIP_GAP_Y,
    HINT_FONT_SIZE, HINT_MAX_COUNT, NAME_FONT_SIZE, NAME_MAX_ROWS, NAME_MAX_WIDTH, NAME_ROW_HEIGHT,
    POPUP_GAP, POPUP_PAD_X, POPUP_PAD_Y,
};
use egui::{Align2, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_chat::Hint;
use mw_hudlayout::{Layer, Stage};
use mw_ui::i18n::tr;

/// 在 `hints_bottom` 上方绘制补全候选浮层，返回占用高度（含底部间距）。
pub(super) fn draw_hints(
    p: &Painter,
    stage: &mut Stage,
    input: Rect,
    hints_bottom: f32,
    hints: &[Hint],
    picked: Option<usize>,
) -> f32 {
    if hints.first().is_some_and(|h| h.name.is_some()) {
        return draw_names(p, stage, input, hints_bottom, hints, picked);
    }
    if !hints.is_empty() {
        return draw_hint_chips(p, stage, input, hints_bottom, hints, picked);
    }
    0.
}

/// 命令与选项候选横排标签浮层：统一深青灰面板，选中项用暖铜高亮条标识。
fn draw_hint_chips(
    p: &Painter,
    stage: &mut Stage,
    input: Rect,
    hints_bottom: f32,
    hints: &[Hint],
    picked: Option<usize>,
) -> f32 {
    let total = hints.len();
    let at = picked.unwrap_or(0).min(total.saturating_sub(1));
    let first = if total <= HINT_MAX_COUNT {
        0
    } else {
        at.saturating_sub(HINT_MAX_COUNT - 1)
            .min(total - HINT_MAX_COUNT)
    };
    let font = FontId::proportional(HINT_FONT_SIZE);
    let label = p.layout_no_wrap(tr("desk.chat.tab_label"), font.clone(), text_dim());
    let max_inner_w = (input.width() - POPUP_PAD_X * 2.).max(1.);
    let row_h = (label.size().y + CHIP_PAD_Y * 2.).max(18.);
    let mut x = POPUP_PAD_X + label.size().x + HINT_CHIP_GAP_X;
    let mut y = POPUP_PAD_Y;
    let mut max_x = x;
    let mut items = Vec::with_capacity(HINT_MAX_COUNT);
    for (idx_in_row, (i, hint)) in hints
        .iter()
        .enumerate()
        .skip(first)
        .take(HINT_MAX_COUNT)
        .enumerate()
    {
        let active = picked == Some(i);
        let g = p.layout_no_wrap(hint.line.clone(), font.clone(), text_main());
        let chip_w = g.size().x + CHIP_PAD_X * 2.;
        if idx_in_row > 0 && x + chip_w > POPUP_PAD_X + max_inner_w {
            x = POPUP_PAD_X;
            y += row_h + HINT_CHIP_GAP_Y;
        }
        let chip_h = g.size().y + CHIP_PAD_Y * 2.;
        let local = Rect::from_min_size(Pos2::new(x, y), egui::vec2(chip_w, chip_h));
        x += chip_w + HINT_CHIP_GAP_X;
        max_x = max_x.max(local.right());
        items.push((local, g, active));
    }
    let outer_w = (max_x + POPUP_PAD_X).min(input.width());
    let outer_h = y + row_h + POPUP_PAD_Y;
    let outer = Rect::from_min_size(
        Pos2::new(input.left(), hints_bottom - POPUP_GAP - outer_h),
        egui::vec2(outer_w, outer_h),
    );
    stage.reserve("chat-hints", Layer::Chat, super::stage::to_layout(outer));
    paint_panel(p, outer, panel_edge());
    let cp = p.with_clip_rect(outer.shrink(1.));
    let ly = outer.top() + POPUP_PAD_Y + (row_h - label.size().y) * 0.5;
    cp.galley(Pos2::new(outer.left() + POPUP_PAD_X, ly), label, text_dim());
    for (local, g, active) in items {
        let chip = local.translate(outer.min.to_vec2());
        let bg = if active { highlight_bg() } else { slot_bg() };
        cp.rect_filled(chip, HIGHLIGHT_RADIUS, bg);
        if active {
            cp.rect_stroke(
                chip,
                HIGHLIGHT_RADIUS,
                Stroke::new(BORDER_WIDTH, highlight_edge()),
                StrokeKind::Inside,
            );
        }
        cp.galley(
            chip.min + egui::vec2(CHIP_PAD_X, CHIP_PAD_Y),
            g,
            text_main(),
        );
    }
    outer_h + POPUP_GAP
}

/// 名字候选竖着列：标准名在前，显示名在后；Tab 选中的那行带暖铜高亮条。
fn draw_names(
    p: &Painter,
    stage: &mut Stage,
    input: Rect,
    hints_bottom: f32,
    hints: &[Hint],
    picked: Option<usize>,
) -> f32 {
    let at = picked.unwrap_or(0);
    let first = at.saturating_sub(NAME_MAX_ROWS - 1);
    let rows: Vec<_> = hints
        .iter()
        .enumerate()
        .skip(first)
        .take(NAME_MAX_ROWS)
        .collect();
    let height = rows.len() as f32 * NAME_ROW_HEIGHT + POPUP_PAD_Y * 2.;
    let width = input.width().min(NAME_MAX_WIDTH);
    let back = Rect::from_min_size(
        Pos2::new(input.left(), hints_bottom - POPUP_GAP - height),
        egui::vec2(width, height),
    );
    stage.reserve("chat-hints", Layer::Chat, super::stage::to_layout(back));
    paint_panel(p, back, panel_edge());
    let cp = p.with_clip_rect(back.shrink(1.));
    let font = FontId::proportional(NAME_FONT_SIZE);
    for (row, (i, hint)) in rows.into_iter().enumerate() {
        let Some(name) = &hint.name else { continue };
        let row_top = back.top() + POPUP_PAD_Y + row as f32 * NAME_ROW_HEIGHT;
        let y = row_top + NAME_ROW_HEIGHT * 0.5;
        let active = picked == Some(i);
        if active {
            let hl = Rect::from_min_size(
                Pos2::new(back.left() + 3., row_top + 1.),
                egui::vec2((back.width() - 6.).max(0.), NAME_ROW_HEIGHT - 2.),
            );
            cp.rect_filled(hl, HIGHLIGHT_RADIUS, highlight_bg());
            let tick = Rect::from_min_size(hl.min, egui::vec2(2., hl.height()));
            cp.rect_filled(tick, 0., accent());
        }
        let left = Pos2::new(back.left() + POPUP_PAD_X, y);
        cp.text(
            left,
            Align2::LEFT_CENTER,
            &name.id,
            font.clone(),
            text_main(),
        );
        let right = Pos2::new(back.right() - POPUP_PAD_X, y);
        let label_color = if active { text_main() } else { text_dim() };
        cp.text(
            right,
            Align2::RIGHT_CENTER,
            &name.label,
            font.clone(),
            label_color,
        );
    }
    height + POPUP_GAP
}
