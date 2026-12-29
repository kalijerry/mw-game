//! 专题五：村民交易双栏界面（`Trade`）。
//!
//! 顶部显示村民姓名、职业与阶位经验徽标、治愈/村落英雄折扣芯片与工分余额；
//! 主体为卡片式货单，每张卡片展示物品图标、方向徽标、名称数量、剩余库存、调价读数、
//! 可预测锚点标记以及无障碍一键补料快捷交易按钮。

use super::chrome::{draw_action_button, draw_chip, draw_item_badge, draw_panel_shell, radius};
use super::model::{tr_key, TradeSide, TradeView};
use super::{SiteScreen, BTN_H, GAP};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_MICRO, FONT_TITLE};
use crate::widgets::{scrollbar, ButtonVariant};
mod draw_ops;
pub(super) use draw_ops::draw;

const HEADER_BAR_H: f32 = 42.0;
const OFFER_H: f32 = 64.0;
const QUICK_W: f32 = 68.0;
const QUICK_H: f32 = 18.0;

fn offer_cols(compact: bool, count: usize) -> usize {
    if compact || count <= 1 {
        1
    } else {
        2
    }
}

pub(super) fn panel_rect(size: (f32, f32), v: &TradeView) -> Rect {
    let compact = Breakpoint::from_size(size.0, size.1) == Breakpoint::Compact;
    let w = (size.0 - 16.0).clamp(300.0, if compact { 600.0 } else { 620.0 });
    let cols = offer_cols(compact, v.offers.len());
    let rows = v.offers.len().max(1).div_ceil(cols);
    let want_h =
        34.0 + HEADER_BAR_H + GAP + rows as f32 * (OFFER_H + GAP) + BTN_H + PAD * 2.0 + 8.0;
    let h = want_h.min((size.1 - 12.0).max(220.0));
    Rect::new(
        ((size.0 - w) * 0.5).floor().max(0.0),
        ((size.1 - h) * 0.5).floor().max(0.0),
        w,
        h,
    )
}

fn offers_bounds(s: &SiteScreen, v: &TradeView) -> (f32, f32, usize, usize) {
    let compact = s.breakpoint() == Breakpoint::Compact;
    let cols = offer_cols(compact, v.offers.len());
    let top = s.rect.y + 34.0 + HEADER_BAR_H + GAP;
    let bottom = (s.rect.bottom() - PAD - BTN_H - GAP).max(top);
    let visible_rows = ((bottom - top) / (OFFER_H + GAP)).floor().max(0.0) as usize;
    (top, bottom, cols, visible_rows)
}

pub(super) fn max_scroll(s: &SiteScreen, v: &TradeView) -> usize {
    let (_, _, cols, vis_rows) = offers_bounds(s, v);
    let total_rows = v.offers.len().div_ceil(cols.max(1));
    total_rows.saturating_sub(vis_rows)
}

fn visible_offer_range(s: &SiteScreen, v: &TradeView) -> (usize, usize) {
    let (_, _, cols, vis_rows) = offers_bounds(s, v);
    if vis_rows == 0 || v.offers.is_empty() {
        return (0, 0);
    }
    let first_row = s.sub_scroll.min(max_scroll(s, v));
    let start = (first_row * cols).min(v.offers.len());
    let end = (start + vis_rows * cols).min(v.offers.len());
    (start, end)
}

fn card_rect(s: &SiteScreen, v: &TradeView, pos: usize) -> Rect {
    let x0 = s.rect.x + PAD;
    let inner_w = s.rect.w - 2.0 * PAD;
    let (top, _, cols, _) = offers_bounds(s, v);
    let (start, end) = visible_offer_range(s, v);
    if pos < start || pos >= end {
        return Rect::new(0.0, 0.0, 0.0, 0.0);
    }
    let list_w = inner_w - if max_scroll(s, v) > 0 { 11.0 } else { 0.0 };
    let cw = (list_w - GAP * (cols - 1) as f32) / cols as f32;
    let vis = pos - start;
    Rect::new(
        x0 + (vis % cols) as f32 * (cw + GAP),
        top + (vis / cols) as f32 * (OFFER_H + GAP),
        cw,
        OFFER_H,
    )
}

pub(super) fn quick_rect(card: Rect) -> Rect {
    Rect::new(
        card.right() - QUICK_W - 6.0,
        card.bottom() - QUICK_H - 6.0,
        QUICK_W,
        QUICK_H,
    )
}

pub(super) fn button_rect(s: &SiteScreen, v: &TradeView, i: usize) -> Rect {
    let x0 = s.rect.x + PAD;
    let inner_w = s.rect.w - 2.0 * PAD;
    if i >= s.buttons.len() {
        return Rect::new(x0, s.rect.bottom() - PAD - BTN_H, inner_w, BTN_H);
    }
    if let Some(pos) = v.offers.iter().position(|o| o.quick_action_idx == Some(i)) {
        let cr = card_rect(s, v, pos);
        return if cr.w > 0.0 && cr.h > 0.0 {
            quick_rect(cr)
        } else {
            Rect::new(0.0, 0.0, 0.0, 0.0)
        };
    }
    let Some(pos) = v.offers.iter().position(|o| o.action_idx == i) else {
        return Rect::new(0.0, 0.0, 0.0, 0.0);
    };
    card_rect(s, v, pos)
}
