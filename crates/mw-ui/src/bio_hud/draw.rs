//! 农牧生态进度只读折叠小卡绘制逻辑。

use super::{BioHudView, BIO_HYBRID_TRAIT_SUM_MIN, BIO_MILESTONE_COUNT, BIO_MIN_FEAST_DISHES};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::pixel::{raised, RAISED};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Elevation, Radius, FONT_CAPTION, FONT_H2, FONT_MICRO};

/// 在 `origin` 为左上角、`max_w` 为最大宽度的区域绘制农牧生态进度小卡（零发声）。
///
/// 未激活或宽度不足时返回 `None`；折叠态仅绘制紧凑标题栏。
pub fn draw_bio_card(
    out: &mut DrawList,
    origin: (f32, f32),
    max_w: f32,
    view: &BioHudView,
) -> Option<Rect> {
    if !view.active || max_w < 120.0 {
        return None;
    }
    let w = max_w.clamp(160.0, 260.0);
    let warn_supply = view.greenhouse_supply_blocked();
    let header_h = 24.0;
    let row_h = 16.0;
    let footer_h = if warn_supply { 34.0 } else { 18.0 };
    let h = if view.collapsed {
        header_h + PAD
    } else {
        PAD + header_h + 6.0 + (BIO_MILESTONE_COUNT as f32) * row_h + 4.0 + footer_h + PAD * 0.5
    };
    let rect = Rect::new(origin.0, origin.1, w, h);
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let rad = if classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    if !classic {
        if let Some(sh) = Elevation::E1.shadow(rad) {
            out.shadow(rect, sh);
        }
    }
    let title = crate::i18n::tr("ui.bio.hud_title");
    out.skin("panel_hud", rect, |out| {
        if classic {
            raised(out, rect, RAISED);
        } else {
            out.fill_rounded(rect, rad, tokens.surface_base);
            out.frame_rounded(rect, rad, tokens.border_default, 1.0);
        }
    });
    let progress_badge = format!("{}/{}", view.completed_count(), BIO_MILESTONE_COUNT);
    crate::draw::hint_progress(out, "bio_hud_card", rect, &title, &progress_badge);

    let inner = rect.inset(PAD * 0.75);
    out.with_clip(inner, |out| {
        let mut y = inner.y;
        out.styled_text(
            inner.x,
            y,
            title,
            FONT_H2 - 4.0,
            FontStyle::Semibold,
            Some((inner.w - 48.0).max(40.0)),
            tokens.text_primary,
            Align::Left,
        );
        out.styled_text(
            inner.right(),
            y + 1.0,
            progress_badge,
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(44.0),
            if view.all_met() {
                tokens.func_logistics.fg
            } else {
                tokens.accent_primary.fg
            },
            Align::Right,
        );
        if view.collapsed {
            return;
        }
        y += header_h;
        out.fill(Rect::new(inner.x, y, inner.w, 1.0), tokens.border_subtle);
        y += 5.0;

        let rows = [
            (
                "ui.bio.ms.hybrid",
                format!("{}/{}", view.best_trait_sum, BIO_HYBRID_TRAIT_SUM_MIN),
                view.milestones_latched[0],
            ),
            (
                "ui.bio.ms.greenhouse",
                format!(
                    "T{} · {}",
                    view.greenhouse_tier, view.active_greenhouse_slots
                ),
                view.milestones_latched[1],
            ),
            (
                "ui.bio.ms.bees",
                format!("{}/1", view.functional_bee_count),
                view.milestones_latched[2],
            ),
            (
                "ui.bio.ms.bank",
                format!(
                    "{}/{}",
                    view.bank_key_loci_covered, view.bank_key_loci_total
                ),
                view.milestones_latched[3],
            ),
            (
                "ui.bio.ms.feast",
                format!(
                    "{}/{} · {}",
                    view.distinct_dishes_cooked,
                    BIO_MIN_FEAST_DISHES,
                    view.distinct_later_dishes_cooked
                ),
                view.milestones_latched[4],
            ),
        ];

        for (key, value, done) in rows {
            let icon = if done {
                IconKind::Check
            } else {
                IconKind::Info
            };
            let fg = if done {
                tokens.func_logistics.fg
            } else {
                tokens.text_secondary
            };
            out.icon(Rect::new(inner.x, y + 1.0, 11.0, 11.0), icon, fg);
            out.styled_text(
                inner.x + 15.0,
                y,
                crate::i18n::tr(key),
                FONT_CAPTION,
                FontStyle::Regular,
                Some((inner.w - 72.0).max(40.0)),
                if done {
                    tokens.text_primary
                } else {
                    tokens.text_secondary
                },
                Align::Left,
            );
            out.styled_text(
                inner.right(),
                y,
                value,
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(56.0),
                fg,
                Align::Right,
            );
            y += row_h;
        }

        y += 3.0;
        let variety_text = crate::i18n::tr_args(
            "ui.bio.variety_badge",
            &[("tier", &view.variety_tier.to_string())],
        );
        let balance_key = if view.nutrients_balanced {
            "ui.bio.nutrients_balanced"
        } else {
            "ui.bio.nutrients_unbalanced"
        };
        out.styled_text(
            inner.x,
            y,
            variety_text,
            FONT_MICRO,
            FontStyle::Semibold,
            Some(inner.w * 0.55),
            tokens.text_primary,
            Align::Left,
        );
        out.styled_text(
            inner.right(),
            y,
            crate::i18n::tr(balance_key),
            FONT_MICRO,
            FontStyle::Regular,
            Some(inner.w * 0.45),
            if view.nutrients_balanced {
                tokens.func_logistics.fg
            } else {
                tokens.text_secondary
            },
            Align::Right,
        );
        if warn_supply {
            y += 15.0;
            out.icon(
                Rect::new(inner.x, y + 1.0, 10.0, 10.0),
                IconKind::Warn,
                tokens.func_danger.fg,
            );
            out.styled_text(
                inner.x + 13.0,
                y,
                crate::i18n::tr("ui.bio.supply_blocked"),
                FONT_MICRO,
                FontStyle::Semibold,
                Some((inner.w - 13.0).max(40.0)),
                tokens.func_danger.fg,
                Align::Left,
            );
        }
    });
    Some(rect)
}
