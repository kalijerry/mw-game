//! 聊天栏宽度限制、自动换行与输入框 4 行滚动窗口的布局计算。

use super::chat_style::{text_main, INPUT_MIN_HEIGHT, INPUT_PAD_X, INPUT_PAD_Y, PROMPT_SLOT_W};
use egui::text::{CCursor, LayoutJob, TextFormat, TextWrapping};
use egui::{Color32, FontId, Galley, Painter, Pos2, Rect};
use std::ops::Range;
use std::sync::Arc;

/// 聊天区（消息、输入框、候选列表、参数提示）统一最大宽度（逻辑像素）。
pub(super) const CHAT_MAX_WIDTH: f32 = 600.;
/// 聊天区左右留白（逻辑像素），窄屏最大宽度为 `屏宽 - 2 * CHAT_SIDE_MARGIN`。
pub(super) const CHAT_SIDE_MARGIN: f32 = 12.;
/// 聊天消息顶部安全边距（逻辑像素）。
pub(super) const CHAT_TOP_MARGIN: f32 = 12.;
/// 聊天区底边距窗口底部的距离（逻辑像素），留出快捷栏。
pub(super) const CHAT_BOTTOM_OFFSET: f32 = 92.;
/// 聊天底边与指挥台工程队卡顶边之间的间隙（逻辑像素）。
pub(super) const CREW_CARD_GAP: f32 = 8.;

/// 聊天消息的底边：默认在窗口底边往上 `CHAT_BOTTOM_OFFSET`；指挥台卡片打开时不低于卡片顶边减间隙。
pub(super) fn chat_bottom(screen_bottom: f32, card_top: Option<f32>) -> f32 {
    let base = screen_bottom - CHAT_BOTTOM_OFFSET;
    card_top.map_or(base, |top| base.min(top - CREW_CARD_GAP))
}
/// 输入框自动换行后的最大可见视觉行数。
pub(super) const CHAT_MAX_INPUT_LINES: usize = 4;
/// 聊天框打开时最多显示的视觉行数（按整条消息计，不越过屏幕顶部）。
pub(super) const OPEN_VISUAL_LINES: usize = 14;
/// 输入框字号。
pub(super) const INPUT_FONT_SIZE: f32 = 16.;
/// 消息外框与输入框/候选区/参数提示之间的垂直间距。
pub(super) const OPEN_MSG_GAP: f32 = 8.;
/// 相邻两条消息外框之间的垂直间距。
pub(super) const MSG_GAP: f32 = 3.;

/// 输入框完成换行与 4 行窗口定位后的布局结果。
pub(super) struct InputLayout {
    pub(super) galley: Arc<Galley>,
    #[cfg(test)]
    pub(super) visible_rows: Range<usize>,
    #[cfg(test)]
    pub(super) cursor_row: usize,
    pub(super) scroll_y: f32,
    pub(super) box_height: f32,
    pub(super) extra_y: f32,
    pub(super) reserve_right: f32,
}

/// 计算聊天区统一最大宽度：`min(屏宽 - 24, 600)`，下限钳到 `0.`。
pub(super) fn chat_width(screen_width: f32) -> f32 {
    (screen_width - CHAT_SIDE_MARGIN * 2.).clamp(0., CHAT_MAX_WIDTH)
}

/// 计算输入框内文字的自动换行宽度（扣除左右内边距、左侧提示符槽与右侧计数预留）。
pub(super) fn input_wrap_width(box_width: f32, reserve_right: f32) -> f32 {
    (box_width - INPUT_PAD_X * 2. - PROMPT_SLOT_W - reserve_right.max(0.)).max(1.)
}

/// 计算消息及候选提示文字的自动换行宽度，保证外框不超出聊天区宽度。
pub(super) fn message_wrap_width(box_width: f32) -> f32 {
    (box_width - super::goal::LABEL_PAD.x * 2.).max(1.)
}

/// 构造带宽度限制的 `LayoutJob`（英文按词换行，中文按字换行）。
pub(super) fn wrap_job(text: String, font: FontId, color: Color32, max_width: f32) -> LayoutJob {
    let mut job = LayoutJob::single_section(text, TextFormat::simple(font, color));
    job.wrap = TextWrapping {
        max_width: max_width.max(1.),
        break_anywhere: false,
        ..Default::default()
    };
    job
}

/// 计算包含光标所在视觉行的连续可见行窗口，长度不超过 `max_rows`。
pub(super) fn visible_row_window(
    total_rows: usize,
    cursor_row: usize,
    max_rows: usize,
) -> Range<usize> {
    if total_rows == 0 || max_rows == 0 {
        return 0..0;
    }
    let clamped = cursor_row.min(total_rows - 1);
    let visible = total_rows.min(max_rows);
    let end = (clamped + 1).max(visible).min(total_rows);
    let start = end - visible;
    start..end
}

