//! 左侧收藏栏行绘制：配方组头（模式图标、倍数按钮、三态徽章）与收藏条目行。

use mw_items::{BookmarkEntry, GroupMode, Inventory, RecipeGroup};

use super::badge::{badge_style, entry_badge, group_badge, group_display_name};
use super::craft_btn::draw_chain_btn;
use super::draw::{small_btn, truncate};
use super::layout::{EntryLayout, GroupLayout, RailHit};
use super::{BookmarkRail, CraftabilityBadge};
use crate::draw::{Align, Color, DrawList, Rect};
use crate::theme::*;
use crate::ui::Data;
use crate::widgets::draw_focus_ring;

impl BookmarkRail {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_group_header(
        &self,
        gl: &GroupLayout,
        g: &RecipeGroup,
        data: &Data,
        inv: &Inventory,
        active: bool,
        drag_on: bool,
        out: &mut DrawList,
    ) {
        let over = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let hdr = gl.header;
        let bg = if over(hdr) || (drag_on && over(gl.strip)) {
            SLOT_HOVER
        } else {
            PANEL_LIGHT
        };
        out.fill(hdr, bg);
        if active || (drag_on && (over(hdr) || over(gl.strip))) {
            out.frame(hdr, ACCENT, 1.0);
        }
        let fold = if g.collapsed { "▶" } else { "▼" };
        let prefix = if g.mode == GroupMode::ChainMode {
            format!("{fold}⛓")
        } else {
            fold.to_owned()
        };
        let left_lim = gl
            .dec_btn
            .or(gl.count_rect)
            .or(gl.chain_btn)
            .or(gl.pin_btn)
            .map_or(gl.mode_btn.x, |r| r.x)
            - 4.0;
        let badge = group_badge(g, data, inv);
        let badge_w = if badge.is_some() { 26.0 } else { 0.0 };
        let name_w = (left_lim - hdr.x - 4.0 - badge_w).max(0.0);
        let label = format!("{prefix} {}", group_display_name(g));
        out.text(
            hdr.x + 3.0,
            hdr.y + 6.0,
            truncate(&label, name_w),
            TEXT_SIZE - 1.0,
            TEXT,
            Align::Left,
        );
        if let Some(b) = badge {
            let (txt, color) = badge_style(b);
            out.text(
                left_lim,
                hdr.y + 6.0,
                txt,
                TEXT_SIZE - 2.0,
                color,
                Align::Right,
            );
        }
        if let Some(dec) = gl.dec_btn {
            small_btn(out, dec, "-", over(dec), false);
        }
        if let Some(cnt) = gl.count_rect {
            let c = if over(cnt) { ACCENT } else { TEXT_DIM };
            out.text(
                cnt.x + cnt.w * 0.5,
                cnt.y + 2.0,
                format!("x{}", g.batch_multiplier),
                TEXT_SIZE - 2.0,
                c,
                Align::Center,
            );
        }
        if let Some(inc) = gl.inc_btn {
            small_btn(out, inc, "+", over(inc), false);
        }
        if let Some(chain) = gl.chain_btn {
            let ready = matches!(
                badge,
                Some(CraftabilityBadge::Craftable | CraftabilityBadge::ChainCraftable)
            );
            draw_chain_btn(out, chain, over(chain), ready);
            if self.focused_hit.as_ref() == Some(&RailHit::GroupChainCraft(gl.group_id.clone())) {
                draw_focus_ring(out, chain);
            }
        }
        if let Some(pin) = gl.pin_btn {
            let sym = if g.pinned_hud { "◉" } else { "○" };
            small_btn(out, pin, sym, over(pin), g.pinned_hud);
            if self.focused_hit.as_ref() == Some(&RailHit::GroupPinHud(gl.group_id.clone())) {
                draw_focus_ring(out, pin);
            }
        }
        let sym = if g.mode == GroupMode::ChainMode {
            "⛓"
        } else {
            "≡"
        };
        small_btn(
            out,
            gl.mode_btn,
            sym,
            over(gl.mode_btn),
            g.mode == GroupMode::ChainMode,
        );
        if self.focused_hit.as_ref() == Some(&RailHit::GroupMode(gl.group_id.clone())) {
            draw_focus_ring(out, gl.mode_btn);
        }
        small_btn(out, gl.export_btn, "⤴", over(gl.export_btn), false);
        if self.focused_hit.as_ref() == Some(&RailHit::GroupExport(gl.group_id.clone())) {
            draw_focus_ring(out, gl.export_btn);
        }
        small_btn(out, gl.del_btn, "×", over(gl.del_btn), false);
        if self.focused_hit.as_ref() == Some(&RailHit::GroupDelete(gl.group_id.clone())) {
            draw_focus_ring(out, gl.del_btn);
        }
        if self.focused_hit.as_ref() == Some(&RailHit::GroupToggle(gl.group_id.clone())) {
            draw_focus_ring(out, hdr);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_entry(
        &self,
        gl: &GroupLayout,
        el: &EntryLayout,
        g: &RecipeGroup,
        entry: &BookmarkEntry,
        data: &Data,
        inv: &Inventory,
        wide: bool,
        drag_on: bool,
        out: &mut DrawList,
    ) {
        let over = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let selected = self
            .selected
            .as_ref()
            .is_some_and(|(gid, i)| gid == &gl.group_id && *i == el.entry_idx);
        out.fill(el.row, if over(el.row) { SLOT_HOVER } else { SLOT });
        out.frame(el.row, if selected { ACCENT } else { PANEL_EDGE }, 1.0);
        if self.focused_hit.as_ref() == Some(&RailHit::EntryRow(gl.group_id.clone(), el.entry_idx))
        {
            draw_focus_ring(out, el.row);
        }
        if drag_on && over(el.row) {
            out.fill(Rect::new(el.row.x, el.row.y, el.row.w, 2.0), ACCENT);
        }
        let badge_x = el.craft_btn.map_or(el.dec_btn.x, |r| r.x);
        if let Some(id) = data.items.id(entry.item_key()) {
            out.item(el.icon, id, Color::rgb(data.items.get(id).color));
            if wide {
                let name = crate::i18n::item_def_name(data.items.get(id));
                let tag = if matches!(entry, BookmarkEntry::SavedRecipe { .. }) {
                    "*"
                } else {
                    ""
                };
                let max_w = (badge_x - el.icon.right() - 28.0).max(0.0);
                out.text(
                    el.icon.right() + 4.0,
                    el.row.y + 8.0,
                    truncate(&format!("{tag}{name}"), max_w),
                    TEXT_SIZE - 1.0,
                    TEXT,
                    Align::Left,
                );
            }
        }
        let b = entry_badge(entry, data, inv, g.batch_multiplier);
        if let Some(b) = b {
            let (txt, color) = badge_style(b);
            out.text(
                badge_x - 3.0,
                el.row.y + 8.0,
                txt,
                TEXT_SIZE - 2.0,
                color,
                Align::Right,
            );
        }
        if let Some(cb) = el.craft_btn {
            let ready = matches!(
                b,
                Some(CraftabilityBadge::Craftable | CraftabilityBadge::ChainCraftable)
            );
            draw_chain_btn(out, cb, over(cb), ready);
        }
        let target = match entry {
            BookmarkEntry::PinnedItem { target_count, .. }
            | BookmarkEntry::SavedRecipe { target_count, .. } => *target_count,
        };
        small_btn(out, el.dec_btn, "-", over(el.dec_btn), false);
        let c = if over(el.count_rect) { ACCENT } else { TEXT };
        out.text(
            el.count_rect.x + el.count_rect.w * 0.5,
            el.count_rect.y + 2.0,
            target.to_string(),
            TEXT_SIZE - 2.0,
            c,
            Align::Center,
        );
        small_btn(out, el.inc_btn, "+", over(el.inc_btn), false);
    }
}
