//! 专题五：村民交易双栏界面（`Trade`）。
//!
//! 顶部显示村民姓名、职业徽标与玩家当前等宽工分余额；主体为卡片式货单，
//! 每条报价展示物品图标、名称 + 数量、买卖方向徽标、币值与可交易/缺货/售罄状态芯片。

use super::chrome::{draw_action_button, draw_chip, draw_item_badge, draw_panel_shell, radius};
use super::model::{tr_key, TradeSide, TradeView};
use super::{SiteScreen, BTN_H, GAP};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_MICRO, FONT_TITLE};
use crate::widgets::{scrollbar, ButtonVariant};

const HEADER_BAR_H: f32 = 30.0;
const OFFER_H: f32 = 52.0;

fn offer_cols(compact: bool, count: usize) -> usize {
    if compact || count <= 1 {
        1
    } else {
        2
    }
}

pub(super) fn panel_rect(size: (f32, f32), v: &TradeView) -> Rect {
    let compact = Breakpoint::from_size(size.0, size.1) == Breakpoint::Compact;
    let w = (size.0 - 16.0).clamp(300.0, if compact { 600.0 } else { 580.0 });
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

pub(super) fn button_rect(s: &SiteScreen, v: &TradeView, i: usize) -> Rect {
    let x0 = s.rect.x + PAD;
    let inner_w = s.rect.w - 2.0 * PAD;
    if i >= s.buttons.len() {
        return Rect::new(x0, s.rect.bottom() - PAD - BTN_H, inner_w, BTN_H);
    }
    let (top, _, cols, _) = offers_bounds(s, v);
    let (start, end) = visible_offer_range(s, v);
    let Some(pos) = v.offers.iter().position(|o| o.action_idx == i) else {
        return Rect::new(0.0, 0.0, 0.0, 0.0);
    };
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

pub(super) fn draw(s: &SiteScreen, v: &TradeView, out: &mut DrawList) {
    let t = out.look.tokens();
    let bp = s.breakpoint();
    let rad = radius(out, Radius::R2);
    draw_panel_shell(out, s.rect, &s.title, t.func_power.fg, Some(&v.profession));

    let x0 = s.rect.x + PAD;
    let inner_w = s.rect.w - 2.0 * PAD;
    let bar_r = Rect::new(x0, s.rect.y + 34.0, inner_w, HEADER_BAR_H);
    out.fill_rounded(bar_r, rad, t.surface_console);
    out.frame_rounded(bar_r, rad, t.border_subtle, 1.0);
    out.styled_text(
        bar_r.x + 10.0,
        bar_r.y + 8.0,
        &v.villager_name,
        FONT_TITLE.min(13.0),
        FontStyle::Semibold,
        Some((bar_r.w - 150.0).max(60.0)),
        t.text_primary,
        Align::Left,
    );
    let coin_pill = Rect::new(bar_r.right() - 134.0, bar_r.y + 5.0, 126.0, 20.0);
    draw_chip(
        out,
        coin_pill,
        &v.coins_label,
        t.func_power.fg,
        t.func_power.bg,
        t.func_power.border,
    );

    if v.offers.is_empty() {
        out.styled_text(
            s.rect.x + s.rect.w * 0.5,
            bar_r.bottom() + 22.0,
            tr_key("ui.site.trade.empty"),
            FONT_CAPTION,
            FontStyle::Regular,
            Some(inner_w),
            t.text_secondary,
            Align::Center,
        );
    }

    let (offers_top, offers_bottom, cols, vis_rows) = offers_bounds(s, v);
    let (start, end) = visible_offer_range(s, v);
    let clip_r = Rect::new(
        x0,
        offers_top,
        inner_w,
        (offers_bottom - offers_top).max(0.0),
    );
    out.with_clip(clip_r, |out| {
        for offer in v.offers.iter().take(end).skip(start) {
            let cr = button_rect(s, v, offer.action_idx);
            if cr.w <= 0.0 || cr.h <= 0.0 {
                continue;
            }
            let hover = cr.contains(s.pointer.0, s.pointer.1);
            let focused = s.focus == Some(offer.action_idx);
            let active = offer.ready && !offer.sold_out;
            let bg = if !active {
                t.surface_recessed
            } else if hover {
                t.surface_elevated
            } else {
                t.surface_console
            };
            let border = if focused {
                t.border_focus
            } else if hover && active {
                t.accent_primary.fg
            } else if active {
                t.border_subtle
            } else {
                t.border_default
            };
            out.fill_rounded(cr, rad, bg);
            out.frame_rounded(
                cr,
                rad,
                border,
                if focused || (hover && active) {
                    1.5
                } else {
                    1.0
                },
            );

            let icon_r = Rect::new(cr.x + 8.0, cr.y + 10.0, 32.0, 32.0);
            draw_item_badge(out, icon_r, offer.item, offer.color);

            // 买卖方向徽标。
            let (side_txt, side_sem) = match offer.side {
                TradeSide::Sell => (tr_key("ui.site.trade.sell"), t.func_logistics),
                TradeSide::Buy => (tr_key("ui.site.trade.buy"), t.func_fluid),
            };
            let dir_r = Rect::new(icon_r.right() + 8.0, cr.y + 8.0, 26.0, 16.0);
            draw_chip(
                out,
                dir_r,
                &side_txt,
                side_sem.fg,
                side_sem.bg,
                side_sem.border,
            );

            // 物品名与数量。
            let item_txt = format!("{} ×{}", offer.name, offer.count);
            out.styled_text(
                dir_r.right() + 6.0,
                cr.y + 8.0,
                item_txt,
                FONT_CAPTION,
                FontStyle::Semibold,
                Some((cr.right() - dir_r.right() - 16.0).max(40.0)),
                if active {
                    t.text_primary
                } else {
                    t.text_disabled
                },
                Align::Left,
            );

            // 币值交换箭头读数。
            let coin_txt = match offer.side {
                TradeSide::Sell => {
                    format!("→ +{} {}", offer.coins, tr_key("ui.site.trade.unit"))
                }
                TradeSide::Buy => format!("← -{} {}", offer.coins, tr_key("ui.site.trade.unit")),
            };
            out.styled_text(
                icon_r.right() + 8.0,
                cr.bottom() - 19.0,
                coin_txt,
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some((cr.w - 116.0).max(40.0)),
                if active {
                    t.func_power.fg
                } else {
                    t.text_disabled
                },
                Align::Left,
            );

            // 状态芯片（售罄 / 不足 / 可成交）。
            let (st_txt, st_fg, st_bg, st_bd) = if offer.sold_out {
                (
                    tr_key("ui.site.trade.sold_out"),
                    t.func_danger.fg,
                    t.func_danger.bg,
                    t.func_danger.border,
                )
            } else if !offer.ready {
                (
                    tr_key("ui.site.trade.short"),
                    t.func_power.fg,
                    t.func_power.bg,
                    t.func_power.border,
                )
            } else {
                (
                    tr_key("ui.site.trade.ready"),
                    t.func_logistics.fg,
                    t.func_logistics.bg,
                    t.func_logistics.border,
                )
            };
            draw_chip(
                out,
                Rect::new(cr.right() - 56.0, cr.bottom() - 22.0, 48.0, 16.0),
                &st_txt,
                st_fg,
                st_bg,
                st_bd,
            );
        }
    });
    if max_scroll(s, v) > 0 && vis_rows > 0 {
        let total_rows = v.offers.len().div_ceil(cols.max(1));
        let first_row = s.sub_scroll.min(max_scroll(s, v));
        let track = Rect::new(
            s.rect.right() - PAD - 7.0,
            offers_top,
            7.0,
            (offers_bottom - offers_top).max(16.0),
        );
        scrollbar(out, track, first_row, total_rows, vis_rows, false);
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
