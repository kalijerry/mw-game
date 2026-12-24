//! 铭刻附魔「铭刻台」页签：环境共鸣阵仪表盘、主装备槽、重调按钮与 3 路线候选卡。

use mw_items::{ItemRegistry, PlayerInv};

use super::draw_offer::draw_offer_card;
use super::EnchantScreen;
use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::SLOT_SIZE;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_MICRO};
use crate::widgets::{draw_button, slot, ButtonOptions, ButtonState, ButtonVariant};

fn lineage_color(id: &str) -> Color {
    match id {
        "archive" => Color::rgb(0x69addb),
        "crystal" => Color::rgb(0x9a7ad9),
        "hearth" => Color::rgb(0xd9843b),
        "sylvan" => Color::rgb(0x52ad6b),
        "signal" => Color::rgb(0xd4b644),
        "abyssal" => Color::rgb(0xc9546b),
        _ => Color::rgb(0x8893a4),
    }
}

pub(super) struct InscribeRects {
    pub resonance: Rect,
    pub target_slot: Rect,
    pub retune_btn: Rect,
    pub offer_btns: Vec<(Rect, u8)>,
}

impl EnchantScreen {
    pub(super) fn inscribe_rects(&self, work: Rect, compact: bool) -> InscribeRects {
        let gap = 8.0;
        let res_w = if compact { 142.0 } else { 172.0 };
        let mid_w = if compact { 96.0 } else { 114.0 };
        let res = Rect::new(work.x, work.y, res_w, work.h - 20.0);
        let mid_x = res.right() + gap;
        let target_slot = Rect::new(
            mid_x + (mid_w - SLOT_SIZE) * 0.5,
            work.y + 22.0,
            SLOT_SIZE,
            SLOT_SIZE,
        );
        let retune_btn = Rect::new(
            mid_x + 4.0,
            (work.bottom() - 48.0).max(target_slot.bottom() + 26.0),
            mid_w - 8.0,
            24.0,
        );
        let offers_x = mid_x + mid_w + gap;
        let offers_w = (work.right() - offers_x).max(120.0);
        let count = self.view.offers.len().max(1);
        let card_h = ((work.h - 22.0 - (count as f32 - 1.0) * 5.0) / count as f32).max(46.0);
        let offer_btns = self
            .view
            .offers
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let y = work.y + i as f32 * (card_h + 5.0);
                (Rect::new(offers_x, y, offers_w, card_h), o.route_index)
            })
            .collect();
        InscribeRects {
            resonance: res,
            target_slot,
            retune_btn,
            offer_btns,
        }
    }

    /// 绘制铭刻台页签并返回共鸣阵悬停区（用于展示催化方块明细与 `COUNT_CAP` 上限）。
    pub(super) fn draw_inscribe_tab(
        &self,
        reg: &ItemRegistry,
        player: &PlayerInv,
        work: Rect,
        compact: bool,
        out: &mut DrawList,
    ) -> Option<Rect> {
        let tokens = out.look.tokens();
        let rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        let (px, py) = self.pointer;
        let r = self.inscribe_rects(work, compact);

        out.skin("panel_inset", r.resonance, |out| {
            out.fill_rounded(r.resonance, rad, tokens.surface_recessed);
            out.frame_rounded(r.resonance, rad, tokens.border_subtle, 1.0);
        });
        let res = &self.view.resonance;
        let tier_sem = if res.tier >= 3 {
            tokens.func_vault
        } else {
            tokens.accent_primary
        };
        let tb = Rect::new(
            r.resonance.x + 6.0,
            r.resonance.y + 6.0,
            r.resonance.w - 12.0,
            20.0,
        );
        out.fill_rounded(tb, rad, tier_sem.bg);
        out.frame_rounded(tb, rad, tier_sem.fg.with_alpha(160), 1.0);
        out.styled_text(
            tb.x + 6.0,
            tb.y + 4.0,
            crate::i18n::tr_args("ui.enchant.tier_badge", &[("tier", &res.tier.to_string())]),
            FONT_MICRO,
            FontStyle::Semibold,
            Some(tb.w * 0.6),
            tier_sem.fg,
            Align::Left,
        );
        out.styled_text(
            tb.right() - 6.0,
            tb.y + 4.0,
            format!("P={}", res.total_power),
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(tb.w * 0.45),
            tokens.text_primary,
            Align::Right,
        );

        let bar_y0 = tb.bottom() + 6.0;
        let row_h = ((r.resonance.bottom() - bar_y0 - 6.0) / 6.0).clamp(16.0, 24.0);
        for (idx, lin) in res.lineages.iter().take(6).enumerate() {
            let y = bar_y0 + idx as f32 * row_h;
            let pct = lin.permille as f32 / 10.0;
            out.styled_text(
                r.resonance.x + 6.0,
                y,
                &lin.label,
                FONT_MICRO,
                FontStyle::Regular,
                Some(r.resonance.w - 46.0),
                tokens.text_primary,
                Align::Left,
            );
            out.styled_text(
                r.resonance.right() - 6.0,
                y,
                format!("{pct:.0}%"),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(38.0),
                tokens.text_secondary,
                Align::Right,
            );
            let track = Rect::new(r.resonance.x + 6.0, y + 12.0, r.resonance.w - 12.0, 4.0);
            out.fill(track, tokens.surface_base);
            let fw = track.w * (lin.permille as f32 / 1000.0).clamp(0.0, 1.0);
            if fw > 0.5 {
                out.fill(
                    Rect::new(track.x, track.y, fw, track.h),
                    lineage_color(&lin.id),
                );
            }
        }

        Self::section_title(
            out,
            r.target_slot.x - 18.0,
            work.y + 4.0,
            96.0,
            "ui.enchant.target_slot",
        );
        let target_stack = self.view.target_slot.and_then(|s| player.inv.get(s));
        slot(
            out,
            reg,
            r.target_slot,
            target_stack,
            r.target_slot.contains(px, py),
            self.view.target_slot.is_some(),
        );
        let retune_label = crate::i18n::tr_args(
            "ui.enchant.retune",
            &[("xp", &self.view.retune_xp.to_string())],
        );
        draw_button(
            out,
            r.retune_btn,
            &retune_label,
            &ButtonOptions {
                variant: ButtonVariant::Secondary,
                state: ButtonState {
                    hover: r.retune_btn.contains(px, py),
                    enabled: self.view.can_retune,
                    ..ButtonState::default()
                },
                breakpoint: bp,
                ..ButtonOptions::default()
            },
        );

        if self.view.offers.is_empty() {
            let empty_x = r.retune_btn.right() + 14.0;
            out.styled_text(
                empty_x,
                work.y + 24.0,
                crate::i18n::tr("ui.enchant.pick_gear_hint"),
                FONT_CAPTION,
                FontStyle::Regular,
                Some((work.right() - empty_x).max(80.0)),
                tokens.text_secondary,
                Align::Left,
            );
        } else {
            for (card_r, route_idx) in &r.offer_btns {
                if let Some(offer) = self
                    .view
                    .offers
                    .iter()
                    .find(|o| o.route_index == *route_idx)
                {
                    draw_offer_card(out, *card_r, rad, offer, card_r.contains(px, py));
                }
            }
        }
        Some(r.resonance)
    }
}
