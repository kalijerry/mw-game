//! 查询栏的绘制：轻盈半透明侧栏底板、线性语义图标、折叠组角标、实时筛选/排序与历史下拉。

use mw_items::search::{CatalogSlot, CatalogSort, CraftableFilter};
use mw_items::ItemStack;

use super::toolbar::{
    draw_group_badge, draw_history_popup, filter_label, history_button, history_dropdown,
    sort_label, toolbar_rects,
};
use super::{DockView, LookupDock, Placement};
use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::pixel::{arrow, raised, RAISED};
use crate::skin::Look;
use crate::theme::*;
use crate::tokens::Radius;
use crate::widgets::{button_state, durability_bar, text_field, tooltip_lines, ButtonState};

fn key_button(out: &mut DrawList, r: Rect, hover: bool, active: bool) {
    button_state(
        out,
        r,
        "",
        ButtonState {
            hover,
            active,
            ..ButtonState::default()
        },
    );
}

fn icon_color(out: &DrawList, active: bool) -> Color {
    let tokens = out.look.tokens();
    if active {
        tokens.accent_primary.fg
    } else {
        tokens.text_primary
    }
}

impl LookupDock {
    /// 画整栏（不含提示框，见 [`LookupDock::draw_tip`]）。
    pub(crate) fn draw(
        &self,
        place: Placement,
        view: DockView<'_>,
        marks: &[String],
        history: &[String],
        out: &mut DrawList,
    ) {
        let (rect, over) = (place.rect, |r: Rect| {
            r.contains(self.pointer.0, self.pointer.1)
        });
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        // 轻盈半透明侧栏底板，不再直接漂浮在黑幕上。
        let backdrop = Rect::new(
            (rect.x - 4.0).max(0.0),
            (rect.y - 4.0).max(0.0),
            rect.w + 8.0,
            rect.h + 8.0,
        );
        out.skin("panel_workbench", backdrop, |out| {
            if classic {
                raised(out, backdrop, RAISED);
            } else {
                let rad = Radius::R3.corners();
                out.fill_rounded(backdrop, rad, tokens.surface_hud);
                out.frame_rounded(backdrop, rad, tokens.border_subtle, 1.0);
            }
        });

        let pages = self.pages(rect, view, marks);
        let (prev, next) = Self::arrows(rect);
        let fg = icon_color(out, false);
        for (b, right) in [(prev, false), (next, true)] {
            key_button(out, b, over(b), false);
            arrow(out, b, right, fg);
        }
        let page = format!("{}/{pages}", self.page.min(pages - 1) + 1);
        out.styled_text(
            rect.x + rect.w / 2.0,
            rect.y + 6.0,
            page,
            TITLE_SIZE,
            FontStyle::MonoNumeric,
            Some((rect.w - 60.0).max(32.0)),
            tokens.text_primary,
            Align::Center,
        );

        let (hover_bg, hover_edge) = match out.look.palette() {
            Some(p) => (p.well_hover.with_alpha(150), p.accent),
            None => (SLOT_HOVER.with_alpha(150), ACCENT),
        };
        for (r, slot) in self.cells(rect, view, marks) {
            let id = slot.item_id();
            if over(r) {
                let look = std::mem::take(&mut out.look);
                out.fill(r, hover_bg);
                out.frame(r, hover_edge, 1.0);
                out.look = look;
            }
            let stack = ItemStack::new(id, 1);
            out.item(r.inset(3.0), id, Color::rgb(view.items.get(id).color));
            durability_bar(out, view.items, r, stack);
            if marks.contains(&view.items.get(id).key) {
                out.icon(
                    Rect::new(r.x + 1.0, r.y + 1.0, 9.0, 9.0),
                    IconKind::Star,
                    tokens.accent_primary.fg,
                );
            }
            match &slot {
                CatalogSlot::CollapsedGroup { count, .. } => {
                    let tag = if *count > 99 {
                        "99+".into()
                    } else {
                        format!("+{count}")
                    };
                    draw_group_badge(out, r, &tag, true);
                }
                CatalogSlot::ExpandedMember { is_head, .. } => {
                    out.fill(
                        Rect::new(r.x + 2.0, r.bottom() - 2.0, r.w - 4.0, 2.0),
                        ACCENT,
                    );
                    if *is_head {
                        draw_group_badge(out, r, "-", false);
                    }
                }
                CatalogSlot::Item(_) => {}
            }
        }

        let (filter_btn, sort_btn) = toolbar_rects(rect);
        button_state(
            out,
            filter_btn,
            &filter_label(self.toolbar.filter),
            ButtonState {
                hover: over(filter_btn),
                active: self.toolbar.filter != CraftableFilter::All,
                ..ButtonState::default()
            },
        );
        button_state(
            out,
            sort_btn,
            &sort_label(self.toolbar.sort),
            ButtonState {
                hover: over(sort_btn),
                active: self.toolbar.sort != CatalogSort::Registry,
                ..ButtonState::default()
            },
        );

        let search = Self::search_box(rect, place.mark);
        let hint = crate::i18n::tr("ui.recipe.search_hint");
        text_field(out, search, &self.query, &hint, self.focus, over(search));

        let hist = history_button(rect);
        let hist_hover = over(hist);
        let hist_active = self.toolbar.history_open;
        let (h_bg, h_edge) = match out.look.palette() {
            Some(p) => (
                if hist_hover || hist_active {
                    p.well_hover
                } else {
                    p.well
                },
                if hist_active || hist_hover {
                    p.accent
                } else {
                    p.edge
                },
            ),
            None => (
                if hist_hover || hist_active {
                    SLOT_HOVER
                } else {
                    SLOT
                },
                if hist_active || hist_hover {
                    ACCENT
                } else {
                    PANEL_EDGE
                },
            ),
        };
        let look = std::mem::take(&mut out.look);
        out.fill(hist, h_bg);
        out.frame(hist, h_edge, 1.0);
        out.look = look;
        out.icon(
            hist.inset(5.0),
            if hist_active {
                IconKind::ArrowUp
            } else {
                IconKind::ArrowDown
            },
            icon_color(out, hist_active),
        );

        // 流体总览与收藏书签改用 S02 线性语义图标。
        let fluids = Self::fluids_button(rect);
        key_button(out, fluids, over(fluids), false);
        out.icon(fluids.inset(4.0), IconKind::Fluid, tokens.func_fluid.fg);

        let mark = place.mark;
        key_button(out, mark, over(mark), self.only_marks);
        out.icon(
            mark.inset(4.0),
            IconKind::Star,
            icon_color(out, self.only_marks),
        );

        if self.toolbar.history_open {
            draw_history_popup(out, rect, history, self.pointer);
        }
    }

