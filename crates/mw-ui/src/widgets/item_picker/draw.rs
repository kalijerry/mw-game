//! 统一模糊搜索物品选择器的绘制实现（零发声）。

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::measure::TextMeasure;
use crate::skin::Look;
use crate::theme::SLOT_GAP;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_MICRO, SLOT_MIN};
use crate::widgets::button::draw_double_focus_ring;
use crate::widgets::controls::{search_field, tab_styled, TabLayout};
use crate::widgets::scroll::ScrollViewport;

use super::{ItemPickerState, PickerItem};

const PAD: f32 = 6.0;
const FOOTER: f32 = 20.0;

/// 格子区的位置和排法。
struct Grid {
    view: Rect,
    cols: usize,
    content_h: f32,
}

impl Grid {
    fn new(rect: Rect, top: f32, count: usize) -> Self {
        let step = SLOT_MIN + SLOT_GAP;
        let grid_h = (rect.bottom() - PAD - FOOTER - top).max(0.0);
        let avail_w = (rect.w - PAD * 2.0 - 8.0).max(SLOT_MIN);
        let cols = ((avail_w + SLOT_GAP) / step).floor().max(1.0) as usize;
        let rows = count.div_ceil(cols);
        let content_h = if rows == 0 {
            0.0
        } else {
            rows as f32 * step - SLOT_GAP
        };
        let view = Rect::new(rect.x + PAD, top, (rect.w - PAD * 2.0).max(0.0), grid_h);
        Self {
            view,
            cols,
            content_h,
        }
    }
}

fn search_height(breakpoint: Breakpoint) -> f32 {
    if breakpoint == Breakpoint::Compact {
        28.0
    } else {
        24.0
    }
}

fn grid_top(rect: Rect, state: &ItemPickerState, breakpoint: Breakpoint) -> f32 {
    let top = rect.y + PAD + search_height(breakpoint) + 4.0;
    if !state.categories.is_empty() && rect.h >= 84.0 {
        top + 22.0 + 4.0
    } else {
        top
    }
}

/// 点 `p` 落在哪个物品格子上，返回它在 `items` 里的下标。
pub fn item_at(
    rect: Rect,
    items: &[PickerItem],
    state: &ItemPickerState,
    breakpoint: Breakpoint,
    p: (f32, f32),
) -> Option<usize> {
    let filtered = state.filtered_indices(items);
    let grid = Grid::new(rect, grid_top(rect, state, breakpoint), filtered.len());
    if !grid.view.contains(p.0, p.1) {
        return None;
    }
    let step = SLOT_MIN + SLOT_GAP;
    let offset = state
        .scroll
        .clamp(0.0, (grid.content_h - grid.view.h).max(0.0));
    let (x, y) = (p.0 - grid.view.x, p.1 - grid.view.y + offset);
    let (col, row) = ((x / step) as usize, (y / step) as usize);
    let inside = col < grid.cols && x % step <= SLOT_MIN && y % step <= SLOT_MIN;
    inside
        .then(|| filtered.get(row * grid.cols + col).copied())
        .flatten()
}

/// 格子区最多能往下滚多少。
pub fn max_scroll(
    rect: Rect,
    items: &[PickerItem],
    state: &ItemPickerState,
    breakpoint: Breakpoint,
) -> f32 {
    let count = state.filtered_indices(items).len();
    let grid = Grid::new(rect, grid_top(rect, state, breakpoint), count);
    (grid.content_h - grid.view.h).max(0.0)
}

/// 绘制统一模糊搜索物品选择器（零发声，槽位在所有断点均 ≥ 36×36pt）。
///
/// 返回搜索框清空按钮命中矩形（当查询非空时存在）。
pub fn draw_item_picker(
    out: &mut DrawList,
    rect: Rect,
    items: &[PickerItem],
    state: &ItemPickerState,
    measure: &dyn TextMeasure,
    breakpoint: Breakpoint,
) -> Option<Rect> {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return None;
    }
    let tokens = out.look.tokens();
    let radius = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R3.corners()
    };
    out.fill_rounded(rect, radius, tokens.surface_base);
    out.frame_rounded(rect, radius, tokens.border_default, 1.0);

    let pad = PAD;
    let search_h = search_height(breakpoint);
    let search_r = Rect::new(
        rect.x + pad,
        rect.y + pad,
        (rect.w - pad * 2.0).max(0.0),
        search_h,
    );
    let placeholder = crate::i18n::tr("ui.widget.picker.search");
    let clear_rect = search_field(
        out,
        search_r,
        &state.query,
        &placeholder,
        state.search_focused,
        false,
        measure,
        breakpoint,
    );

    let mut top = search_r.bottom() + 4.0;
    if !state.categories.is_empty() && rect.h >= 84.0 {
        let tab_h = 22.0;
        let tab_w = ((rect.w - pad * 2.0) / state.categories.len() as f32).max(0.0);
        for (i, cat) in state.categories.iter().enumerate() {
            let tr = Rect::new(rect.x + pad + tab_w * i as f32, top, tab_w, tab_h);
            tab_styled(
                out,
                tr,
                cat,
                TabLayout::Horizontal,
                i == state.active_category,
                false,
                false,
            );
        }
        top += tab_h + 4.0;
    }

    let filtered = state.filtered_indices(items);
    let slot_side = SLOT_MIN;
    let step = slot_side + SLOT_GAP;
    let grid = Grid::new(rect, top, filtered.len());
    let cols = grid.cols;
    let mut vp = ScrollViewport::new(grid.view, grid.content_h);
    vp.offset = state.scroll;
    vp.clamp();

    let slot_r = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    vp.draw(out, false, |out, clip, offset| {
        for (pos, &item_idx) in filtered.iter().enumerate() {
            let col = pos % cols;
            let row = pos / cols;
            let cell = Rect::new(
                clip.x + col as f32 * step,
                clip.y + row as f32 * step - offset,
                slot_side,
                slot_side,
            );
            if cell.bottom() < clip.y || cell.y > clip.bottom() {
                continue;
            }
            let item = &items[item_idx];
            let is_focus = pos == state.focus.index;
            let is_hover = state.hover == Some(pos);
            out.fill_rounded(
                cell,
                slot_r,
                if is_hover {
                    tokens.surface_elevated
                } else {
                    tokens.surface_recessed
                },
            );
            out.frame_rounded(cell, slot_r, tokens.border_default, 1.0);
            out.item(cell.inset(5.0), item.id, item.color);
            if item.count > 1 {
                out.styled_text(
                    cell.right() - 2.0,
                    cell.bottom() - 12.0,
                    item.count.to_string(),
                    FONT_MICRO,
                    FontStyle::MonoNumeric,
                    None,
                    tokens.text_primary,
                    Align::Right,
                );
            }
            if is_focus {
                draw_double_focus_ring(out, cell, slot_r, tokens);
            }
        }
    });

    // 底部固定摘要栏（不依赖 Hover 即可读出当前选中物品全称与键名）。
    let footer_y = rect.bottom() - pad - FOOTER + 3.0;
    let summary = filtered
        .get(state.focus.index)
        .map(|&i| format!("{} ({})", items[i].name, items[i].key))
        .unwrap_or_else(|| crate::i18n::tr("ui.widget.picker.no_match"));
    out.styled_text(
        rect.x + pad,
        footer_y,
        summary,
        FONT_CAPTION,
        FontStyle::Regular,
        Some((rect.w - pad * 2.0).max(0.0)),
        tokens.text_secondary,
        Align::Left,
    );
    clear_rect
}
