//! 铭刻台单条候选路线卡片绘制（含词条共鸣标签与双刃禁忌刻痕警示徽章）。

use super::OfferCardView;
use crate::draw::{Align, Corners, DrawList, FontStyle, IconKind, Rect};
use crate::tokens::{FONT_CAPTION, FONT_MICRO};

pub(super) fn draw_offer_card(
    out: &mut DrawList,
    card_r: Rect,
    rad: Corners,
    offer: &OfferCardView,
    hover: bool,
) {
    let tokens = out.look.tokens();
    let border = if offer.has_curse {
        tokens.func_danger.fg
    } else if hover && offer.affordable {
        tokens.accent_primary.fg
    } else {
        tokens.border_default
    };
    let bg = if offer.has_curse {
        tokens.func_danger.bg.with_alpha(95)
    } else if hover && offer.affordable {
        tokens.surface_elevated
    } else {
        tokens.surface_recessed
    };
    out.skin("panel_inset", card_r, |out| {
        out.fill_rounded(card_r, rad, bg);
        out.frame_rounded(card_r, rad, border, if hover { 1.5 } else { 1.0 });
    });
    let title_c = if offer.has_curse {
        tokens.func_danger.fg
    } else {
        tokens.text_primary
    };
    out.styled_text(
        card_r.x + 8.0,
        card_r.y + 5.0,
        &offer.title,
        FONT_CAPTION,
        FontStyle::Semibold,
        Some(card_r.w * 0.55),
        title_c,
        Align::Left,
    );
    let cost = format!(
        "{} XP · {}×{}",
        offer.xp_cost, offer.catalyst_name, offer.catalyst_count
    );
    let cost_c = if offer.affordable {
        tokens.accent_primary.fg
    } else {
        tokens.func_danger.fg
    };
    out.styled_text(
        card_r.right() - 8.0,
        card_r.y + 5.0,
        cost,
        FONT_MICRO,
        FontStyle::MonoNumeric,
        Some(card_r.w * 0.52),
        cost_c,
        Align::Right,
    );
    let summary: String = offer
        .affixes
        .iter()
        .map(|a| {
            let base = if a.is_curse {
                format!("[!] {}", a.name)
            } else {
                format!("{} {}", a.name, crate::tips::roman_level(a.level))
            };
            if a.synergy_tags.is_empty() {
                base
            } else {
                format!("{base} ({})", a.synergy_tags.join("/"))
            }
        })
        .collect::<Vec<_>>()
        .join(" · ");
    out.styled_text(
        card_r.x + 8.0,
        card_r.y + 21.0,
        summary,
        FONT_MICRO,
        FontStyle::Regular,
        Some(card_r.w - 16.0),
        tokens.text_primary,
        Align::Left,
    );
    if let Some(warn) = &offer.curse_warning {
        out.icon(
            Rect::new(card_r.x + 8.0, card_r.bottom() - 16.0, 10.0, 10.0),
            IconKind::Warn,
            tokens.func_danger.fg,
        );
        out.styled_text(
            card_r.x + 21.0,
            card_r.bottom() - 16.5,
            warn,
            FONT_MICRO,
            FontStyle::Semibold,
            Some(card_r.w - 28.0),
            tokens.func_danger.fg,
            Align::Left,
        );
    } else if let Some(reason) = &offer.locked_reason {
        out.styled_text(
            card_r.x + 8.0,
            card_r.bottom() - 16.0,
            reason,
            FONT_MICRO,
            FontStyle::Regular,
            Some(card_r.w - 16.0),
            tokens.text_secondary,
            Align::Left,
        );
    }
}
