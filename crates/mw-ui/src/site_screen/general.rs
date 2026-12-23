//! 升级版结构化通用站点基座（`General`）。
//!
//! 保留宝库解谜盘面（`site_grid`）、滚动条拖拽与精确按钮索引；
//! 将普通文本行升级为微底带键值行（标签次要色 + 右对齐等宽读数 + 语义状态色条），
//! 并在支持时将底部按钮划分为「物料投取」与「控制命令」语义区分样式。

use super::chrome::{draw_action_button, draw_panel_shell, radius, tone_colors};
use super::model::GeneralView;
use super::{SiteScreen, BAR_W, BTN_H, GAP, MIN_ROWS, ONE_COLUMN, WIDE, WIDTH};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::machine::Tone;
use crate::site_diagram;
use crate::site_grid;
use crate::theme::{PAD, TEXT_SIZE};
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO};
use crate::widgets::{draw_focus_ring, scrollbar, ButtonVariant};

pub(super) fn columns_for(buttons: usize, height: f32) -> usize {
    if buttons > ONE_COLUMN || (buttons > 4 && height < 420.0) {
        2
    } else {
        1
    }
}

/// `room` 高里显示几行；放不下时留一行给“第几行 / 共几行”。
pub(super) fn rows_in(room: f32, rows: usize) -> usize {
    let fit = (room / super::ROW_H).max(0.0) as usize;
    if rows <= fit {
        rows
    } else {
        fit.saturating_sub(1).max(MIN_ROWS).min(rows)
    }
}

/// 窗口矩形与一屏行数。
pub(super) fn layout(size: (f32, f32), rows: usize, buttons: usize, grid: usize) -> (Rect, usize) {
    let rest = buttons.saturating_sub(grid);
    let cols = columns_for(rest, size.1);
    let lines_of_buttons = rest.div_ceil(cols) + 1;
    let fixed =
        28.0 + site_grid::height(grid) + lines_of_buttons as f32 * (BTN_H + GAP) + 2.0 * PAD;
    let width = if cols > 1 { WIDE } else { WIDTH };
    let width = width.min((size.0 - 8.0).max(260.0));
    let shown = rows_in(size.1 - fixed, rows);
    let lines = shown + usize::from(shown < rows);
    let h = (fixed + lines as f32 * super::ROW_H).min((size.1 - 4.0).max(200.0));
    let rect = Rect::new(
        ((size.0 - width) / 2.0).floor().max(0.0),
        ((size.1 - h) / 2.0).floor().max(0.0),
        width,
        h,
    );
    (rect, shown)
}

pub(super) fn scrollbar_track(s: &SiteScreen) -> Rect {
    Rect::new(
        s.rect.right() - PAD - BAR_W,
        s.rect.y + 28.0,
        BAR_W,
        (s.shown as f32 * super::ROW_H).max(0.0),
    )
}

pub(super) fn jump_scroll(s: &mut SiteScreen, y: f32) {
    let track = scrollbar_track(s);
    let max_first = s.rows.len().saturating_sub(s.shown);
    if max_first == 0 || track.h <= 0.0 {
        return;
    }
    let frac = ((y - track.y) / track.h).clamp(0.0, 1.0);
    s.first = (frac * max_first as f32).round() as usize;
}

pub(super) fn button_rect(s: &SiteScreen, i: usize) -> Rect {
    let mut top = s.rows_bottom() + PAD;
    if !s.layers.is_empty() {
        top += site_diagram::height(&s.layers, s.rect.w - 2.0 * PAD, s.cell) + PAD;
    }
    let full = s.rect.w - 2.0 * PAD;
    let left = s.rect.x + PAD;
    if i < s.grid {
        return site_grid::rect(i, s.grid, left, top, full);
    }
    top += site_grid::height(s.grid);
    let i = i - s.grid;
    let n = s.buttons.len().saturating_sub(s.grid);
    let cols = columns_for(n, s.size.1);
    let (line, col, w) = if i >= n {
        (n.div_ceil(cols), 0, full)
    } else {
        let w = (full - GAP * (cols - 1) as f32) / cols as f32;
        (i / cols, i % cols, w)
    };
    Rect::new(
        s.rect.x + PAD + col as f32 * (w + GAP),
        top + line as f32 * (BTN_H + GAP),
        w,
        BTN_H,
    )
}

