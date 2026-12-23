//! 聊天框的画法：左下角的消息、输入行和补全提示。

use super::chat_layout::{
    caret_segment, chat_width, input_text_origin, layout_input, message_alpha, message_wrap_width,
    select_open_message_count, wrap_job, InputLayout, CHAT_BOTTOM_OFFSET, CHAT_SIDE_MARGIN,
    CHAT_TOP_MARGIN, INPUT_FONT_SIZE, MSG_GAP, OPEN_MSG_GAP, OPEN_VISUAL_LINES,
};
use super::Overlay;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke};
use mw_chat::{Hint, Kind};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::i18n::tr_args;

/// 聊天框关着时消息保留的秒数和最多条数。
const FADE_SECONDS: f64 = 9.;
const FADE_LINES: usize = 8;
/// 名字候选一次显示几行、每行多高。
const NAME_ROWS: usize = 8;
const ROW: f32 = 18.;
const MSG_FONT_SIZE: f32 = 15.;
const HINT_FONT_SIZE: f32 = 13.;
const HINT: Color32 = Color32::from_rgb(255, 232, 160);

fn color(kind: Kind) -> Color32 {
    match kind {
        Kind::Player => Color32::WHITE,
        Kind::System => Color32::from_rgb(190, 225, 255),
        Kind::Error => Color32::from_rgb(255, 130, 120),
        Kind::Action => Color32::from_rgb(220, 190, 255),
    }
}

impl Overlay {
    pub(super) fn draw_chat(&self, p: &Painter, stage: &mut Stage) {
        let screen = super::stage::from_layout(stage.screen());
        let width = chat_width(screen.width());
        if width < 4. {
            return;
        }
        let open = self.chat.is_open();
        let x = screen.left() + CHAT_SIDE_MARGIN;
        let top_limit = screen.top() + CHAT_TOP_MARGIN;
        let mut bottom = screen.bottom() - CHAT_BOTTOM_OFFSET;
        if open {
            let font = FontId::proportional(INPUT_FONT_SIZE);
            let text = self.chat.line.text();
            let layout = layout_input(p, &text, self.chat.line.cursor(), width, font);
            let want = Rect::from_min_size(
                Pos2::new(x, bottom - layout.box_height),
                egui::vec2(width, layout.box_height),
            );
            let rect = super::stage::place_up(stage, "chat-input", Layer::Chat, want);
            self.draw_input(p, rect, &text, &layout);
            // 参数用法提示紧贴输入框上方，候选项与消息依次再往上排。
            let usage_h = mw_chat::arg_hint(
                &text,
                self.chat.line.cursor(),
                !self.chat.restrict_privileged,
            )
            .map_or(0., |hint| {
                let h = super::chat_usage::draw_usage(p, rect, &hint);
                let area = Rect::from_min_max(
                    Pos2::new(rect.left(), rect.top() - h),
                    Pos2::new(rect.right(), rect.top()),
                );
                stage.reserve("chat-usage", Layer::Chat, super::stage::to_layout(area));
                h
            });
            let hints_bottom = rect.top() - usage_h;
            let hints_h = self.draw_hints(p, stage, rect, hints_bottom);
            bottom = (hints_bottom - hints_h - OPEN_MSG_GAP).min(bottom);
        }
        self.draw_messages(p, stage, open, x, width, top_limit, bottom);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_messages(
        &self,
        p: &Painter,
        stage: &mut Stage,
        open: bool,
        x: f32,
        width: f32,
        top_limit: f32,
        mut bottom: f32,
    ) {
        let lines = if open {
            self.chat.log.recent(OPEN_VISUAL_LINES, self.chat.scroll())
        } else {
            self.chat.log.fading(self.now, FADE_SECONDS, FADE_LINES)
        };
        let wrap_w = message_wrap_width(width);
        let pad = super::goal::LABEL_PAD;
        let font = FontId::proportional(MSG_FONT_SIZE);
        let mut laid = Vec::with_capacity(lines.len());
        let mut row_counts = Vec::with_capacity(lines.len());
        let mut outer_heights = Vec::with_capacity(lines.len());
        for line in lines.iter().rev() {
            let alpha = message_alpha(open, self.now, line.born, FADE_SECONDS);
            let c = color(line.kind);
            let c = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (alpha * 255.) as u8);
            let galley = p.layout_job(wrap_job(line.text.clone(), font.clone(), c, wrap_w));
            row_counts.push(galley.rows.len().max(1));
            outer_heights.push(galley.size().y + pad.y * 2.);
            laid.push((galley, c));
        }
        let available = (bottom - top_limit).max(0.);
        let keep = if open {
            select_open_message_count(
                &row_counts,
                &outer_heights,
                OPEN_VISUAL_LINES,
                available,
                MSG_GAP,
            )
        } else {
            laid.len()
        };
        for (idx, (galley, c)) in laid.into_iter().take(keep).enumerate() {
            let outer_size = egui::vec2(galley.size().x + pad.x * 2., galley.size().y + pad.y * 2.);
            let want = Rect::from_min_size(Pos2::new(x, bottom - outer_size.y), outer_size);
            if idx > 0 && want.top() < top_limit {
                break;
            }
            let placed = super::stage::from_layout(stage.place(
                "chat",
                Layer::Chat,
                super::stage::to_layout(want),
                Shift::Up,
            ));
            if idx > 0 && placed.top() < top_limit {
                break;
            }
            let clip = Rect::from_min_max(
                Pos2::new(x, top_limit),
                Pos2::new(x + width, placed.bottom().max(top_limit)),
            );
            let cp = p.with_clip_rect(clip);
            super::goal::paint_chip(&cp, placed, false);
            cp.galley(placed.min + pad, galley, c);
            bottom = placed.top() - MSG_GAP;
        }
    }

