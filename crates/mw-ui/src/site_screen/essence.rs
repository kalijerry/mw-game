//! 专题四：谐质魔法与研究树页（`EssenceResearch`）。
//!
//! 以 `func.vault` 幽紫与 `func.process` 晶青为主辅脉络；谐质余量拆分为彩色谐质芯片
//! （独立色点 + 等宽计数），研究项目以「已解锁 / 可解锁 / 前置不足」三态节点卡片呈现。

use super::chrome::{draw_action_button, draw_chip, draw_kv_card, draw_panel_shell, radius};
use super::flow::{self, Cell};
use super::model::{tr_key, EssenceChip, EssenceView, ResearchNodeState};
use super::{SiteScreen, BTN_H, GAP};
use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_MICRO, FONT_TITLE};
use crate::widgets::{text_width_at, ButtonVariant};

const CHIP_H: f32 = 18.0;
const NODE_H: f32 = 34.0;
const STAT_H: f32 = 26.0;
const STAT_ROW: f32 = 31.0;

/// 概括卡片的排法：最多三列，长说明多占几列。
fn stat_cells(v: &EssenceView, inner_w: f32) -> (Vec<Cell>, usize, usize) {
    let cols = v.stats.len().clamp(1, 3);
    let spans = v.stats.iter().map(|(label, value, _)| {
        let text = text_width_at(label, FONT_CAPTION) + text_width_at(value, FONT_CAPTION);
        flow::span_for(text + 26.0, inner_w, GAP, cols)
    });
    let (cells, rows) = flow::place(spans, cols);
    (cells, rows, cols)
}

/// 按钮的排法：多于三个时两列，一列放不下的文字独占一行。
fn button_cells(buttons: &[String], inner_w: f32) -> (Vec<Cell>, usize, usize) {
    let cols = if buttons.len() > 3 { 2 } else { 1 };
    let spans = buttons
        .iter()
        .map(|b| flow::span_for(text_width_at(b, FONT_TITLE) + 12.0, inner_w, GAP, cols));
    let (cells, rows) = flow::place(spans, cols);
    (cells, rows, cols)
}

fn chip_color([r, g, b]: [u8; 3]) -> Color {
    Color::rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
}

fn draw_essence_chips(out: &mut DrawList, area: Rect, chips: &[EssenceChip]) -> f32 {
    let t = out.look.tokens();
    let rad = radius(out, Radius::R4);
    let (mut x, mut y) = (area.x, area.y);
    for chip in chips {
        let text = format!("{} {}", chip.label, chip.count);
        let cw = (crate::widgets::text_width_at(&text, FONT_MICRO) + 22.0).clamp(44.0, 120.0);
        if x > area.x && x + cw > area.right() {
            x = area.x;
            y += CHIP_H + 3.0;
        }
        if y + CHIP_H > area.bottom() {
            break;
        }
        let r = Rect::new(x, y, cw, CHIP_H);
        let c = chip_color(chip.color);
        out.fill_rounded(r, rad, c.with_alpha(38));
        out.frame_rounded(r, rad, c.with_alpha(150), 1.0);
        out.fill_rounded(Rect::new(r.x + 5.0, r.y + 5.0, 8.0, 8.0), rad, c);
        out.styled_text(
            r.x + 16.0,
            r.y + 4.0,
            text,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some((r.w - 20.0).max(16.0)),
            t.text_primary,
            Align::Left,
        );
        x += cw + 4.0;
    }
    y + CHIP_H
}

pub(super) fn panel_rect(size: (f32, f32), v: &EssenceView, buttons: &[String]) -> Rect {
    let compact = Breakpoint::from_size(size.0, size.1) == Breakpoint::Compact;
    let w = (size.0 - 16.0).clamp(300.0, if compact { 600.0 } else { 540.0 });
    let rows = stat_cells(v, w - 2.0 * PAD).1;
    let stats_h = if rows == 0 {
        0.0
    } else {
        rows as f32 * STAT_ROW + 1.0
    };
    let chip_h = if v.chips.is_empty() {
        0.0
    } else {
        (v.chips.len().div_ceil(5) as f32 * (CHIP_H + 3.0)).min(46.0) + 4.0
    };
    let node_h = v.nodes.len().min(6) as f32 * (NODE_H + GAP);
    let btn_rows = button_cells(buttons, w - 2.0 * PAD).1;
    let want_h = 34.0
        + stats_h
        + chip_h
        + node_h
        + btn_rows as f32 * (BTN_H + GAP)
        + BTN_H
        + PAD * 2.0
        + 10.0;
    let h = want_h.min((size.1 - 12.0).max(240.0));
    Rect::new(
        ((size.0 - w) * 0.5).floor().max(0.0),
        ((size.1 - h) * 0.5).floor().max(0.0),
        w,
        h,
    )
}

pub(super) fn button_rect(s: &SiteScreen, _v: &EssenceView, i: usize) -> Rect {
    let x0 = s.rect.x + PAD;
    let inner_w = s.rect.w - 2.0 * PAD;
    if i >= s.buttons.len() {
        return Rect::new(x0, s.rect.bottom() - PAD - BTN_H, inner_w, BTN_H);
    }
    let (cells, rows, cols) = button_cells(&s.buttons, inner_w);
    let top = s.rect.bottom() - PAD - BTN_H - GAP - rows as f32 * (BTN_H + GAP);
    let (x, w) = flow::span_x(cells[i], x0, inner_w, GAP, cols);
    Rect::new(x, top + cells[i].0 as f32 * (BTN_H + GAP), w, BTN_H)
}

