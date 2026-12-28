//! 机器配方选择浮层：模糊搜索过滤、输入→输出图标流对齐与分页导航。

use mw_items::{ItemId, ItemRegistry};

use super::{RecipeOption, RecipePick};
use crate::console_frame::draw_console_panel;
use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::measure::FallbackMeasure;
use crate::recipe_card::draw_recipe_fluid_cell;
use crate::recipe_window::fluid_color;
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_BODY, FONT_CAPTION};
use crate::widgets::controls::search_field;
use crate::widgets::count_label;
use crate::widgets::item_picker::fuzzy_match;

const ROW: f32 = 40.0;
const SEARCH_H: f32 = 24.0;
const LIST_TOP_OFFSET: f32 = 58.0;

/// 浮层顶部搜索框矩形。
pub(crate) fn search_rect(window: Rect) -> Rect {
    Rect::new(
        window.x + PAD,
        window.y + 30.0,
        window.w - 2.0 * PAD,
        SEARCH_H,
    )
}

/// 搜索框右侧清空按钮区域（查询非空时可点击清空）。
pub(crate) fn clear_rect(window: Rect, query: &str) -> Option<Rect> {
    if query.is_empty() {
        return None;
    }
    let sr = search_rect(window);
    Some(Rect::new(sr.right() - 22.0, sr.y, 22.0, sr.h))
}

fn filtered_entries<'a>(pick: &'a RecipePick, query: &str) -> Vec<Option<&'a RecipeOption>> {
    let q = query.trim();
    let mut entries: Vec<Option<&'a RecipeOption>> = Vec::new();
    if q.is_empty() && !pick.must_pick {
        entries.push(None);
    }
    for opt in &pick.options {
        if q.is_empty() || fuzzy_match(&opt.label, q) || fuzzy_match(&opt.tip, q) {
            entries.push(Some(opt));
        }
    }
    entries
}

/// 列表盖住整个窗口，一页能放几行。
fn per_page(window: Rect) -> usize {
    (((window.h - LIST_TOP_OFFSET - 28.0) / ROW) as usize).max(1)
}

fn row_rect(window: Rect, i: usize) -> Rect {
    Rect::new(
        window.x + PAD,
        window.y + LIST_TOP_OFFSET + i as f32 * ROW,
        window.w - 2.0 * PAD,
        ROW - 3.0,
    )
}

/// 翻页，停在首末页。
pub(crate) fn scroll(
    pick: &RecipePick,
    window: Rect,
    query: &str,
    page: usize,
    delta: i32,
) -> usize {
    let entries = filtered_entries(pick, query);
    let per = per_page(window);
    let last = entries.len().saturating_sub(1) / per;
    let to = page as i64 + i64::from(delta.signum());
    to.clamp(0, last as i64) as usize
}

/// 指针下这一行对应的选择：`Some(None)` 是“自动”，`Some(Some(id))` 是配方。
pub(crate) fn row_at(
    pick: &RecipePick,
    window: Rect,
    query: &str,
    page: usize,
    pointer: (f32, f32),
) -> Option<Option<u32>> {
    let entries = filtered_entries(pick, query);
    let per = per_page(window);
    let first = page * per;
    (0..per)
        .filter(|i| first + i < entries.len())
        .find(|&i| row_rect(window, i).contains(pointer.0, pointer.1))
        .map(|i| entries[first + i].map(|o| o.id))
}

/// 一行里从右往左排：产物、矢量右箭头、用料。
fn draw_io(out: &mut DrawList, reg: &ItemRegistry, row: Rect, option: &RecipeOption) {
    let tokens = out.look.tokens();
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    let mut x = row.right() - 5.0;
    let icon = |out: &mut DrawList, x: &mut f32, (item, n): (ItemId, u32), output: bool| {
        *x -= 30.0;
        let r = Rect::new(*x, row.y + (row.h - 28.0) * 0.5, 28.0, 28.0);
        out.fill_rounded(r, rad, tokens.surface_recessed);
        out.frame_rounded(
            r,
            rad,
            if output {
                tokens.func_process.border
            } else {
                tokens.border_subtle
            },
            1.0,
        );
        out.item(r.inset(2.0), item, Color::rgb(reg.get(item).color));
        count_label(out, r, n);
    };
    // 流体画成带毫升数的液柱，和物品排在同一侧。
    let fluid = |out: &mut DrawList, x: &mut f32, (key, ml): &(String, u32)| {
        *x -= 30.0;
        let r = Rect::new(*x, row.y + (row.h - 28.0) * 0.5, 28.0, 28.0);
        draw_recipe_fluid_cell(out, r, fluid_color(key), u64::from(*ml), false);
    };
    for f in option.fluid_outputs.iter().rev() {
        fluid(out, &mut x, f);
    }
    for &o in option.outputs.iter().rev() {
        icon(out, &mut x, o, true);
    }
    x -= 18.0;
    out.icon(
        Rect::new(x + 2.0, row.y + (row.h - 14.0) * 0.5, 14.0, 14.0),
        IconKind::ArrowRight,
        tokens.func_process.fg,
    );
    for f in option.fluid_inputs.iter().rev() {
        fluid(out, &mut x, f);
    }
    for &i in option.inputs.iter().rev() {
        icon(out, &mut x, i, false);
    }
}

