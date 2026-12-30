//! 铭刻附魔「重铸融合台」页签布局与绘制（拓印成卷 / 同级升阶 / 跨装备转移）。

use mw_items::{ItemRegistry, PlayerInv};

use super::{EnchantScreen, ReforgeMode};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::SLOT_SIZE;
use crate::tokens::{Breakpoint, Radius, FONT_MICRO};
use crate::widgets::{
    draw_button, draw_segmented, slot, ButtonOptions, ButtonState, ButtonVariant, SegmentedState,
};

pub(super) struct ReforgeRects {
    pub mode_bar: Rect,
    pub primary_slot: Rect,
    pub secondary_slot: Rect,
    pub affix_pills: Vec<(Rect, String)>,
    pub apply_btn: Rect,
}

impl EnchantScreen {
    pub(super) fn reforge_rects(&self, work: Rect) -> ReforgeRects {
        let mode_bar = Rect::new(work.x, work.y, work.w.min(390.0), 24.0);
        let top = mode_bar.bottom() + 8.0;
        let left_w = (work.w * 0.44).clamp(140.0, 260.0);
        let primary_slot = Rect::new(work.x + 12.0, top + 16.0, SLOT_SIZE, SLOT_SIZE);
        let secondary_slot = Rect::new(
            work.x + left_w - SLOT_SIZE - 12.0,
            top + 16.0,
            SLOT_SIZE,
            SLOT_SIZE,
        );
        let list_y = primary_slot.bottom() + 18.0;
        let source_affixes = match self.view.reforge_mode {
            ReforgeMode::Imprint | ReforgeMode::Pool => &self.view.target_affixes,
            ReforgeMode::Upgrade | ReforgeMode::Transfer => &self.view.secondary_affixes,
        };
        let affix_pills = source_affixes
            .iter()
            .take(5)
            .enumerate()
            .map(|(i, a)| {
                (
                    Rect::new(work.x, list_y + i as f32 * 22.0, left_w, 20.0),
                    a.id.clone(),
                )
            })
            .collect();
        let right_x = work.x + left_w + 10.0;
        let right_w = (work.right() - right_x).max(120.0);
        let apply_btn = Rect::new(right_x + 8.0, work.bottom() - 48.0, right_w - 16.0, 26.0);
        ReforgeRects {
            mode_bar,
            primary_slot,
            secondary_slot,
            affix_pills,
            apply_btn,
        }
    }

    pub(super) fn draw_reforge_tab(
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
        let r = self.reforge_rects(work);

        let labels: Vec<String> = ReforgeMode::ALL
            .iter()
            .map(|m| crate::i18n::tr(m.label_key()))
            .collect();
        let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let seg_state = SegmentedState::new(self.view.reforge_mode.index());
        draw_segmented(out, r.mode_bar, &label_refs, &seg_state, false);
        if self.view.reforge_mode == ReforgeMode::Pool {
            self.draw_reforge_pool_tab(reg, player, work, &r, out);
            return;
        }

        let p_stack = self.view.target_slot.and_then(|s| player.inv.get(s));
        let s_stack = self.view.secondary_slot.and_then(|s| player.inv.get(s));
        Self::section_title(
            out,
            r.primary_slot.x,
            r.primary_slot.y - 14.0,
            90.0,
            "ui.enchant.slot.primary",
        );
        slot(
            out,
            reg,
            r.primary_slot,
            p_stack,
            r.primary_slot.contains(px, py),
            self.view.target_slot.is_some(),
        );
        if self.view.reforge_mode != ReforgeMode::Imprint {
            Self::section_title(
                out,
                r.secondary_slot.x - 16.0,
                r.secondary_slot.y - 14.0,
                96.0,
                "ui.enchant.slot.secondary",
            );
            slot(
                out,
                reg,
                r.secondary_slot,
                s_stack,
                r.secondary_slot.contains(px, py),
                self.view.secondary_slot.is_some(),
            );
        }

        let source_affixes = match self.view.reforge_mode {
            ReforgeMode::Imprint | ReforgeMode::Pool => &self.view.target_affixes,
            ReforgeMode::Upgrade | ReforgeMode::Transfer => &self.view.secondary_affixes,
        };
        for (pill, id) in &r.affix_pills {
            let Some(a) = source_affixes.iter().find(|e| e.id == *id) else {
                continue;
            };
            let sel = self.view.selected_affix.as_deref() == Some(id.as_str());
            out.fill_rounded(
                *pill,
                rad,
                if sel {
                    tokens.accent_primary.bg
                } else {
                    tokens.surface_recessed
                },
            );
            out.frame_rounded(
                *pill,
                rad,
                if sel {
                    tokens.accent_primary.fg
                } else {
                    tokens.border_subtle
                },
                1.0,
            );
            out.styled_text(
                pill.x + 6.0,
                pill.y + 4.0,
                format!("{} {}", a.name, crate::tips::roman_level(a.level)),
                FONT_MICRO,
                if sel {
                    FontStyle::Semibold
                } else {
                    FontStyle::Regular
                },
                Some(pill.w - 12.0),
                if a.is_curse {
                    tokens.func_danger.fg
                } else {
                    tokens.text_primary
                },
                Align::Left,
            );
        }

        let preview_r = Rect::new(
            r.apply_btn.x - 8.0,
            r.mode_bar.bottom() + 8.0,
            r.apply_btn.w + 16.0,
            (r.apply_btn.y - r.mode_bar.bottom() - 14.0).max(60.0),
        );
        out.skin("panel_inset", preview_r, |out| {
            out.fill_rounded(preview_r, rad, tokens.surface_recessed);
            out.frame_rounded(preview_r, rad, tokens.border_subtle, 1.0);
        });
        if let Some(prev) = &self.view.reforge_preview {
            out.styled_text(
                preview_r.x + 8.0,
                preview_r.y + 6.0,
                format!("{} XP · {}", prev.xp_cost, prev.extra_cost),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(preview_r.w - 16.0),
                tokens.accent_primary.fg,
                Align::Left,
            );
            for (i, a) in prev.result_affixes.iter().take(4).enumerate() {
                out.styled_text(
                    preview_r.x + 8.0,
                    preview_r.y + 24.0 + i as f32 * 16.0,
                    format!("{} {}", a.name, crate::tips::roman_level(a.level)),
                    FONT_MICRO,
                    FontStyle::Regular,
                    Some(preview_r.w - 16.0),
                    if a.is_curse {
                        tokens.func_danger.fg
                    } else {
                        tokens.text_primary
                    },
                    Align::Left,
                );
            }
            if let Some(reason) = &prev.reject_reason {
                out.styled_text(
                    preview_r.x + 8.0,
                    preview_r.bottom() - 18.0,
                    reason,
                    FONT_MICRO,
                    FontStyle::Regular,
                    Some(preview_r.w - 16.0),
                    tokens.func_danger.fg,
                    Align::Left,
                );
            }
        }
        let can_apply = self
            .view
            .reforge_preview
            .as_ref()
            .is_some_and(|p| p.can_apply);
        draw_button(
            out,
            r.apply_btn,
            &crate::i18n::tr("ui.enchant.reforge.apply"),
            &ButtonOptions {
                variant: ButtonVariant::Primary,
                state: ButtonState {
                    hover: r.apply_btn.contains(px, py),
                    enabled: can_apply,
                    ..ButtonState::default()
                },
                breakpoint: bp,
                ..ButtonOptions::default()
            },
        );
    }
}
