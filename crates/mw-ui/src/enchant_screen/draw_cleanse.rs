//! 铭刻附魔「祛魔解刻台」页签布局与绘制（净洗返还 / 净化禁忌刻痕 / 抽印成卷）。

use mw_items::{ItemRegistry, PlayerInv};

use super::EnchantScreen;
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::SLOT_SIZE;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_MICRO};
use crate::widgets::{draw_button, slot, ButtonOptions, ButtonState, ButtonVariant};

pub(super) struct CleanseRects {
    pub target_slot: Rect,
    pub entry_rows: Vec<(Rect, String)>,
    pub cleanse_btn: Rect,
    pub extract_btn: Rect,
}

impl EnchantScreen {
    pub(super) fn cleanse_rects(&self, work: Rect) -> CleanseRects {
        let left_w = 110.0;
        let target_slot = Rect::new(
            work.x + (left_w - SLOT_SIZE) * 0.5,
            work.y + 24.0,
            SLOT_SIZE,
            SLOT_SIZE,
        );
        let list_x = work.x + left_w + 10.0;
        let list_w = (work.right() - list_x).max(140.0);
        let entry_rows = self
            .view
            .cleanse_entries
            .iter()
            .take(5)
            .enumerate()
            .map(|(i, e)| {
                (
                    Rect::new(list_x, work.y + 18.0 + i as f32 * 26.0, list_w, 24.0),
                    e.affix.id.clone(),
                )
            })
            .collect();
        let btn_y = work.bottom() - 48.0;
        let btn_w = ((list_w - 8.0) * 0.5).max(76.0);
        let cleanse_btn = Rect::new(list_x, btn_y, btn_w, 26.0);
        let extract_btn = Rect::new(list_x + btn_w + 8.0, btn_y, btn_w, 26.0);
        CleanseRects {
            target_slot,
            entry_rows,
            cleanse_btn,
            extract_btn,
        }
    }

    pub(super) fn draw_cleanse_tab(
        &self,
        reg: &ItemRegistry,
        player: &PlayerInv,
        work: Rect,
        _compact: bool,
        out: &mut DrawList,
    ) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let rad = if classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        let (px, py) = self.pointer;
        let r = self.cleanse_rects(work);

        Self::section_title(
            out,
            work.x + 4.0,
            work.y + 4.0,
            102.0,
            "ui.enchant.target_slot",
        );
        let stack = self.view.target_slot.and_then(|s| player.inv.get(s));
        slot(
            out,
            reg,
            r.target_slot,
            stack,
            r.target_slot.contains(px, py),
            self.view.target_slot.is_some(),
        );
        out.styled_text(
            work.x + 55.0,
            r.target_slot.bottom() + 8.0,
            crate::i18n::tr_args(
                "ui.enchant.imprints",
                &[
                    ("used", &self.view.target_imprints.to_string()),
                    ("max", &self.view.max_imprints.to_string()),
                ],
            ),
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(104.0),
            tokens.text_secondary,
            Align::Center,
        );

        Self::section_title(
            out,
            r.cleanse_btn.x,
            work.y + 2.0,
            180.0,
            "ui.enchant.cleanse.list",
        );
        for (row_r, id) in &r.entry_rows {
            let Some(e) = self.view.cleanse_entries.iter().find(|c| c.affix.id == *id) else {
                continue;
            };
            let sel = self.view.selected_affix.as_deref() == Some(id.as_str());
            let bg = if e.affix.is_curse {
                tokens
                    .func_danger
                    .bg
                    .with_alpha(if sel { 210 } else { 120 })
            } else if sel {
                tokens.accent_primary.bg
            } else {
                tokens.surface_recessed
            };
            out.skin("panel_inset", *row_r, |out| {
                out.fill_rounded(*row_r, rad, bg);
                out.frame_rounded(
                    *row_r,
                    rad,
                    if e.affix.is_curse {
                        tokens.func_danger.fg
                    } else if sel {
                        tokens.accent_primary.fg
                    } else {
                        tokens.border_subtle
                    },
                    1.0,
                );
            });
            out.styled_text(
                row_r.x + 8.0,
                row_r.y + 5.0,
                format!(
                    "{} {}",
                    e.affix.name,
                    crate::tips::roman_level(e.affix.level)
                ),
                FONT_CAPTION,
                if sel {
                    FontStyle::Semibold
                } else {
                    FontStyle::Regular
                },
                Some(row_r.w * 0.55),
                if e.affix.is_curse {
                    tokens.func_danger.fg
                } else {
                    tokens.text_primary
                },
                Align::Left,
            );
            let meta = if e.affix.is_curse {
                format!("-{} XP", e.cleanse_xp_cost)
            } else {
                format!("+{} XP", e.cleanse_xp_refund)
            };
            out.styled_text(
                row_r.right() - 8.0,
                row_r.y + 5.0,
                meta,
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(row_r.w * 0.4),
                if e.affix.is_curse {
                    tokens.func_danger.fg
                } else {
                    tokens.func_logistics.fg
                },
                Align::Right,
            );
        }

        let sel_entry = self
            .view
            .selected_affix
            .as_deref()
            .and_then(|id| self.view.cleanse_entries.iter().find(|e| e.affix.id == id));
        let cleanse_label = match sel_entry {
            Some(e) if e.affix.is_curse => crate::i18n::tr_args(
                "ui.enchant.cleanse.purify",
                &[("xp", &e.cleanse_xp_cost.to_string())],
            ),
            Some(e) => crate::i18n::tr_args(
                "ui.enchant.cleanse.refund",
                &[("xp", &e.cleanse_xp_refund.to_string())],
            ),
            None => crate::i18n::tr("ui.enchant.cleanse.btn"),
        };
        let extract_label = match sel_entry {
            Some(e) => crate::i18n::tr_args(
                "ui.enchant.extract.cost",
                &[("xp", &e.extract_xp_cost.to_string())],
            ),
            None => crate::i18n::tr("ui.enchant.extract.btn"),
        };
        draw_button(
            out,
            r.cleanse_btn,
            &cleanse_label,
            &ButtonOptions {
                variant: ButtonVariant::Primary,
                state: ButtonState {
                    hover: r.cleanse_btn.contains(px, py),
                    enabled: sel_entry.is_some_and(|e| e.can_cleanse),
                    ..ButtonState::default()
                },
                breakpoint: bp,
                ..ButtonOptions::default()
            },
        );
        draw_button(
            out,
            r.extract_btn,
            &extract_label,
            &ButtonOptions {
                variant: ButtonVariant::Secondary,
                state: ButtonState {
                    hover: r.extract_btn.contains(px, py),
                    enabled: sel_entry.is_some_and(|e| e.can_extract),
                    ..ButtonState::default()
                },
                breakpoint: bp,
                ..ButtonOptions::default()
            },
        );
    }
}