fn split_kv(row: &str) -> Option<(&str, &str)> {
    row.split_once('：').or_else(|| row.split_once(": "))
}

pub(super) fn draw(s: &SiteScreen, v: &GeneralView, out: &mut DrawList) {
    let t = out.look.tokens();
    let bp = s.breakpoint();
    draw_panel_shell(out, s.rect, &s.title, t.accent_primary.fg, None);
    let has_scroll = s.shown < s.rows.len();
    let text_right = if has_scroll {
        scrollbar_track(s).x - 4.0
    } else {
        s.rect.right() - PAD
    };
    let row_w = (text_right - (s.rect.x + PAD)).max(80.0);
    let visible = s.rows.iter().enumerate().skip(s.first);
    for (line, (i, row)) in visible.take(s.shown).enumerate() {
        let y = s.rect.y + 28.0 + line as f32 * super::ROW_H;
        let band = Rect::new(s.rect.x + PAD, y + 1.0, row_w, super::ROW_H - 2.0);
        let tone = s.tones.get(i).copied().unwrap_or_default();
        if line % 2 == 1 || tone != Tone::Quiet {
            let bg = if tone == Tone::Quiet {
                t.surface_elevated.with_alpha(90)
            } else {
                tone_colors(out, tone).1
            };
            out.fill_rounded(band, radius(out, Radius::R1), bg);
        }
        let mut x = band.x + 4.0;
        if tone != Tone::Quiet {
            let (fg, _, _) = tone_colors(out, tone);
            out.fill(Rect::new(band.x + 1.0, band.y + 2.0, 3.0, band.h - 4.0), fg);
            x += 5.0;
        }
        if let Some((k, val)) = split_kv(row) {
            let val_w = (band.right() - x - 4.0) * 0.48;
            out.styled_text(
                x,
                y + 3.0,
                k,
                FONT_CAPTION.min(TEXT_SIZE),
                FontStyle::Regular,
                Some((band.right() - x - val_w - 6.0).max(20.0)),
                t.text_secondary,
                Align::Left,
            );
            let val_fg = if tone == Tone::Quiet {
                t.text_primary
            } else {
                tone_colors(out, tone).0
            };
            out.styled_text(
                band.right() - 4.0,
                y + 3.0,
                val,
                FONT_CAPTION.min(TEXT_SIZE),
                FontStyle::MonoNumeric,
                Some(val_w.max(20.0)),
                val_fg,
                Align::Right,
            );
        } else {
            out.styled_text(
                x,
                y + 3.0,
                row,
                FONT_CAPTION.min(TEXT_SIZE),
                FontStyle::Regular,
                Some((band.right() - x - 4.0).max(20.0)),
                t.text_primary,
                Align::Left,
            );
        }
    }
    if has_scroll {
        let track = scrollbar_track(s);
        let active = s.dragging_scroll || track.contains(s.pointer.0, s.pointer.1);
        scrollbar(out, track, s.first, s.rows.len(), s.shown, active);
        let text = format!("{}–{} / {}", s.first + 1, s.first + s.shown, s.rows.len());
        out.styled_text(
            text_right,
            s.rows_bottom() - super::ROW_H + 3.0,
            &text,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(row_w),
            t.text_secondary,
            Align::Right,
        );
    }
    let origin = (s.rect.x + PAD, s.rows_bottom() + PAD);
    if !s.layers.is_empty() {
        site_diagram::draw(out, &s.layers, origin, s.rect.w - 2.0 * PAD, s.cell);
    }
    if let Some(board) =
        site_grid::board_rect(s.grid, s.rect.x + PAD, origin.1, s.rect.w - 2.0 * PAD)
    {
        site_grid::draw_board(out, board);
    }
    let close = crate::i18n::tr("ui.label.close");
    let labels = s.buttons.iter().chain(std::iter::once(&close));
    for (i, label) in labels.enumerate() {
        let r = button_rect(s, i);
        let var = if i == s.buttons.len() {
            ButtonVariant::Ghost
        } else if v.transfer_indices.contains(&i) {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        };
        draw_action_button(
            out,
            r,
            label,
            var,
            r.contains(s.pointer.0, s.pointer.1),
            true,
            false,
            bp,
        );
        if s.focus == Some(i) {
            draw_focus_ring(out, r);
        }
    }
}
