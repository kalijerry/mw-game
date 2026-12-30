//! 重铸融合台「词条重铸」右侧候选池面板绘制：保底概率、已锁定摘要与概率区间条。

use super::pool_view::ReforgePoolPreviewView;
use crate::draw::{Align, Corners, DrawList, FontStyle, Rect};
use crate::i18n::{tr, tr_args};
use crate::tips::roman_level;
use crate::tokens::FONT_MICRO;

/// 将千分比数值格式化为带一位小数的百分比字符串（纯整数运算，无浮点舍入误差）。
fn format_permille(p: u16) -> String {
    format!("{}.{}", p / 10, p % 10)
}

/// 在右侧内嵌面板内绘制候选词条池、千分比概率区间、已锁定项与保底率。
pub(super) fn draw_pool_panel(
    out: &mut DrawList,
    preview_r: Rect,
    rad: Corners,
    prev: &ReforgePoolPreviewView,
) {
    let tokens = out.look.tokens();
    let x = preview_r.x + 8.0;
    let inner_w = (preview_r.w - 16.0).max(40.0);
    let slots_str = prev.roll_slots.to_string();
    let ess_str = prev.essence_cost.to_string();
    let xp_str = prev.xp_cost.to_string();
    let chance_str = format_permille(prev.max_level_chance_permille);
    let pity_str = prev.pity_count.to_string();
    let pity_max_str = prev.pity_threshold.to_string();

    out.styled_text(
        x,
        preview_r.y + 6.0,
        tr_args("ui.enchant.reforge.pool_head", &[("slots", &slots_str)]),
        FONT_MICRO,
        FontStyle::Semibold,
        Some(inner_w),
        tokens.text_primary,
        Align::Left,
    );
    out.styled_text(
        x,
        preview_r.y + 22.0,
        tr_args(
            "ui.enchant.reforge.pity_line",
            &[
                ("essence", &ess_str),
                ("xp", &xp_str),
                ("chance", &chance_str),
                ("pity", &pity_str),
                ("max", &pity_max_str),
            ],
        ),
        FONT_MICRO,
        FontStyle::MonoNumeric,
        Some(inner_w),
        tokens.accent_primary.fg,
        Align::Left,
    );

    let lock_line = if prev.locked_affixes.is_empty() {
        tr("ui.enchant.reforge.locked_none")
    } else {
        let names = prev
            .locked_affixes
            .iter()
            .map(|a| format!("{} {}", a.name, roman_level(a.level)))
            .collect::<Vec<_>>()
            .join("、");
        tr_args("ui.enchant.reforge.locked_summary", &[("list", &names)])
    };
    out.styled_text(
        x,
        preview_r.y + 38.0,
        lock_line,
        FONT_MICRO,
        FontStyle::Regular,
        Some(inner_w),
        tokens.text_secondary,
        Align::Left,
    );

    let list_top = preview_r.y + 56.0;
    let footer_h = if prev.reject_reason.is_some() {
        18.0
    } else {
        4.0
    };
    let avail_h = (preview_r.bottom() - list_top - footer_h).max(0.0);
    let row_pitch = 18.0;
    let cap_rows = (avail_h / row_pitch).floor() as usize;
    let overflow = prev.pool.len() > cap_rows;
    let shown = if overflow && cap_rows > 0 {
        cap_rows - 1
    } else {
        cap_rows.min(prev.pool.len())
    };

    for (i, entry) in prev.pool.iter().take(shown).enumerate() {
        let y = list_top + i as f32 * row_pitch;
        let fill_w = (inner_w * (entry.prob_permille as f32 / 1000.0).clamp(0.0, 1.0)).max(2.0);
        out.fill_rounded(Rect::new(x, y, fill_w, 16.0), rad, tokens.accent_primary.bg);
        out.styled_text(
            x + 4.0,
            y + 2.0,
            format!("{} · {}", entry.name, entry.lineage_label),
            FONT_MICRO,
            FontStyle::Regular,
            Some((inner_w * 0.52).max(32.0)),
            tokens.text_primary,
            Align::Left,
        );
        out.styled_text(
            x + 4.0,
            y + 2.0,
            format!(
                "{}% [{}‰..{}‰)",
                format_permille(entry.prob_permille),
                entry.range_start_permille,
                entry.range_end_permille
            ),
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(inner_w - 8.0),
            tokens.text_secondary,
            Align::Right,
        );
    }

    if prev.pool.len() > shown {
        let more_str = (prev.pool.len() - shown).to_string();
        out.styled_text(
            x,
            list_top + shown as f32 * row_pitch,
            tr_args("ui.enchant.reforge.more_entries", &[("count", &more_str)]),
            FONT_MICRO,
            FontStyle::Regular,
            Some(inner_w),
            tokens.text_secondary,
            Align::Left,
        );
    }
    if let Some(reason) = &prev.reject_reason {
        out.styled_text(
            x,
            preview_r.bottom() - 18.0,
            reason,
            FONT_MICRO,
            FontStyle::Regular,
            Some(inner_w),
            tokens.func_danger.fg,
            Align::Left,
        );
    }
}
