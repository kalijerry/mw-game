//! 专题三：农牧、温室与生物实验室布局（`BioFarm`）。
//!
//! 顶部环境与生态因子条带（生态绿 / 水蓝微型仪表）、中部产出/培育/样本状态卡片
//! （带进度条与物品图标）、底部按控制/投取分组的操作按钮。

use super::chrome::{draw_action_button, draw_item_badge, draw_panel_shell, radius, tone_colors};
use super::model::{tr_key, BioView};
use super::{SiteScreen, BTN_H, GAP};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_MICRO};
use crate::widgets::{draw_flow_bar, ButtonVariant, FlowState};

const FACTOR_H: f32 = 36.0;
const CARD_H: f32 = 42.0;

fn btn_cols(buttons: usize, compact: bool) -> usize {
    if buttons > 8 && !compact {
        3
    } else if buttons > 3 {
        2
    } else {
        1
    }
}

pub(super) fn panel_rect(size: (f32, f32), v: &BioView, buttons: usize) -> Rect {
    let compact = Breakpoint::from_size(size.0, size.1) == Breakpoint::Compact;
    let w = (size.0 - 16.0).clamp(300.0, if compact { 600.0 } else { 540.0 });
    let factor_rows = usize::from(!v.factors.is_empty());
    let card_cols = if compact || v.cards.len() <= 1 { 1 } else { 2 };
    let card_rows = v.cards.len().div_ceil(card_cols).min(4);
    let cols = btn_cols(buttons, compact);
    let btn_rows = buttons.div_ceil(cols);
    let want_h = 34.0
        + factor_rows as f32 * (FACTOR_H + GAP)
        + card_rows as f32 * (CARD_H + GAP)
        + btn_rows as f32 * (BTN_H + GAP)
        + BTN_H
        + PAD * 2.0
        + 8.0;
    let h = want_h.min((size.1 - 12.0).max(240.0));
    Rect::new(
        ((size.0 - w) * 0.5).floor().max(0.0),
        ((size.1 - h) * 0.5).floor().max(0.0),
        w,
        h,
    )
}

pub(super) fn button_rect(s: &SiteScreen, _v: &BioView, i: usize) -> Rect {
    let compact = s.breakpoint() == Breakpoint::Compact;
    let x0 = s.rect.x + PAD;
    let inner_w = s.rect.w - 2.0 * PAD;
    let n = s.buttons.len();
    if i >= n {
        return Rect::new(x0, s.rect.bottom() - PAD - BTN_H, inner_w, BTN_H);
    }
    let cols = btn_cols(n, compact);
    let rows = n.div_ceil(cols);
    let top = s.rect.bottom() - PAD - BTN_H - GAP - rows as f32 * (BTN_H + GAP);
    let w = (inner_w - GAP * (cols - 1) as f32) / cols as f32;
    Rect::new(
        x0 + (i % cols) as f32 * (w + GAP),
        top + (i / cols) as f32 * (BTN_H + GAP),
        w,
        BTN_H,
    )
}