    fn draw_input(&self, p: &Painter, rect: Rect, text: &str, layout: &InputLayout) {
        p.rect_filled(rect, 3., Color32::from_black_alpha(190));
        p.rect_stroke(
            rect,
            3.,
            Stroke::new(1_f32, Color32::from_gray(150)),
            egui::StrokeKind::Inside,
        );
        let clip = rect.shrink(2.);
        let origin = input_text_origin(layout, rect);
        p.with_clip_rect(clip)
            .galley(origin, layout.galley.clone(), Color32::WHITE);
        if (self.now * 2.) as i64 % 2 == 0 {
            let seg = caret_segment(layout, self.chat.line.cursor(), text.chars().count(), rect);
            p.with_clip_rect(clip)
                .line_segment(seg, Stroke::new(1.5_f32, Color32::WHITE));
        }
    }

    /// 在 `hints_bottom` 上方画补全提示，返回在 `hints_bottom` 上方占用的高度。
    fn draw_hints(&self, p: &Painter, stage: &mut Stage, input: Rect, hints_bottom: f32) -> f32 {
        let (hints, picked) = self.chat.hints();
        if hints.first().is_some_and(|h| h.name.is_some()) {
            return draw_names(p, stage, input, hints_bottom, &hints, picked);
        }
        let shown: Vec<&str> = hints.iter().take(8).map(|h| h.line.as_str()).collect();
        if !shown.is_empty() {
            let line = tr_args("desk.chat.tab_hint", &[("list", &shown.join("   "))]);
            let wrap_w = message_wrap_width(input.width());
            let pad = super::goal::LABEL_PAD;
            let font = FontId::proportional(HINT_FONT_SIZE);
            let galley = p.layout_job(wrap_job(line, font, HINT, wrap_w));
            let outer_size = egui::vec2(galley.size().x + pad.x * 2., galley.size().y + pad.y * 2.);
            let outer = Rect::from_min_size(
                Pos2::new(input.left(), hints_bottom - 4. - outer_size.y),
                outer_size,
            );
            stage.reserve("chat-hints", Layer::Chat, super::stage::to_layout(outer));
            super::goal::paint_chip(p, outer, false);
            p.galley(outer.min + pad, galley, HINT);
            return outer_size.y + 4.;
        }
        0.
    }
}

/// 名字候选竖着列：标准名在前，显示名在后；Tab 选中的那行高亮。
fn draw_names(
    p: &Painter,
    stage: &mut Stage,
    input: Rect,
    hints_bottom: f32,
    hints: &[Hint],
    picked: Option<usize>,
) -> f32 {
    let at = picked.unwrap_or(0);
    let first = at.saturating_sub(NAME_ROWS - 1);
    let rows: Vec<_> = hints
        .iter()
        .enumerate()
        .skip(first)
        .take(NAME_ROWS)
        .collect();
    let height = rows.len() as f32 * ROW + 6.;
    let width = input.width().min(460.);
    let back = Rect::from_min_size(
        Pos2::new(input.left(), hints_bottom - height - 2.),
        egui::vec2(width, height),
    );
    stage.reserve("chat-hints", Layer::Chat, super::stage::to_layout(back));
    p.rect_filled(back, 3., Color32::from_black_alpha(210));
    let cp = p.with_clip_rect(back);
    for (row, (i, hint)) in rows.into_iter().enumerate() {
        let Some(name) = &hint.name else { continue };
        let y = back.top() + 3. + row as f32 * ROW + ROW / 2.;
        let color = if picked == Some(i) {
            HINT
        } else {
            Color32::WHITE
        };
        let font = FontId::proportional(14.);
        let left = Pos2::new(back.left() + 8., y);
        cp.text(left, Align2::LEFT_CENTER, &name.id, font.clone(), color);
        let right = Pos2::new(back.right() - 8., y);
        cp.text(right, Align2::RIGHT_CENTER, &name.label, font, color);
    }
    height + 2.
}