/// 绘制配方选择浮层（含搜索过滤条、行卡与分页页脚）。
pub(crate) fn draw_picker(
    out: &mut DrawList,
    reg: &ItemRegistry,
    window: Rect,
    pick: &RecipePick,
    query: &str,
    page: usize,
    pointer: (f32, f32),
) {
    let tokens = out.look.tokens();
    draw_console_panel(
        out,
        window,
        &crate::i18n::tr("ui.machine.recipe_list"),
        Some(tokens.func_process.fg),
    );
    let sr = search_rect(window);
    let hint = crate::i18n::tr("ui.widget.picker.search");
    let measure = FallbackMeasure;
    let bp = Breakpoint::from_size(window.w.max(720.0), 720.0);
    search_field(
        out,
        sr,
        query,
        &hint,
        true,
        sr.contains(pointer.0, pointer.1),
        &measure,
        bp,
    );

    let entries = filtered_entries(pick, query);
    let per = per_page(window);
    let pages = entries.len().saturating_sub(1) / per + 1;
    let page = page.min(pages.saturating_sub(1));
    let first = page * per;
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };

    if entries.is_empty() {
        out.styled_text(
            window.x + window.w * 0.5,
            window.y + LIST_TOP_OFFSET + 20.0,
            crate::i18n::tr("ui.widget.picker.no_match"),
            FONT_BODY,
            FontStyle::Regular,
            Some((window.w - 2.0 * PAD).max(0.0)),
            tokens.text_secondary,
            Align::Center,
        );
    }

    for i in 0..per {
        let Some(&entry) = entries.get(first + i) else {
            break;
        };
        let row = row_rect(window, i);
        let hover = row.contains(pointer.0, pointer.1);
        let chosen = entry.map(|o| o.id) == pick.current;
        out.fill_rounded(
            row,
            rad,
            if chosen {
                tokens.accent_primary.bg
            } else if hover {
                tokens.surface_elevated
            } else {
                tokens.surface_recessed
            },
        );
        out.frame_rounded(
            row,
            rad,
            if chosen {
                tokens.accent_primary.border
            } else if hover {
                tokens.border_focus
            } else {
                tokens.border_subtle
            },
            1.0,
        );
        if chosen {
            out.fill(
                Rect::new(row.x + 1.0, row.y + 1.0, 4.0, (row.h - 2.0).max(0.0)),
                tokens.accent_primary.fg,
            );
        }
        let label = entry.map_or_else(
            || crate::i18n::tr("ui.machine.recipe_auto_tip"),
            |o| o.label.clone(),
        );
        let text_w = if entry.is_some() {
            (row.w * 0.42).max(60.0)
        } else {
            (row.w - 24.0).max(60.0)
        };
        out.styled_text(
            row.x + 12.0,
            row.y + (row.h - FONT_BODY) * 0.5,
            label,
            FONT_BODY,
            if chosen {
                FontStyle::Semibold
            } else {
                FontStyle::Regular
            },
            Some(text_w),
            tokens.text_primary,
            Align::Left,
        );
        if let Some(o) = entry {
            draw_io(out, reg, row, o);
        }
    }

    // 液柱认不出是哪种液体，指着一行时把整条配方写出来。
    let hovered = (0..per)
        .find(|&i| row_rect(window, i).contains(pointer.0, pointer.1))
        .and_then(|i| entries.get(first + i).copied().flatten());

    let foot = format!(
        "{}/{pages}  {}",
        page + 1,
        crate::i18n::tr("ui.machine.recipe_close")
    );
    out.styled_text(
        window.x + window.w * 0.5,
        window.bottom() - 20.0,
        foot,
        FONT_CAPTION,
        FontStyle::MonoNumeric,
        Some((window.w - 2.0 * PAD).max(0.0)),
        tokens.text_secondary,
        Align::Center,
    );
    if let Some(o) = hovered {
        let inside = (window.right(), window.bottom());
        crate::widgets::tooltip(out, &o.tip, pointer.0, pointer.1, inside);
    }
}