pub(super) fn draw(s: &SiteScreen, v: &BioView, out: &mut DrawList) {
    let t = out.look.tokens();
    let bp = s.breakpoint();
    let compact = bp == Breakpoint::Compact;
    let rad = radius(out, Radius::R2);
    let badge = tr_key("ui.site.badge.bio");
    draw_panel_shell(out, s.rect, &s.title, t.func_logistics.fg, Some(&badge));

    let x0 = s.rect.x + PAD;
    let inner_w = s.rect.w - 2.0 * PAD;
    let mut y = s.rect.y + 34.0;

    // 顶部环境与生态因子条带。
    if !v.factors.is_empty() {
        let count = v.factors.len().min(4);
        let fw = (inner_w - GAP * (count - 1) as f32) / count as f32;
        for (i, fac) in v.factors.iter().take(count).enumerate() {
            let fr = Rect::new(x0 + i as f32 * (fw + GAP), y, fw, FACTOR_H);
            let sem = if fac.fluid {
                t.func_fluid
            } else {
                t.func_logistics
            };
            out.fill_rounded(fr, rad, sem.bg);
            out.frame_rounded(fr, rad, sem.border, 1.0);
            out.styled_text(
                fr.x + 6.0,
                fr.y + 4.0,
                &fac.label,
                FONT_MICRO,
                FontStyle::Regular,
                Some((fr.w - 46.0).max(20.0)),
                t.text_secondary,
                Align::Left,
            );
            out.styled_text(
                fr.right() - 6.0,
                fr.y + 4.0,
                &fac.value_text,
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(46.0),
                sem.fg,
                Align::Right,
            );
            let bar_r = Rect::new(fr.x + 6.0, fr.bottom() - 10.0, (fr.w - 12.0).max(8.0), 5.0);
            out.fill_rounded(bar_r, radius(out, Radius::R1), t.surface_recessed);
            let fill_w = (bar_r.w * fac.ratio.clamp(0.0, 1.0)).max(0.0);
            if fill_w > 0.0 {
                out.fill_rounded(
                    Rect::new(bar_r.x, bar_r.y, fill_w, bar_r.h),
                    radius(out, Radius::R1),
                    sem.fg,
                );
            }
        }
        y += FACTOR_H + GAP;
    }

    // 中部状态、样本与生长卡片网格。
    let cols = if compact || v.cards.len() <= 1 { 1 } else { 2 };
    let cw = (inner_w - GAP * (cols - 1) as f32) / cols as f32;
    let btn_rows = s.buttons.len().div_ceil(btn_cols(s.buttons.len(), compact));
    let cards_bottom = s.rect.bottom() - PAD - BTN_H - GAP - btn_rows as f32 * (BTN_H + GAP) - 4.0;
    let max_rows = ((cards_bottom - y) / (CARD_H + GAP)).max(1.0) as usize;
    let skip = s
        .sub_scroll
        .min(v.cards.len().div_ceil(cols).saturating_sub(max_rows));
    for (vis, card) in v
        .cards
        .iter()
        .skip(skip * cols)
        .take(max_rows * cols)
        .enumerate()
    {
        let cr = Rect::new(
            x0 + (vis % cols) as f32 * (cw + GAP),
            y + (vis / cols) as f32 * (CARD_H + GAP),
            cw,
            CARD_H,
        );
        let (fg, bg, _) = tone_colors(out, card.tone);
        out.fill_rounded(
            cr,
            rad,
            if card.tone == crate::machine::Tone::Quiet {
                t.surface_elevated
            } else {
                bg
            },
        );
        out.frame_rounded(cr, rad, t.border_subtle, 1.0);
        let icon_r = Rect::new(cr.x + 6.0, cr.y + 8.0, 24.0, 24.0);
        draw_item_badge(out, icon_r, card.item, card.color);
        let tx = icon_r.right() + 7.0;
        let tw = (cr.right() - tx - 8.0).max(30.0);
        out.styled_text(
            tx,
            cr.y + 5.0,
            &card.label,
            FONT_MICRO,
            FontStyle::Regular,
            Some(tw * 0.56),
            t.text_secondary,
            Align::Left,
        );
        out.styled_text(
            cr.right() - 8.0,
            cr.y + 5.0,
            &card.value,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(tw * 0.46),
            if card.tone == crate::machine::Tone::Quiet {
                t.text_primary
            } else {
                fg
            },
            Align::Right,
        );
        if let Some(p) = card.progress {
            let flow_state = match card.tone {
                crate::machine::Tone::Blocked => FlowState::Blocked,
                crate::machine::Tone::Waiting => FlowState::Paused,
                _ => FlowState::Running,
            };
            draw_flow_bar(
                out,
                Rect::new(tx, cr.bottom() - 12.0, tw, 6.0),
                p,
                flow_state,
                0.0,
                true,
            );
        }
    }

    // 底部操作按钮。
    for (idx, label) in s.buttons.iter().enumerate() {
        let br = button_rect(s, v, idx);
        let var = if idx < v.control_count {
            ButtonVariant::Secondary
        } else {
            ButtonVariant::Ghost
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
