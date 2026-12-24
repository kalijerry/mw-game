//! 查询栏筛选工具条、排序、变体折叠状态与搜索历史下拉的布局与状态管理。

use std::collections::BTreeSet;

use mw_items::search::{CatalogSort, CraftableFilter};
use mw_items::BookmarkStore;

use super::BAR;
use crate::draw::{Align, Color, DrawList, IconKind, Rect};
use crate::theme::{ACCENT, PANEL, PANEL_EDGE, SLOT, SLOT_HOVER, TEXT, TEXT_SIZE};

/// 筛选/排序工具条高度。
pub(crate) const TOOLBAR_H: f32 = 22.0;
/// 搜索历史下拉按钮宽度。
pub(crate) const HISTORY_BTN_W: f32 = 20.0;
/// 历史下拉列表单行高度。
const HISTORY_ROW_H: f32 = 20.0;
/// 历史下拉列表最多同时显示条数。
pub(crate) const MAX_HISTORY_ROWS: usize = 8;

/// 查询栏扩展状态：实时可合成筛选、排序模式、变体展开集合与搜索历史游标。
#[derive(Clone, Debug, Default)]
pub(crate) struct ToolbarState {
    pub filter: CraftableFilter,
    pub sort: CatalogSort,
    pub expanded_groups: BTreeSet<String>,
    pub history_open: bool,
    pub history_cursor: Option<usize>,
    pub draft_query: String,
}

impl ToolbarState {
    /// 按方向键在搜索历史中上下切换（`step < 0` 向上翻更旧，`step > 0` 向下翻更新）。
    pub(crate) fn step_history(
        &mut self,
        step: i32,
        query: &mut String,
        history: &[String],
    ) -> bool {
        if history.is_empty() {
            return false;
        }
        let next = match (self.history_cursor, step < 0) {
            (None, true) => {
                self.draft_query = query.clone();
                Some(0)
            }
            (None, false) => return false,
            (Some(cur), true) => Some((cur + 1).min(history.len() - 1)),
            (Some(0), false) => {
                self.history_cursor = None;
                *query = std::mem::take(&mut self.draft_query);
                return true;
            }
            (Some(cur), false) => Some(cur - 1),
        };
        if next == self.history_cursor {
            return false;
        }
        self.history_cursor = next;
        if let Some(i) = next {
            *query = history[i].clone();
        }
        true
    }

    /// 玩家手动编辑查询词后重置历史浏览游标。
    pub(crate) fn reset_cursor(&mut self) {
        self.history_cursor = None;
        self.draft_query.clear();
    }

    /// 切换某个变体折叠组的展开状态，返回切换后是否展开。
    pub(crate) fn toggle_group(&mut self, group_key: &str) -> bool {
        if self.expanded_groups.contains(group_key) {
            self.expanded_groups.remove(group_key);
            false
        } else {
            self.expanded_groups.insert(group_key.to_owned());
            true
        }
    }
}

/// 将非空查询提交进持久化搜索历史；若内容发生变化返回 `true`。
pub(crate) fn commit_history(bookmarks: &mut BookmarkStore, query: &str) -> bool {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return false;
    }
    let before = bookmarks.search_history.clone();
    bookmarks.push_search_history(trimmed);
    bookmarks.search_history != before
}

/// 删除搜索历史中的指定下标词条；删除成功返回 `true`。
pub(crate) fn remove_history_at(bookmarks: &mut BookmarkStore, idx: usize) -> bool {
    if idx < bookmarks.search_history.len() {
        bookmarks.search_history.remove(idx);
        true
    } else {
        false
    }
}

/// 工具条所在纵坐标（位于搜索框正上方）。
pub(crate) fn toolbar_y(rect: Rect) -> f32 {
    rect.bottom() - BAR - 4.0 - TOOLBAR_H
}

/// 筛选按钮与排序按钮的布局矩形。
pub(crate) fn toolbar_rects(rect: Rect) -> (Rect, Rect) {
    let y = toolbar_y(rect);
    let gap = 4.0;
    let half = ((rect.w - gap) / 2.0).floor().max(24.0);
    let filter = Rect::new(rect.x, y, half, TOOLBAR_H);
    let sort = Rect::new(
        rect.x + half + gap,
        y,
        (rect.w - half - gap).max(24.0),
        TOOLBAR_H,
    );
    (filter, sort)
}

/// 搜索框右侧的小下拉箭头按钮。
pub(crate) fn history_button(rect: Rect) -> Rect {
    Rect::new(
        rect.right() - BAR - 2.0 - HISTORY_BTN_W,
        rect.bottom() - BAR,
        HISTORY_BTN_W,
        BAR,
    )
}

