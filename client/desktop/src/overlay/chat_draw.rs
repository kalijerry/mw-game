//! 聊天框的画法：左下角的消息、输入行和补全提示。

use super::chat_hints::draw_hints;
use super::chat_layout::{
    caret_segment, chat_bottom, chat_width, input_text_origin, layout_input, message_alpha,
    message_wrap_width, select_open_message_count, wrap_job, InputLayout, CHAT_SIDE_MARGIN,
    CHAT_TOP_MARGIN, INPUT_FONT_SIZE, MSG_GAP, OPEN_MSG_GAP, OPEN_VISUAL_LINES,
};
use super::chat_style::{
    accent, counter_state, kind_color, kind_color_on_light, open_backdrop, paint_panel,
    panel_edge_focus, prompt_glyph, text_dim, text_main, BACKDROP_PAD, CARET_WIDTH,
    COUNTER_FONT_SIZE, COUNTER_GAP, INPUT_MIN_HEIGHT, INPUT_PAD_X, INPUT_PAD_Y, MSG_FONT_SIZE,
    PANEL_RADIUS, PLACEHOLDER_FONT_SIZE, PROMPT_FONT_SIZE, PROMPT_SLOT_W,
};
use super::Overlay;
use egui::{Align2, Color32, FontId, Galley, Painter, Pos2, Rect, Stroke};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::i18n::tr;
use std::sync::Arc;

/// 聊天框关着时消息保留的秒数和最多条数。
const FADE_SECONDS: f64 = 9.;
const FADE_LINES: usize = 8;

impl Overlay {
    pub(super) fn draw_chat(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &super::theme_bridge::HudPalette,
        card_top: Option<f32>,
    ) {
        let screen = super::stage::from_layout(stage.screen());
        let width = chat_width(screen.width());
        if width < 4. {
            return;
        }
        let open = self.chat.is_open();
        let x = screen.left() + CHAT_SIDE_MARGIN;
        let top_limit = screen.top() + CHAT_TOP_MARGIN;
        let mut bottom = chat_bottom(screen.bottom(), card_top);
        if open {
            let font = FontId::proportional(INPUT_FONT_SIZE);
            let text = self.chat.line.text();
            let char_count = text.chars().count();
            let counter = counter_state(char_count).map(|(label, color)| {
                let g = p.layout_no_wrap(label, FontId::proportional(COUNTER_FONT_SIZE), color);
                (g, color)
            });
            let reserve_right = counter
                .as_ref()
                .map_or(0., |(g, _)| g.size().x + COUNTER_GAP);
            let layout = layout_input(
                p,
                &text,
                self.chat.line.cursor(),
                width,
                font,
                reserve_right,
            );
            let want = Rect::from_min_size(
                Pos2::new(x, bottom - layout.box_height),
                egui::vec2(width, layout.box_height),
            );
            let rect = super::stage::place_up(stage, "chat-input", Layer::Chat, want);
            self.draw_input(p, rect, &text, char_count, &layout, counter);
            if self.chat.line.selected() {
                let mark = egui::Color32::from_rgba_unmultiplied(120, 170, 255, 60);
                p.rect_filled(rect.shrink(3.), 2., mark);
            }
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
            let (hints, picked) = self.chat.hints();
            let hints_h = draw_hints(p, stage, rect, hints_bottom, &hints, picked);
            bottom = (hints_bottom - hints_h - OPEN_MSG_GAP).min(bottom);
        }
        self.draw_messages(p, stage, pal, open, x, width, top_limit, bottom);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_messages(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &super::theme_bridge::HudPalette,
        open: bool,
        x: f32,
        width: f32,
        top_limit: f32,
        mut bottom: f32,
    ) {
        let initial_bottom = bottom;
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
            let c = if pal.is_light {
                kind_color_on_light(line.kind, pal.text_primary, pal.danger)
            } else {
                kind_color(line.kind)
            };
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
        let mut placed_rows = Vec::with_capacity(keep);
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
            bottom = placed.top() - MSG_GAP;
            placed_rows.push((placed, galley, c));
        }
        if open && !placed_rows.is_empty() {
            let mut union = placed_rows[0].0;
            for (r, _, _) in &placed_rows[1..] {
                union = union.union(*r);
            }
            let back = Rect::from_min_max(
                Pos2::new(
                    (union.left() - BACKDROP_PAD).max(x),
                    (union.top() - BACKDROP_PAD).max(top_limit),
                ),
                Pos2::new(
                    (union.right() + BACKDROP_PAD).min(x + width),
                    (union.bottom() + BACKDROP_PAD).min(initial_bottom),
                ),
            );
            if back.width() > 0. && back.height() > 0. {
                p.rect_filled(back, PANEL_RADIUS, open_backdrop());
            }
        }
        for (placed, galley, c) in placed_rows {
            let clip = Rect::from_min_max(
                Pos2::new(x, top_limit),
                Pos2::new(x + width, placed.bottom().max(top_limit)),
            );
            let cp = p.with_clip_rect(clip);
            super::goal::paint_chip(&cp, placed, pal, false);
            cp.galley(placed.min + pad, galley, c);
        }
    }

    fn draw_input(
        &self,
        p: &Painter,
        rect: Rect,
        text: &str,
        char_count: usize,
        layout: &InputLayout,
        counter: Option<(Arc<Galley>, Color32)>,
    ) {
        paint_panel(p, rect, panel_edge_focus());
        let (glyph, gcol) = prompt_glyph(text);
        let prompt_pos = Pos2::new(
            rect.left() + INPUT_PAD_X + (PROMPT_SLOT_W - 4.) * 0.5,
            rect.top() + rect.height().min(INPUT_MIN_HEIGHT) * 0.5,
        );
        p.text(
            prompt_pos,
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(PROMPT_FONT_SIZE),
            gcol,
        );
        let text_left = rect.left() + INPUT_PAD_X + PROMPT_SLOT_W - 1.;
        let text_right = (rect.right() - INPUT_PAD_X - layout.reserve_right + 1.).max(text_left);
        let clip = Rect::from_min_max(
            Pos2::new(text_left, rect.top() + 2.),
            Pos2::new(text_right, rect.bottom() - 2.),
        );
        let cp = p.with_clip_rect(clip);
        let origin = input_text_origin(layout, rect);
        if text.is_empty() {
            cp.text(
                Pos2::new(origin.x, rect.center().y),
                Align2::LEFT_CENTER,
                tr("desk.chat.placeholder"),
                FontId::proportional(PLACEHOLDER_FONT_SIZE),
                text_dim(),
            );
        } else {
            cp.galley(origin, layout.galley.clone(), text_main());
        }
        if (self.now * 2.) as i64 % 2 == 0 {
            let seg = caret_segment(layout, self.chat.line.cursor(), char_count, rect);
            cp.line_segment(seg, Stroke::new(CARET_WIDTH, accent()));
        }
        if let Some((galley, color)) = counter {
            let cy = if layout.galley.rows.len() <= 1 {
                rect.center().y
            } else {
                rect.bottom() - INPUT_PAD_Y - galley.size().y * 0.5
            };
            let pos = Pos2::new(
                rect.right() - INPUT_PAD_X - galley.size().x,
                cy - galley.size().y * 0.5,
            );
            p.galley(pos, galley, color);
        }
    }
}
