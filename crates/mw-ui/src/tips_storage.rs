//! 收纳袋与便携折叠储物箱的富文本悬停预览：容量条、内容缩略图、选中高亮与摘要行。

use mw_items::{ItemId, ItemRegistry, ItemStack};

use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::tips_card::RichTipRow;
use crate::tokens::{ThemeTokens, FONT_CAPTION, FONT_MICRO};
use crate::widgets::text_width_at;

const THUMB_SIZE: f32 = 18.0;
const THUMB_GAP: f32 = 4.0;
const THUMB_COLS: usize = 8;

/// 为收纳袋和便携折叠储物箱追加纯文本摘要行（供 `tips::stack_lines` 使用）。
pub(crate) fn append_storage_lines(lines: &mut Vec<String>, reg: &ItemRegistry, stack: ItemStack) {
    if let Some(summary) = reg.bundle_summary(stack) {
        lines.push(format!(
            "容量：{}/{}",
            summary.used_weight, summary.max_weight
        ));
        if let Some(&(item, count)) = summary.entries.get(summary.selected) {
            let name = crate::i18n::item_def_name(reg.get(item));
            lines.push(format!("已选：{name} ×{count}"));
        }
        return;
    }
    if let Some(summary) = reg.portable_box_summary(stack) {
        lines.push(format!(
            "槽位：{}/{}",
            summary.filled_slots, summary.total_slots
        ));
        for (item, count) in summary.preview {
            let name = crate::i18n::item_def_name(reg.get(item));
            lines.push(format!("{name} ×{count}"));
        }
        if summary.hidden_kinds > 0 {
            lines.push(format!("另有 {} 种物品", summary.hidden_kinds));
        }
    }
}

/// 为收纳袋和便携折叠储物箱追加富文本提示行（容量条、内容缩略图网格与内容摘要）。
pub(crate) fn append_storage_rows(
    rows: &mut Vec<RichTipRow>,
    need_div: &mut bool,
    reg: &ItemRegistry,
    stack: ItemStack,
    tokens: &ThemeTokens,
) {
    if let Some(summary) = reg.bundle_summary(stack) {
        if *need_div {
            rows.push(RichTipRow::Divider);
        }
        *need_div = true;
        rows.push(RichTipRow::CapacityBar {
            used: summary.used_weight,
            max: summary.max_weight,
            label: format!("容量：{}/{}", summary.used_weight, summary.max_weight),
        });
        if summary.entries.is_empty() {
            rows.push(RichTipRow::Footer("空收纳袋（右键放入物品）".into()));
        } else {
            let items: Vec<(ItemId, Color, u32)> = summary
                .entries
                .iter()
                .map(|&(id, count)| (id, Color::rgb(reg.get(id).color), count))
                .collect();
            rows.push(RichTipRow::ItemGrid {
                items,
                selected: Some(summary.selected),
            });
            if let Some(&(id, count)) = summary.entries.get(summary.selected) {
                let name = crate::i18n::item_def_name(reg.get(id));
                rows.push(RichTipRow::IconLine {
                    icon: IconKind::Check,
                    color: tokens.accent_primary.fg,
                    text: format!("选中：{name} ×{count}"),
                    mono: false,
                });
            }
            rows.push(RichTipRow::Footer("滚轮切换 · 右键取出选中".into()));
        }
        return;
    }

    if let Some(summary) = reg.portable_box_summary(stack) {
        if *need_div {
            rows.push(RichTipRow::Divider);
        }
        *need_div = true;
        rows.push(RichTipRow::CapacityBar {
            used: summary.filled_slots as u32,
            max: summary.total_slots as u32,
            label: format!("槽位：{}/{}", summary.filled_slots, summary.total_slots),
        });
        if summary.preview.is_empty() {
            rows.push(RichTipRow::Footer("空箱".into()));
        } else {
            for (id, count) in summary.preview {
                let name = crate::i18n::item_def_name(reg.get(id));
                rows.push(RichTipRow::IconLine {
                    icon: IconKind::Info,
                    color: tokens.text_primary,
                    text: format!("{name} ×{count}"),
                    mono: false,
                });
            }
            if summary.hidden_kinds > 0 {
                rows.push(RichTipRow::Footer(format!(
                    "另有 {} 种物品",
                    summary.hidden_kinds
                )));
            }
        }
    }
}

pub(crate) fn measure_capacity_bar(label: &str) -> (f32, f32) {
    (text_width_at(label, FONT_CAPTION).max(120.0), 22.0)
}

pub(crate) fn measure_item_grid(len: usize) -> (f32, f32) {
    if len == 0 {
        return (0.0, 0.0);
    }
    let cols = len.min(THUMB_COLS);
    let rows = len.div_ceil(THUMB_COLS);
    let w = cols as f32 * (THUMB_SIZE + THUMB_GAP) - THUMB_GAP;
    let h = rows as f32 * (THUMB_SIZE + THUMB_GAP) - THUMB_GAP + 4.0;
    (w, h)
}

pub(crate) fn draw_capacity_bar(
    out: &mut DrawList,
    inner: Rect,
    cy: f32,
    used: u32,
    max: u32,
    label: &str,
) -> f32 {
    let tokens = out.look.tokens();
    let frac = if max > 0 {
        (used as f32 / max as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let bar_c = if frac >= 1.0 {
        tokens.func_danger.fg
    } else if frac >= 0.75 {
        tokens.func_power.fg
    } else {
        tokens.accent_primary.fg
    };
    out.styled_text(
        inner.x,
        cy,
        label,
        FONT_MICRO,
        FontStyle::MonoNumeric,
        Some(inner.w),
        tokens.text_secondary,
        Align::Left,
    );
    let track = Rect::new(inner.x, cy + 13.0, inner.w, 5.0);
    out.fill(track, tokens.surface_recessed);
    out.fill(Rect::new(track.x, track.y, track.w * frac, track.h), bar_c);
    cy + 22.0
}

pub(crate) fn draw_item_grid(
    out: &mut DrawList,
    inner: Rect,
    cy: f32,
    items: &[(ItemId, Color, u32)],
    selected: Option<usize>,
) -> f32 {
    let tokens = out.look.tokens();
    for (idx, &(id, color, count)) in items.iter().enumerate() {
        let col = idx % THUMB_COLS;
        let row = idx / THUMB_COLS;
        let x = inner.x + col as f32 * (THUMB_SIZE + THUMB_GAP);
        let y = cy + row as f32 * (THUMB_SIZE + THUMB_GAP);
        let cell = Rect::new(x, y, THUMB_SIZE, THUMB_SIZE);
        let active = selected == Some(idx);
        out.fill(cell, tokens.surface_recessed);
        out.item(cell.inset(2.0), id, color);
        if count > 1 {
            out.styled_text(
                cell.right() - 1.0,
                cell.bottom() - 9.0,
                count.to_string(),
                FONT_MICRO - 1.0,
                FontStyle::MonoNumeric,
                None,
                tokens.text_primary,
                Align::Right,
            );
        }
        if active {
            out.frame(cell, tokens.accent_primary.fg, 1.5);
        } else {
            out.frame(cell, tokens.border_subtle, 1.0);
        }
    }
    let rows = items.len().div_ceil(THUMB_COLS);
    cy + rows as f32 * (THUMB_SIZE + THUMB_GAP) - THUMB_GAP + 4.0
}