/// 搜索历史下拉框外框；历史为空时返回 `None`。
pub(crate) fn history_dropdown(rect: Rect, count: usize) -> Option<Rect> {
    let shown = count.min(MAX_HISTORY_ROWS);
    if shown == 0 {
        return None;
    }
    let h = shown as f32 * HISTORY_ROW_H + 4.0;
    let y = (toolbar_y(rect) - h - 2.0).max(rect.y + BAR + 2.0);
    Some(Rect::new(rect.x, y, rect.w, h))
}

/// 下拉列表中第 `idx` 行的命中区域。
pub(crate) fn history_row_rect(dropdown: Rect, idx: usize) -> Rect {
    Rect::new(
        dropdown.x + 2.0,
        dropdown.y + 2.0 + idx as f32 * HISTORY_ROW_H,
        (dropdown.w - 4.0).max(0.0),
        HISTORY_ROW_H,
    )
}

/// 变体折叠组格子右上角的展开/收起角标点击区。
pub(crate) fn group_badge_rect(cell: Rect) -> Rect {
    Rect::new(cell.right() - 14.0, cell.y, 14.0, 12.0)
}

/// 可合成筛选模式的本地化短标题。
pub(crate) fn filter_label(filter: CraftableFilter) -> String {
    let key = match filter {
        CraftableFilter::All => "ui.lookup.filter.all",
        CraftableFilter::DirectOnly => "ui.lookup.filter.direct",
        CraftableFilter::ChainOnly => "ui.lookup.filter.chain",
    };
    crate::i18n::tr(key)
}

/// 排序模式的本地化短标题。
pub(crate) fn sort_label(sort: CatalogSort) -> String {
    let key = match sort {
        CatalogSort::Registry => "ui.lookup.sort.registry",
        CatalogSort::Name => "ui.lookup.sort.name",
        CatalogSort::Pack => "ui.lookup.sort.pack",
        CatalogSort::CraftableFirst => "ui.lookup.sort.craftable",
    };
    crate::i18n::tr(key)
}

/// 绘制变体折叠组的右上角展开/收起角标。
pub(crate) fn draw_group_badge(out: &mut DrawList, cell: Rect, label: &str, active: bool) {
    let badge = group_badge_rect(cell);
    let bg = match out.look.palette() {
        Some(p) => {
            if active {
                p.accent
            } else {
                p.panel.with_alpha(220)
            }
        }
        None => {
            if active {
                ACCENT
            } else {
                PANEL.with_alpha(220)
            }
        }
    };
    let fg = if active { PANEL_EDGE } else { TEXT };
    let look = std::mem::take(&mut out.look);
    out.fill(badge, bg);
    out.frame(badge, ACCENT, 1.0);
    out.plain_text(
        badge.x + badge.w / 2.0,
        badge.y,
        label,
        TEXT_SIZE - 3.0,
        fg,
        Align::Center,
    );
    out.look = look;
}

/// 绘制搜索历史展开按钮并发射语义按钮提示。
pub(crate) fn draw_history_button(
    out: &mut DrawList,
    hist: Rect,
    hover: bool,
    active: bool,
    icon_fg: Color,
) {
    let (h_bg, h_edge) = match out.look.palette() {
        Some(p) => (
            if hover || active {
                p.well_hover
            } else {
                p.well
            },
            if active || hover { p.accent } else { p.edge },
        ),
        None => (
            if hover || active { SLOT_HOVER } else { SLOT },
            if active || hover { ACCENT } else { PANEL_EDGE },
        ),
    };
    let look = std::mem::take(&mut out.look);
    out.fill(hist, h_bg);
    out.frame(hist, h_edge, 1.0);
    out.look = look;
    let kind = if active {
        IconKind::ArrowUp
    } else {
        IconKind::ArrowDown
    };
    out.icon(hist.inset(5.0), kind, icon_fg);
    if out.wants_semantics() {
        let label = crate::i18n::tr("ui.lookup.history_tip");
        crate::draw::hint_button(out, hist, &label, true, false, hover, active);
    }
}

/// 绘制搜索历史下拉列表弹层。
pub(crate) fn draw_history_popup(
    out: &mut DrawList,
    rect: Rect,
    history: &[String],
    pointer: (f32, f32),
) {
    let Some(drop) = history_dropdown(rect, history.len()) else {
        return;
    };
    let (bg, edge, hover_bg) = match out.look.palette() {
        Some(p) => (p.panel, p.accent, p.well_hover),
        None => (PANEL, PANEL_EDGE, SLOT_HOVER),
    };
    let look = std::mem::take(&mut out.look);
    out.fill(drop, bg);
    out.frame(drop, edge, 1.0);
    out.look = look;
    for (idx, entry) in history.iter().take(MAX_HISTORY_ROWS).enumerate() {
        let row = history_row_rect(drop, idx);
        if row.contains(pointer.0, pointer.1) {
            out.fill(row, hover_bg);
        }
        out.text(
            row.x + 4.0,
            row.y + 3.0,
            entry,
            TEXT_SIZE - 1.0,
            TEXT,
            Align::Left,
        );
    }
}