pub(super) fn draw(s: &SiteScreen, v: &EssenceView, out: &mut DrawList) {
    let t = out.look.tokens();
    let bp = s.breakpoint();
    let rad = radius(out, Radius::R2);
    let badge = tr_key("ui.site.badge.essence");
    draw_panel_shell(out, s.rect, &s.title, t.func_vault.fg, Some(&badge));

    let x0 = s.rect.x + PAD;
    let inner_w = s.rect.w - 2.0 * PAD;
    let mut y = s.rect.y + 34.0;

    let btn_rows = button_cells(&s.buttons, inner_w).1;
    let list_bottom = s.rect.bottom() - PAD - BTN_H - GAP - btn_rows as f32 * (BTN_H + GAP) - 4.0;

    // 顶部概括指标卡片（样本 / 储量 / 法阵 / 已解锁）；矮窗口只画按钮上方放得下的几行。
    if !v.stats.is_empty() {
        let (cells, rows, cols) = stat_cells(v, inner_w);
        let fit = (((list_bottom - y) / STAT_ROW) as usize).clamp(1, rows);
        for (cell, (lbl, val, tone)) in cells.iter().zip(&v.stats) {
            if cell.0 >= fit {
                break;
            }
            let (x, w) = flow::span_x(*cell, x0, inner_w, GAP, cols);
            let card = Rect::new(x, y + cell.0 as f32 * STAT_ROW, w, STAT_H);
            draw_kv_card(out, card, lbl, val, *tone);
        }
        y += fit as f32 * STAT_ROW;
    }

    // 谐质余量彩色芯片条。
    if !v.chips.is_empty() {
        let area = Rect::new(x0, y, inner_w, 46.0);
        y = draw_essence_chips(out, area, &v.chips) + 6.0;
    }

    // 研究/条目三态节点卡片列表。
    let visible = ((list_bottom - y) / (NODE_H + GAP)).max(1.0) as usize;
    let skip = s.sub_scroll.min(v.nodes.len().saturating_sub(visible));
    for (line, node) in v.nodes.iter().skip(skip).take(visible).enumerate() {
        let nr = Rect::new(x0, y + line as f32 * (NODE_H + GAP), inner_w, NODE_H);
        let (bg, border, fg, state_lbl) = match node.state {
            ResearchNodeState::Unlocked => (
                t.func_logistics.bg,
                t.func_logistics.border,
                t.func_logistics.fg,
                tr_key("ui.site.node.done"),
            ),
            ResearchNodeState::Ready => (
                t.func_process.bg,
                t.func_process.fg,
                t.func_process.fg,
                tr_key("ui.site.node.ready"),
            ),
            ResearchNodeState::Locked => (
                t.surface_recessed,
                t.border_subtle,
                t.text_disabled,
                tr_key("ui.site.node.locked"),
            ),
        };
        out.fill_rounded(nr, rad, bg);
        out.frame_rounded(
            nr,
            rad,
            border,
            if node.state == ResearchNodeState::Ready {
                1.5
            } else {
                1.0
            },
        );
        out.fill_rounded(
            Rect::new(nr.x + 8.0, nr.y + 12.0, 8.0, 8.0),
            Radius::R4.corners(),
            fg,
        );
        out.styled_text(
            nr.x + 22.0,
            nr.y + 5.0,
            &node.label,
            FONT_CAPTION,
            FontStyle::Semibold,
            Some((nr.w - 92.0).max(40.0)),
            if node.state == ResearchNodeState::Locked {
                t.text_secondary
            } else {
                t.text_primary
            },
            Align::Left,
        );
        let chip_r = Rect::new(nr.right() - 58.0, nr.y + 6.0, 50.0, 16.0);
        draw_chip(out, chip_r, &state_lbl, fg, bg, border);
        if !node.cost.is_empty() {
            let cost_area = Rect::new(nr.x + 22.0, nr.bottom() - 18.0, nr.w - 86.0, 16.0);
            let summary: String = node
                .cost
                .iter()
                .map(|c| format!("{} {}", c.label, c.count))
                .collect::<Vec<_>>()
                .join(" · ");
            out.styled_text(
                cost_area.x,
                cost_area.y,
                summary,
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(cost_area.w),
                t.text_secondary,
                Align::Left,
            );
        }
    }

    // 底部按钮（解锁/登记/仪式）。
    for (idx, label) in s.buttons.iter().enumerate() {
        let br = button_rect(s, v, idx);
        let var = if idx == 0 {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        };
        draw_action_button(
            out,
            br,
            label,
            var,
            br.contains(s.pointer.0, s.pointer.1),
            true,
            s.focus == Some(idx),
            bp,
        );
    }
    let close_idx = s.buttons.len();
    let close_r = button_rect(s, v, close_idx);
    draw_action_button(
        out,
        close_r,
        &crate::i18n::tr("ui.label.close"),
        ButtonVariant::Ghost,
        close_r.contains(s.pointer.0, s.pointer.1),
        true,
        s.focus == Some(close_idx),
        bp,
    );
}