    /// 指针下的物品、工具条按钮或历史条目的提示。
    pub(crate) fn draw_tip(
        &self,
        place: Placement,
        view: DockView<'_>,
        marks: &[String],
        history: &[String],
        screen: (f32, f32),
        out: &mut DrawList,
    ) {
        let (x, y) = self.pointer;
        if self.toolbar.history_open {
            if let Some(drop) = history_dropdown(place.rect, history.len()) {
                if drop.contains(x, y) {
                    let tip = crate::i18n::tr("ui.lookup.history_row_tip");
                    tooltip_lines(out, &[&tip], x, y, screen);
                    return;
                }
            }
        }
        let (filter_btn, sort_btn) = toolbar_rects(place.rect);
        let lines = if Self::fluids_button(place.rect).contains(x, y) {
            vec![crate::i18n::tr("ui.lookup.all_fluids")]
        } else if history_button(place.rect).contains(x, y) {
            vec![crate::i18n::tr("ui.lookup.history_tip")]
        } else if filter_btn.contains(x, y) {
            let mode = filter_label(self.toolbar.filter);
            vec![crate::i18n::tr_args(
                "ui.lookup.filter.tip",
                &[("mode", &mode)],
            )]
        } else if sort_btn.contains(x, y) {
            let mode = sort_label(self.toolbar.sort);
            vec![crate::i18n::tr_args(
                "ui.lookup.sort.tip",
                &[("mode", &mode)],
            )]
        } else if place.mark.contains(x, y) {
            vec![crate::i18n::tr("ui.lookup.bookmarks")]
        } else if let Some((_, slot)) = self
            .cells(place.rect, view, marks)
            .into_iter()
            .find(|(r, _)| r.contains(x, y))
        {
            let mut lines = crate::tips::sourced_lines(view.items, slot.item_id());
            match slot {
                CatalogSlot::CollapsedGroup { count, .. } => lines.push(crate::i18n::tr_args(
                    "ui.lookup.group_collapsed",
                    &[("count", &count.to_string())],
                )),
                CatalogSlot::ExpandedMember { is_head: true, .. } => {
                    lines.push(crate::i18n::tr("ui.lookup.group_expanded"))
                }
                _ => {}
            }
            lines
        } else {
            return;
        };
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        tooltip_lines(out, &refs, x, y, screen);
    }
}
