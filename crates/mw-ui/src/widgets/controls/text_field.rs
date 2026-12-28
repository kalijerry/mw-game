//! 输入框控件：通用单行输入框与带搜索图标、清除钮、真实测宽光标及裁切的搜索输入框。

use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::measure::TextMeasure;
use crate::skin::Look;
use crate::theme::*;
use crate::tokens::{Breakpoint, Radius, TOUCH_TARGET_MIN};
use crate::widgets::button::expand_hitbox;

/// 通用单行输入框：适配浅/深/经典/原生外观，焦点态绘制细竖光标。
pub fn text_field(
    out: &mut DrawList,
    rect: Rect,
    text: &str,
    placeholder: &str,
    focused: bool,
    hover: bool,
) {
    let bg = match out.look.palette() {
        Some(p) if out.look == Look::Light => p.button,
        _ => SLOT,
    };
    let (border, border_w) = if focused {
        (ACCENT, 2.0)
    } else if hover {
        (ACCENT_DIM, 1.0)
    } else {
        (PANEL_EDGE, 1.0)
    };
    out.fill(rect, bg);
    out.frame(rect, border, border_w);
    let (shown, color) = if text.is_empty() {
        (placeholder, TEXT_DIM)
    } else {
        (text, TEXT)
    };
    let tx = rect.x + 6.0;
    let ty = rect.y + (rect.h - TEXT_SIZE) / 2.0;
    if focused {
        out.edit.focused_len = text.chars().count();
        if out.edit.select_all && !text.is_empty() {
            let w = crate::widgets::text_width(text).min((rect.right() - 4.0 - tx).max(0.0));
            out.fill(Rect::new(tx, ty - 1.0, w, TEXT_SIZE + 2.0), ACCENT_DIM);
        }
    }
    out.text(tx, ty, shown, TEXT_SIZE, color, Align::Left);
    if focused {
        let caret_x = if text.is_empty() {
            tx
        } else {
            tx + crate::widgets::text_width(text) + 1.0
        };
        let clamped_x = caret_x.min((rect.right() - 4.0).max(rect.x));
        let caret_h = (rect.h - 6.0).max(TEXT_SIZE).min(rect.h);
        out.fill(
            Rect::new(clamped_x, rect.y + (rect.h - caret_h) / 2.0, 1.5, caret_h),
            ACCENT,
        );
    }
    crate::draw::hint_text_input(out, rect, placeholder, text, hover, focused);
}

/// 标准搜索输入框：前缀搜索图标、有文本时显示清除钮、真实 [`TextMeasure`] 光标定位与裁切防溢出。
///
/// 当 `text` 非空时返回清除按钮的命中矩形（`Compact` 下自动扩展热区至 ≥ 44pt 居中判定）。
#[allow(clippy::too_many_arguments)]
pub fn search_field(
    out: &mut DrawList,
    rect: Rect,
    text: &str,
    placeholder: &str,
    focused: bool,
    hover: bool,
    measure: &dyn TextMeasure,
    breakpoint: Breakpoint,
) -> Option<Rect> {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return None;
    }
    let tokens = out.look.tokens();
    let radius = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    out.fill_rounded(rect, radius, tokens.surface_recessed);
    let (border, bw) = if focused {
        (tokens.border_focus, 2.0)
    } else if hover {
        (tokens.accent_primary.border, 1.0)
    } else {
        (tokens.border_default, 1.0)
    };
    out.frame_rounded(rect, radius, border, bw);

    let icon_side = 14.0_f32.min((rect.h - 6.0).max(8.0)).min(rect.w);
    let icon_r = Rect::new(
        rect.x + 6.0,
        rect.y + (rect.h - icon_side) * 0.5,
        icon_side,
        icon_side,
    );
    out.icon(icon_r, IconKind::Search, tokens.text_secondary);

    let clear_rect = (!text.is_empty()).then(|| {
        let side = (rect.h - 6.0).clamp(12.0, 18.0).min(rect.w * 0.3);
        Rect::new(
            rect.right() - side - 5.0,
            rect.y + (rect.h - side) * 0.5,
            side,
            side,
        )
    });
    if let Some(cr) = clear_rect {
        out.icon(cr, IconKind::Close, tokens.text_secondary);
    }

    let text_x = icon_r.right() + 5.0;
    let right_limit = clear_rect.map_or(rect.right() - 6.0, |c| c.x - 4.0);
    let clip = Rect::new(
        text_x,
        rect.y + 1.0,
        (right_limit - text_x).max(0.0),
        (rect.h - 2.0).max(0.0),
    );
    if clip.w > 0.0 && clip.h > 0.0 {
        let measured_w = measure.width(text, FontStyle::Regular, TEXT_SIZE);
        let scroll_x = (measured_w + 3.0 - clip.w).max(0.0);
        let shown = if text.is_empty() { placeholder } else { text };
        // 内凹槽位中输入文本固定使用 text_primary（确保浅色瓷昼下 ≥ 10:1）。
        let fg = if text.is_empty() {
            tokens.text_secondary
        } else {
            tokens.text_primary
        };
        if focused {
            out.edit.focused_len = text.chars().count();
        }
        out.with_clip(clip, |out| {
            if focused && out.edit.select_all && !text.is_empty() {
                let mark = Rect::new(
                    text_x - scroll_x,
                    rect.y + (rect.h - TEXT_SIZE) * 0.5 - 1.0,
                    measured_w,
                    TEXT_SIZE + 2.0,
                );
                out.fill(mark, tokens.accent_primary.border);
            }
            out.styled_text(
                text_x - scroll_x,
                rect.y + (rect.h - TEXT_SIZE) * 0.5,
                shown,
                TEXT_SIZE,
                FontStyle::Regular,
                None,
                fg,
                Align::Left,
            );
            if focused {
                let caret_x = (text_x + measured_w - scroll_x + 1.0)
                    .clamp(clip.x, (clip.right() - 1.5).max(clip.x));
                let caret_h = (rect.h - 8.0).max(TEXT_SIZE).min(rect.h);
                out.fill(
                    Rect::new(caret_x, rect.y + (rect.h - caret_h) * 0.5, 1.5, caret_h),
                    tokens.border_focus,
                );
            }
        });
    }
    crate::draw::hint_text_input(out, rect, placeholder, text, hover, focused);
    clear_rect.map(|r| expand_hitbox(r, breakpoint, TOUCH_TARGET_MIN))
}
