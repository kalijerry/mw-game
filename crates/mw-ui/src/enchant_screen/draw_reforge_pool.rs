//! 重铸融合台「词条重铸」子模式绘制：左侧目标装备槽与锁定词条列表（右侧池见 `draw_reforge_pool_panel`）。

use mw_items::{ItemRegistry, PlayerInv};

use super::draw_reforge::ReforgeRects;
use super::draw_reforge_pool_panel::draw_pool_panel;
use super::EnchantScreen;
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::i18n::{tr, tr_args};
use crate::skin::Look;
use crate::tips::roman_level;
use crate::tokens::{Radius, FONT_MICRO};
use crate::widgets::slot;

impl EnchantScreen {
    /// 绘制词条重铸候选池、概率区间、已锁定项与保底概率。
    pub(super) fn draw_reforge_pool_tab(
        &self,
        reg: &ItemRegistry,
        player: &PlayerInv,
        work: Rect,
        r: &ReforgeRects,
        out: &mut DrawList,
    ) {
        let tokens = out.look.tokens();
        let rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let (px, py) = self.pointer;
        let max_locks = self
            .view
            .reforge_pool_preview
            .as_ref()
            .map_or(3, |p| p.max_locks);

        let p_stack = self.view.target_slot.and_then(|s| player.inv.get(s));
        Self::section_title(
            out,
            r.primary_slot.x,
            r.primary_slot.y - 14.0,
            110.0,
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

        let used_str = self.view.locked_affixes.len().to_string();
        let max_str = max_locks.to_string();
        out.styled_text(
            work.x,
            r.primary_slot.bottom() + 4.0,
            tr_args(
                "ui.enchant.reforge.locks",
                &[("used", &used_str), ("max", &max_str)],
            ),
            FONT_MICRO,
            FontStyle::Semibold,
            Some(r.apply_btn.x - 16.0 - work.x),
            tokens.text_secondary,
            Align::Left,
        );

        let locked_badge = tr("ui.enchant.reforge.locked_badge");
        for (pill, id) in &r.affix_pills {
            let Some(a) = self.view.target_affixes.iter().find(|e| e.id == *id) else {
                continue;
            };
            let locked = self.view.locked_affixes.iter().any(|l| l == id);
            out.fill_rounded(
                *pill,
                rad,
                if locked {
                    tokens.accent_primary.bg
                } else {
                    tokens.surface_recessed
                },
            );
            out.frame_rounded(
                *pill,
                rad,
                if locked {
                    tokens.accent_primary.fg
                } else {
                    tokens.border_subtle
                },
                1.0,
            );
            let name_w = if locked { pill.w - 48.0 } else { pill.w - 12.0 };
            out.styled_text(
                pill.x + 6.0,
                pill.y + 4.0,
                format!("{} {}", a.name, roman_level(a.level)),
                FONT_MICRO,
                if locked {
                    FontStyle::Semibold
                } else {
                    FontStyle::Regular
                },
                Some(name_w.max(24.0)),
                if a.is_curse {
                    tokens.func_danger.fg
                } else {
                    tokens.text_primary
                },
                Align::Left,
            );
            if locked {
                out.styled_text(
                    pill.right() - 40.0,
                    pill.y + 4.0,
                    &locked_badge,
                    FONT_MICRO,
                    FontStyle::Semibold,
                    Some(34.0),
                    tokens.accent_primary.fg,
                    Align::Right,
                );
            }
        }

        let preview_r = Rect::new(
            r.apply_btn.x - 8.0,
            r.mode_bar.bottom() + 8.0,
            r.apply_btn.w + 16.0,
            (work.bottom() - r.mode_bar.bottom() - 16.0).max(80.0),
        );
        out.skin("panel_inset", preview_r, |out| {
            out.fill_rounded(preview_r, rad, tokens.surface_recessed);
            out.frame_rounded(preview_r, rad, tokens.border_subtle, 1.0);
        });

        match &self.view.reforge_pool_preview {
            Some(prev) => draw_pool_panel(out, preview_r, rad, prev),
            None => out.styled_text(
                preview_r.x + 8.0,
                preview_r.y + 10.0,
                tr("ui.enchant.reforge.pool_empty"),
                FONT_MICRO,
                FontStyle::Regular,
                Some((preview_r.w - 16.0).max(40.0)),
                tokens.text_secondary,
                Align::Left,
            ),
        }
    }
}
