//! 创造物品栏的绘制：外置带图标分类标签栏、标准模糊搜索框、统一滚动条、警示垃圾格与富文本提示卡。

use mw_items::{Category, ItemRegistry, ItemStack, PlayerInv};

use super::{CreativeScreen, COLS, ROWS};
use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::measure::FallbackMeasure;
use crate::skin::Look;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION};
use crate::widgets::{
    count_label, draw_focus_ring, durability_bar, panel_with_skin, scrollbar, search_field, slot,
    tab_styled, TabLayout,
};
use crate::Data;

fn tab_icon(key: &str, cat: Option<Category>, is_bag: bool) -> IconKind {
    if is_bag {
        return IconKind::Vault;
    }
    match cat {
        None if key.contains("all") => IconKind::Menu,
        Some(Category::Block) => IconKind::Vault,
        Some(Category::Tool) => IconKind::Gear,
        Some(Category::Device) => IconKind::Process,
        Some(Category::Material) => IconKind::Logistics,
        _ => IconKind::Star,
    }
}

impl CreativeScreen {
    /// 绘制创造物品栏或背包页与顶部外置分类标签栏（零发声）。
    pub fn draw(&self, data: &Data, player: &PlayerInv, out: &mut DrawList) {
        let reg = data.items;
        let r = self.panel_of(data, player);
        if self.tab == self.bag() {
            self.inner.draw(data, player, out);
        } else {
            self.draw_creative(reg, player, r, out);
        }
        let tokens = out.look.tokens();
        let bag = self.bag();
        for (i, t) in self.tab_rects(r).into_iter().enumerate() {
            let active = i == self.tab;
            let hover = t.contains(self.pointer.0, self.pointer.1);
            let label = crate::i18n::tr(&self.tabs[i].0);
            tab_styled(out, t, "", TabLayout::Horizontal, active, hover, false);
            if hover && !active {
                out.frame(t, tokens.accent_primary.fg.with_alpha(180), 1.0);
            }
            let fg = if active || hover {
                tokens.text_primary
            } else {
                tokens.text_secondary
            };
            let icon = tab_icon(&self.tabs[i].0, self.tabs[i].1, i == bag);
            let icon_s = 12.0;
            // 名字比图标右边的空位长时不画图标，整格留给字，免得截断。
            let show_icon =
                t.w >= 52.0 && crate::widgets::text_width_at(&label, FONT_CAPTION) <= t.w - 25.0;
            if show_icon {
                out.icon(
                    Rect::new(t.x + 6.0, t.y + (t.h - icon_s) * 0.5, icon_s, icon_s),
                    icon,
                    if active { tokens.accent_primary.fg } else { fg },
                );
                out.styled_text(
                    t.x + 21.0,
                    t.y + (t.h - FONT_CAPTION) * 0.5,
                    label,
                    FONT_CAPTION,
                    if active {
                        FontStyle::Semibold
                    } else {
                        FontStyle::Regular
                    },
                    Some((t.w - 25.0).max(12.0)),
                    fg,
                    Align::Left,
                );
            } else {
                out.styled_text(
                    t.x + t.w * 0.5,
                    t.y + (t.h - FONT_CAPTION) * 0.5,
                    label,
                    FONT_CAPTION,
                    if active {
                        FontStyle::Semibold
                    } else {
                        FontStyle::Regular
                    },
                    Some((t.w - 6.0).max(12.0)),
                    fg,
                    Align::Center,
                );
            }
        }
    }

    pub(super) fn draw_creative(
        &self,
        reg: &ItemRegistry,
        player: &PlayerInv,
        r: Rect,
        out: &mut DrawList,
    ) {
        let (px, py) = self.pointer;
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        panel_with_skin(
            out,
            r,
            &crate::i18n::tr("ui.creative.title"),
            "panel_workbench",
        );

        let search = self.search_rect(r);
        let hint = crate::i18n::tr("ui.creative.search_hint");
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        search_field(
            out,
            search,
            &self.query,
            &hint,
            self.focused,
            search.contains(px, py),
            &FallbackMeasure,
            bp,
        );

        let mut hovered_stack = None;
        let first_idx = self.scroll * COLS;
        for (i, (cell, item)) in self.cells(r).into_iter().enumerate() {
            let hover = cell.contains(px, py);
            let stack = ItemStack::new(item, 1);
            slot(out, reg, cell, Some(stack), hover, false);
            if self.grid_focus.is_some_and(|gf| gf.index == first_idx + i) {
                draw_focus_ring(out, cell);
            }
            if hover {
                hovered_stack = Some(stack);
            }
        }
        for (i, cell) in self.hotbar(r).into_iter().enumerate() {
            let s = player.inv.get(i);
            let hover = cell.contains(px, py);
            slot(out, reg, cell, s, hover, i == player.selected);
            if hover {
                hovered_stack = s;
            }
        }

        let bar = self.bar(r);
        let total_rows = self.results.len().div_ceil(COLS).max(ROWS);
        let lit = self.dragging || bar.contains(px, py);
        scrollbar(out, bar, self.scroll, total_rows, ROWS, lit);

        let t = self.trash(r);
        let t_hover = t.contains(px, py);
        let t_rad = if classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        out.fill_rounded(
            t,
            t_rad,
            if t_hover {
                tokens.func_danger.bg.with_alpha(230)
            } else {
                tokens.func_danger.bg
            },
        );
        out.frame_rounded(
            t,
            t_rad,
            tokens
                .func_danger
                .fg
                .with_alpha(if t_hover { 255 } else { 170 }),
            if t_hover { 1.5 } else { 1.0 },
        );
        out.icon(
            Rect::new(t.x + (t.w - 14.0) * 0.5, t.y + 4.0, 14.0, 14.0),
            IconKind::Close,
            tokens.func_danger.fg,
        );
        out.styled_text(
            t.x + t.w * 0.5,
            t.bottom() - 13.0,
            crate::i18n::tr("ui.creative.trash"),
            crate::tokens::FONT_MICRO,
            FontStyle::Semibold,
            Some(t.w - 4.0),
            tokens.func_danger.fg,
            Align::Center,
        );

        if let Some(c) = player.cursor.0 {
            let cr = Rect::new(px - 14.0, py - 14.0, 28.0, 28.0);
            out.item(cr, c.item, Color::rgb(reg.get(c.item).color));
            durability_bar(out, reg, cr.inset(-4.0), c);
            count_label(out, cr.inset(-6.0), c.count);
        } else if let Some(s) = hovered_stack {
            crate::tips::draw_item_tooltip(out, reg, s, px, py, self.size);
        }
    }
}
