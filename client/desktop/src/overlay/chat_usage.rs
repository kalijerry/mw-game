//! 聊天框斜杠命令的参数用法高亮与说明条绘制。

use super::chat_style::{
    accent, paint_panel, panel_edge, text_dim, warn, DESC_FONT_SIZE, POPUP_GAP, POPUP_PAD_X,
    POPUP_PAD_Y, USAGE_FONT_SIZE,
};
use egui::text::{LayoutJob, TextFormat};
use egui::{FontId, Painter, Rect};
use mw_chat::ArgHint;
use mw_ui::i18n::tr;

const LINE_GAP: f32 = 2.;

/// 将字符索引区间转换为 UTF-8 字节区间，越界时夹紧到字符串长度。
pub(super) fn char_range_to_bytes(text: &str, range: std::ops::Range<usize>) -> (usize, usize) {
    let mut byte_start = text.len();
    let mut byte_end = text.len();
    for (i, (b, _)) in text.char_indices().enumerate() {
        if i == range.start {
            byte_start = b;
        }
        if i == range.end {
            byte_end = b;
            break;
        }
    }
    if range.start >= range.end || byte_start >= byte_end {
        (byte_start, byte_start)
    } else {
        (byte_start, byte_end)
    }
}

/// 构造带当前参数高亮的用法串排版任务。
fn usage_job(hint: &ArgHint, max_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = max_width;
    let font = FontId::proportional(USAGE_FONT_SIZE);
    let dim_fmt = TextFormat {
        font_id: font.clone(),
        color: if hint.too_many { warn() } else { text_dim() },
        ..Default::default()
    };
    let hl_fmt = TextFormat {
        font_id: font,
        color: accent(),
        ..Default::default()
    };
    let Some(range) = hint.highlight.clone() else {
        job.append(hint.usage, 0., dim_fmt);
        return job;
    };
    let (s, e) = char_range_to_bytes(hint.usage, range);
    if s > 0 {
        job.append(&hint.usage[..s], 0., dim_fmt.clone());
    }
    if e > s {
        job.append(&hint.usage[s..e], 0., hl_fmt);
    }
    if e < hint.usage.len() {
        job.append(&hint.usage[e..], 0., dim_fmt);
    }
    job
}

/// 计算参数提示框矩形与纯占用高度（不含 `input_rect.height()`）。
pub(super) fn draw_usage(p: &Painter, input_rect: Rect, hint: &ArgHint) -> f32 {
    let max_box_w = input_rect.width().max(120.);
    let inner_max_w = (max_box_w - POPUP_PAD_X * 2.).max(40.);
    let usage_color = if hint.too_many { warn() } else { text_dim() };
    let usage_galley = p.layout_job(usage_job(hint, inner_max_w));
    let desc_text = if hint.desc_key.is_empty() {
        String::new()
    } else {
        tr(hint.desc_key)
    };
    let desc_color = if hint.too_many { warn() } else { text_dim() };
    let desc_galley = if desc_text.is_empty() {
        None
    } else {
        Some(p.layout(
            desc_text,
            FontId::proportional(DESC_FONT_SIZE),
            desc_color,
            inner_max_w,
        ))
    };
    let content_w = usage_galley
        .size()
        .x
        .max(desc_galley.as_ref().map_or(0., |g| g.size().x));
    let box_w = (content_w + POPUP_PAD_X * 2.).min(max_box_w);
    let desc_h = desc_galley.as_ref().map_or(0., |g| LINE_GAP + g.size().y);
    let box_h = POPUP_PAD_Y + usage_galley.size().y + desc_h + POPUP_PAD_Y;
    let rect = Rect::from_min_size(
        egui::pos2(input_rect.left(), input_rect.top() - POPUP_GAP - box_h),
        egui::vec2(box_w, box_h),
    );
    let border = if hint.too_many { warn() } else { panel_edge() };
    paint_panel(p, rect, border);
    let text_x = rect.left() + POPUP_PAD_X;
    let usage_y = rect.top() + POPUP_PAD_Y;
    let usage_h = usage_galley.size().y;
    p.galley(egui::pos2(text_x, usage_y), usage_galley, usage_color);
    if let Some(galley) = desc_galley {
        p.galley(
            egui::pos2(text_x, usage_y + usage_h + LINE_GAP),
            galley,
            desc_color,
        );
    }
    box_h + POPUP_GAP
}

#[cfg(test)]
mod tests {
    use super::{char_range_to_bytes, draw_usage};
    use egui::{pos2, vec2, Context, LayerId, Order, Rect};

    #[test]
    fn converts_utf8_char_ranges() {
        let s = "/give [@s] <物品> [数量]";
        let (a, b) = char_range_to_bytes(s, 11..15);
        assert_eq!(&s[a..b], "<物品>");
        assert_eq!(char_range_to_bytes(s, 5..5), (5, 5));
        assert_eq!(char_range_to_bytes(s, 2..100), (2, s.len()));
    }

    #[test]
    fn draw_usage_returns_positive_height() {
        let ctx = Context::default();
        let input = Rect::from_min_size(pos2(12., 400.), vec2(480., 26.));
        let normal = mw_chat::arg_hint("/give stone ", 12, true).unwrap();
        let extra = mw_chat::arg_hint("/spawn extra", 12, true).unwrap();
        let mut h_normal = 0.;
        let mut h_extra = 0.;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            let p = ui
                .ctx()
                .layer_painter(LayerId::new(Order::Foreground, "usage-test".into()));
            h_normal = draw_usage(&p, input, &normal);
            h_extra = draw_usage(&p, input, &extra);
        });
        assert!(h_normal > 20., "expected positive height, got {h_normal}");
        assert!(h_extra > 20., "expected positive height, got {h_extra}");
        assert!(h_normal <= input.top(), "usage exceeds top of screen");
        assert!(h_extra <= input.top(), "extra usage exceeds top of screen");
    }

    #[test]
    fn draw_usage_fits_narrow_input_width() {
        let ctx = Context::default();
        let narrow = Rect::from_min_size(pos2(12., 400.), vec2(336., 26.));
        let normal = mw_chat::arg_hint("/give stone ", 12, true).unwrap();
        let mut h = 0.;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            let p = ui
                .ctx()
                .layer_painter(LayerId::new(Order::Foreground, "usage-narrow".into()));
            h = draw_usage(&p, narrow, &normal);
        });
        assert!(h > 20. && h < 200., "unexpected narrow height {h}");
    }
}
