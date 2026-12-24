//! 屏显备料追踪清单 HUD 绘制：半透明底板、进度条、色盲友好完成勾号与备料完成高亮。

use mw_items::{BookmarkStore, PlayerInv};

use super::{
    collect_tracked, group_height, place_tracker, HudTrackerConfig, TrackedGroup, TrackedRow,
    HEADER_H, PAD, PANEL_W, ROW_H,
};
use crate::draw::{Align, Color, DrawList, Rect};
use crate::theme::{
    ACCENT, CYAN, GOOD, PANEL, PANEL_EDGE, PANEL_LIGHT, TEXT, TEXT_DIM, TEXT_SIZE, WARN,
};
use crate::ui::Data;

/// 在 HUD 上绘制备料追踪清单，返回实际占用的屏幕外框。
#[allow(clippy::too_many_arguments)]
pub fn draw(
    data: &Data,
    player: &PlayerInv,
    bookmarks: &BookmarkStore,
    config: &HudTrackerConfig,
    size: (f32, f32),
    survival: bool,
    avoid: &[Rect],
    out: &mut DrawList,
) -> Option<Rect> {
    let groups = collect_tracked(data, player, bookmarks, config);
    if groups.is_empty() {
        return None;
    }
    let total_h = groups
        .iter()
        .map(|g| group_height(g, config.collapsed))
        .sum::<f32>()
        + groups.len().saturating_sub(1) as f32 * 6.0;
    let outer = place_tracker(size, PANEL_W, total_h, survival, avoid)?;
    let mut y = outer.y;
    for g in &groups {
        let gh = group_height(g, config.collapsed).min(outer.bottom() - y);
        if gh < HEADER_H {
            break;
        }
        draw_card(
            data,
            g,
            Rect::new(outer.x, y, outer.w, gh),
            config.collapsed,
            out,
        );
        y += gh + 6.0;
    }
    Some(outer)
}

fn draw_card(data: &Data, g: &TrackedGroup, card: Rect, collapsed: bool, out: &mut DrawList) {
    let accent = if g.all_ready { GOOD } else { CYAN };
    out.skin("panel_hud", card, |out| {
        out.fill(card, PANEL.with_alpha(206));
        out.frame(card, if g.all_ready { GOOD } else { PANEL_EDGE }, 1.0);
    });
    out.fill(Rect::new(card.x, card.y, 2.0, card.h), accent);
    let hy = card.y + PAD;
    let status = if g.all_ready {
        format!("✓ {}/{}", g.done_rows, g.total_rows)
    } else {
        format!("{}/{}", g.done_rows, g.total_rows)
    };
    out.text(
        card.right() - PAD,
        hy + 2.0,
        status,
        TEXT_SIZE - 2.0,
        if g.all_ready { GOOD } else { TEXT_DIM },
        Align::Right,
    );
    let title = crate::bookmark_rail::truncate_text(&format!("⛓ {}", g.title), card.w - 64.0);
    out.text(
        card.x + PAD + 3.0,
        hy + 2.0,
        title,
        TEXT_SIZE - 1.0,
        if g.all_ready { GOOD } else { ACCENT },
        Align::Left,
    );
    if collapsed {
        return;
    }
    let mut ry = hy + HEADER_H;
    for row in &g.rows {
        if ry + ROW_H > card.bottom() {
            break;
        }
        draw_row(data, row, card, ry, out);
        ry += ROW_H;
    }
    if g.hidden_overflow > 0 && ry + 14.0 <= card.bottom() {
        let more = crate::i18n::tr_args(
            "ui.hud.tracker.more",
            &[("n", &g.hidden_overflow.to_string())],
        );
        out.text(
            card.x + PAD + 3.0,
            ry + 2.0,
            more,
            TEXT_SIZE - 2.0,
            TEXT_DIM,
            Align::Left,
        );
        ry += ROW_H;
    }
    if g.all_ready && ry + 14.0 <= card.bottom() {
        let ready = format!("✓ {}", crate::i18n::tr("ui.hud.tracker.ready"));
        out.text(
            card.x + card.w * 0.5,
            ry + 2.0,
            ready,
            TEXT_SIZE - 1.0,
            GOOD,
            Align::Center,
        );
    }
}

fn draw_row(data: &Data, row: &TrackedRow, card: Rect, y: f32, out: &mut DrawList) {
    let left = card.x + PAD + 3.0;
    let icon_w = if let Some(id) = row.item_id {
        out.item(
            Rect::new(left, y + 1.0, 12.0, 12.0),
            id,
            Color::rgb(data.items.get(id).color),
        );
        15.0
    } else {
        0.0
    };
    let (cnt, color) = if row.done {
        (format!("✓ {}/{}", row.have.min(row.need), row.need), GOOD)
    } else {
        (
            format!("{}/{}", row.have, row.need),
            if row.have > 0 { TEXT } else { WARN },
        )
    };
    out.text(
        card.right() - PAD,
        y + 1.0,
        cnt,
        TEXT_SIZE - 2.0,
        color,
        Align::Right,
    );
    let label = crate::bookmark_rail::truncate_text(&row.name, card.w - icon_w - 78.0);
    out.text(
        left + icon_w,
        y + 1.0,
        label,
        TEXT_SIZE - 2.0,
        if row.done { GOOD } else { TEXT },
        Align::Left,
    );
    let bar = Rect::new(left, y + ROW_H - 6.0, card.w - PAD * 2.0 - 3.0, 4.0);
    out.skin("bar_bg", bar, |out| {
        out.fill(bar, PANEL_LIGHT);
    });
    let frac = if row.need == 0 {
        1.0
    } else {
        (row.have as f32 / row.need as f32).clamp(0.0, 1.0)
    };
    if frac > 0.0 {
        let fc = if row.done {
            GOOD
        } else if row.have > 0 {
            CYAN
        } else {
            WARN
        };
        out.fill(Rect::new(bar.x, bar.y, (bar.w * frac).max(2.0), bar.h), fc);
    }
}