/// 从最新消息往前挑选可完整显示的条数，同时受视觉行数上限和可用高度限制。
///
/// 若可用高度为正但最新一条自身已超过上限，仍返回 `1`（绘制时裁剪到屏幕顶部）。
pub(super) fn select_open_message_count(
    row_counts_newest_first: &[usize],
    outer_heights_newest_first: &[f32],
    max_visual_rows: usize,
    available_height: f32,
    gap: f32,
) -> usize {
    if available_height <= 0. {
        return 0;
    }
    let len = row_counts_newest_first
        .len()
        .min(outer_heights_newest_first.len());
    let mut count = 0;
    let mut used_rows = 0;
    let mut used_height = 0.;
    for i in 0..len {
        let rows = row_counts_newest_first[i].max(1);
        let h = outer_heights_newest_first[i].max(0.);
        let needed = if count == 0 { h } else { used_height + gap + h };
        if count > 0 && (used_rows + rows > max_visual_rows || needed > available_height) {
            break;
        }
        used_rows += rows;
        used_height = needed;
        count += 1;
    }
    count
}

/// 计算一条消息所有视觉行共用的渐隐透明度（打开时恒为 `1.`）。
pub(super) fn message_alpha(open: bool, now: f64, born: f64, fade_seconds: f64) -> f32 {
    if open {
        1.
    } else {
        let age = (now - born) as f32;
        ((fade_seconds as f32 - age) / 1.5).clamp(0., 1.)
    }
}

/// 为输入框文本生成换行布局、4 行滚动窗口与实际框高。
pub(super) fn layout_input(
    p: &Painter,
    text: &str,
    cursor: usize,
    box_width: f32,
    font: FontId,
    reserve_right: f32,
) -> InputLayout {
    let min_line_h = font.size.max(1.);
    let reserve_right = reserve_right.max(0.);
    let wrap_w = input_wrap_width(box_width, reserve_right);
    let galley = p.layout_job(wrap_job(text.to_string(), font, text_main(), wrap_w));
    let total_rows = galley.rows.len();
    let clamped_cursor = cursor.min(text.chars().count());
    let cursor_row = if total_rows == 0 {
        0
    } else {
        galley
            .layout_from_cursor(CCursor::new(clamped_cursor))
            .row
            .min(total_rows - 1)
    };
    let visible_rows = visible_row_window(total_rows, cursor_row, CHAT_MAX_INPUT_LINES);
    let (scroll_y, content_h) = if visible_rows.is_empty() {
        (0., min_line_h)
    } else {
        let top = galley.rows[visible_rows.start].rect().top();
        let bottom = galley.rows[visible_rows.end - 1].rect().bottom();
        (top, (bottom - top).max(min_line_h))
    };
    let box_height = (content_h + INPUT_PAD_Y * 2.).max(INPUT_MIN_HEIGHT);
    let extra_y = ((box_height - INPUT_PAD_Y * 2.) - content_h).max(0.) / 2.;
    InputLayout {
        galley,
        #[cfg(test)]
        visible_rows,
        #[cfg(test)]
        cursor_row,
        scroll_y,
        box_height,
        extra_y,
        reserve_right,
    }
}

/// 返回输入框文字在屏幕上的绘制原点（已计入左侧提示符槽与 4 行窗口滚动偏移）。
pub(super) fn input_text_origin(layout: &InputLayout, rect: Rect) -> Pos2 {
    Pos2::new(
        rect.left() + INPUT_PAD_X + PROMPT_SLOT_W,
        rect.top() + INPUT_PAD_Y + layout.extra_y - layout.scroll_y,
    )
}

/// 返回输入框内光标竖线的屏幕坐标。
pub(super) fn caret_segment(
    layout: &InputLayout,
    cursor: usize,
    text_char_len: usize,
    rect: Rect,
) -> [Pos2; 2] {
    let origin = input_text_origin(layout, rect);
    let clamped = cursor.min(text_char_len);
    let local = layout.galley.pos_from_cursor(CCursor::new(clamped));
    let min_x = rect.left() + INPUT_PAD_X + PROMPT_SLOT_W - 1.;
    let max_x = (rect.right() - INPUT_PAD_X - layout.reserve_right + 1.).max(min_x);
    let x = (origin.x + local.min.x).clamp(min_x, max_x);
    let top = (origin.y + local.min.y).max(rect.top() + 3.);
    let bottom = (origin.y + local.max.y).min(rect.bottom() - 3.);
    [Pos2::new(x, top), Pos2::new(x, bottom.max(top + 1.))]
}
