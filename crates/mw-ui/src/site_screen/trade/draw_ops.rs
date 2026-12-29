//! 从 `trade` 拆出：`draw`（支持阶位经验、折扣徽标、库存与一键快捷交易按钮）。

use super::*;
use crate::i18n::tr_args;

pub(in super::super) fn draw(s: &SiteScreen, v: &TradeView, out: &mut DrawList) {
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
        bar_r.y + 5.0,
        &v.villager_name,
        FONT_TITLE.min(13.0),
        FontStyle::Semibold,
        Some((bar_r.w - 150.0).max(60.0)),
        t.text_primary,
        Align::Left,
    );
    out.styled_text(
        bar_r.x + 10.0,
        bar_r.y + 23.0,
        &v.tier_label,
        FONT_MICRO,
        FontStyle::Regular,
        Some((bar_r.w - 260.0).max(60.0)),
        t.text_secondary,
        Align::Left,
    );
    let mut chip_right = bar_r.right() - 8.0;
    let coin_w = 122.0;
    draw_chip(
        out,
        Rect::new(chip_right - coin_w, bar_r.y + 11.0, coin_w, 20.0),
        &v.coins_label,
        t.func_power.fg,
        t.func_power.bg,
        t.func_power.border,
    );
    chip_right -= coin_w + 6.0;
    if v.hero_active {
        let w = 64.0;
        draw_chip(
            out,
            Rect::new(chip_right - w, bar_r.y + 12.0, w, 18.0),
            &tr_key("ui.site.trade.hero"),
            t.func_logistics.fg,
            t.func_logistics.bg,
            t.func_logistics.border,
        );
        chip_right -= w + 4.0;
    }
    if v.cured_stacks > 0 {
        let w = 64.0;
        draw_chip(
            out,
            Rect::new(chip_right - w, bar_r.y + 12.0, w, 18.0),
            &tr_key("ui.site.trade.cured"),
            t.func_fluid.fg,
            t.func_fluid.bg,
            t.func_fluid.border,
        );
    }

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
        for pos in start..end {
            let offer = &v.offers[pos];
            let cr = card_rect(s, v, pos);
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

            let icon_r = Rect::new(cr.x + 8.0, cr.y + 16.0, 32.0, 32.0);
            draw_item_badge(out, icon_r, offer.item, offer.color);

            let (side_txt, side_sem) = match offer.side {
                TradeSide::Sell => (tr_key("ui.site.trade.sell"), t.func_logistics),
                TradeSide::Buy => (tr_key("ui.site.trade.buy"), t.func_fluid),
            };
            let dir_r = Rect::new(icon_r.right() + 8.0, cr.y + 7.0, 26.0, 16.0);
            draw_chip(
                out,
                dir_r,
                &side_txt,
                side_sem.fg,
                side_sem.bg,
                side_sem.border,
            );

            let title = match &offer.meta_label {
                Some(meta) => format!("{} ×{} · {meta}", offer.name, offer.count),
                None => format!("{} ×{}", offer.name, offer.count),
            };
            out.styled_text(
                dir_r.right() + 6.0,
                cr.y + 7.0,
                title,
                FONT_CAPTION,
                FontStyle::Semibold,
                Some((cr.right() - dir_r.right() - 48.0).max(40.0)),
                if active {
                    t.text_primary
                } else {
                    t.text_disabled
                },
                Align::Left,
            );
            if offer.predictable {
                draw_chip(
                    out,
                    Rect::new(cr.right() - 42.0, cr.y + 7.0, 36.0, 15.0),
                    &tr_key("ui.site.trade.anchor"),
                    t.func_fluid.fg,
                    t.func_fluid.bg,
                    t.func_fluid.border,
                );
            }

            let stock_txt = tr_args(
                "ui.site.trade.stock",
                &[
                    ("left", &offer.remaining.to_string()),
                    ("limit", &offer.daily_limit.to_string()),
                ],
            );
            let mut coin_txt = match offer.side {
                TradeSide::Sell => {
                    format!("→ +{} {}", offer.coins, tr_key("ui.site.trade.unit"))
                }
                TradeSide::Buy => format!("← -{} {}", offer.coins, tr_key("ui.site.trade.unit")),
            };
            if offer.discount_permille != 0 {
                let pct = offer.discount_permille / 10;
                coin_txt.push_str(&format!(" ({pct:+}%)"));
            }
            out.styled_text(
                icon_r.right() + 8.0,
                cr.y + 26.0,
                stock_txt,
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some((cr.w - 130.0).max(40.0)),
                t.text_secondary,
                Align::Left,
            );
            out.styled_text(
                icon_r.right() + 8.0,
                cr.bottom() - 20.0,
                coin_txt,
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some((cr.w - 130.0).max(40.0)),
                if active {
                    t.func_power.fg
                } else {
                    t.text_disabled
                },
                Align::Left,
            );

            if let Some(qidx) = offer.quick_action_idx {
                let qr = quick_rect(cr);
                let qtxt = if offer.quick_lots > 1 {
                    tr_args(
                        "ui.site.trade.quick_batch",
                        &[("n", &offer.quick_lots.to_string())],
                    )
                } else {
                    tr_key("ui.site.trade.quick")
                };
                draw_action_button(
                    out,
                    qr,
                    &qtxt,
                    ButtonVariant::Primary,
                    qr.contains(s.pointer.0, s.pointer.1),
                    active,
                    s.focus == Some(qidx),
                    bp,
                );
            } else {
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
                    Rect::new(cr.right() - 56.0, cr.bottom() - 23.0, 48.0, 16.0),
                    &st_txt,
                    st_fg,
                    st_bg,
                    st_bd,
                );
            }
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
