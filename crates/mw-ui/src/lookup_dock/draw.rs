//! 查询栏的绘制：物品网格、折叠组角标、实时筛选/排序工具条与搜索历史下拉列表。

use mw_items::search::{CatalogSlot, CatalogSort, CraftableFilter};
use mw_items::ItemStack;

use super::toolbar::{
    draw_group_badge, draw_history_popup, filter_label, history_button, history_dropdown,
    sort_label, toolbar_rects,
};
use super::{DockView, LookupDock, Placement};
use crate::draw::{Align, Color, DrawList, Rect};
use crate::pixel::arrow;
use crate::theme::*;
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
    out.look.text(if active { ACCENT } else { TEXT })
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
        let pages = self.pages(rect, view, marks);
        let (prev, next) = Self::arrows(rect);
        let fg = icon_color(out, false);
        for (b, right) in [(prev, false), (next, true)] {
            key_button(out, b, over(b), false);
            arrow(out, b, right, fg);
        }
        let page = format!("{}/{pages}", self.page.min(pages - 1) + 1);
        out.plain_text(
            rect.x + rect.w / 2.0,
            rect.y + 6.0,
            page,
            TITLE_SIZE,
            TEXT,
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
                out.fill(Rect::new(r.x + 2.0, r.y + 2.0, 5.0, 5.0), ACCENT);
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
        out.text(
            hist.x + hist.w / 2.0,
            hist.y + 4.0,
            if hist_active { "^" } else { "v" },
            TEXT_SIZE - 1.0,
            if hist_active { ACCENT } else { TEXT },
            Align::Center,
        );

        let fluids = Self::fluids_button(rect);
        key_button(out, fluids, over(fluids), false);
        let (cx, cy) = (fluids.x + fluids.w / 2.0, fluids.y + 6.0);
        for (i, half) in [1.0, 2.0, 3.0, 4.0, 4.0, 3.0].into_iter().enumerate() {
            let line = Rect::new(cx - half, cy + 2.0 * i as f32, 2.0 * half, 2.0);
            out.fill(line, Color::rgb(0x2f6fd0));
        }
        let mark = place.mark;
        key_button(out, mark, over(mark), self.only_marks);
        let ribbon = icon_color(out, self.only_marks);
        let (x, y) = (mark.x + 7.0, mark.y + 5.0);
        out.fill(Rect::new(x, y, 10.0, 10.0), ribbon);
        out.fill(Rect::new(x, y + 10.0, 4.0, 4.0), ribbon);
        out.fill(Rect::new(x + 6.0, y + 10.0, 4.0, 4.0), ribbon);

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
