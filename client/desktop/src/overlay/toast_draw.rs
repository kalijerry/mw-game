//! 语义 Toast 堆栈（最多 3 条 + `+N` 余量角标）与独立时间暂停常驻徽章绘制。

use super::hud::HudInfo;
use super::theme_bridge::{mono_font, paint_hud_skin, semibold_font, HudPalette};
use egui::{Align2, FontId, LayerId, Order, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::NoticeLevel;

/// 绘制多条堆叠语义 Toast 与独立时间暂停徽章。
/// `over_window`：有窗口开着时提到屏幕顶端、画在窗口之上，免得被背包盖住。
pub(super) fn draw_toasts(
    p: &Painter,
    stage: &mut Stage,
    pal: &HudPalette,
    info: &HudInfo,
    over_window: bool,
) {
    let top_layer;
    let p = if over_window {
        let id = LayerId::new(Order::Tooltip, "mw-toast".into());
        top_layer = p.ctx().layer_painter(id);
        &top_layer
    } else {
        p
    };
    let screen = super::stage::from_layout(stage.screen());
    if !info.toasts.is_empty() {
        let gap = 4.0;
        let max_w = (screen.width() - 32.0).clamp(140.0, 420.0);
        // 长句折行，卡片高度跟着文字走。
        let cards: Vec<_> = info
            .toasts
            .iter()
            .take(3)
            .map(|item| {
                let text = if item.count > 1 {
                    format!("{} ×{}", item.text, item.count)
                } else {
                    item.text.clone()
                };
                let fg = pal.text_primary.gamma_multiply(item.alpha.clamp(0.0, 1.0));
                let font = FontId::proportional(13.0);
                let galley = p.layout(text, font, fg, max_w - 20.0);
                (item, (galley.size().y + 12.0).max(28.0), galley, fg)
            })
            .collect();
        let extra = if info.toast_queued > 0 { 20.0 } else { 0.0 };
        let gaps = cards.len().saturating_sub(1) as f32 * gap;
        let total_h = cards.iter().map(|c| c.1).sum::<f32>() + gaps + extra;
        let (top, shift) = if over_window {
            (screen.top() + 36.0, Shift::Down)
        } else {
            (screen.bottom() - 96.0 - total_h, Shift::Up)
        };
        let want = Rect::from_min_size(
            Pos2::new((screen.center().x - max_w * 0.5).floor(), top),
            egui::vec2(max_w, total_h),
        );
        let area = super::stage::from_layout(stage.place(
            "notice",
            Layer::Toast,
            super::stage::to_layout(want),
            shift,
        ));
        let mut y = area.top();
        for (item, card_h, galley, fg) in cards {
            let a = item.alpha.clamp(0.0, 1.0);
            if a <= 0.01 {
                continue;
            }
            let bar_c = match item.level {
                NoticeLevel::Info => pal.fluid,
                NoticeLevel::Success => pal.logistics,
                NoticeLevel::Warning => pal.power,
                NoticeLevel::Error => pal.danger,
            };
            let card = Rect::from_min_size(
                Pos2::new(area.left() + item.offset_x, y),
                egui::vec2(max_w, card_h),
            );
            paint_hud_skin(
                p,
                card,
                pal,
                info.skin.as_deref(),
                "toast_frame",
                pal.r2,
                Some(bar_c),
            );
            let at = card.left() + 10.0;
            p.galley(
                Pos2::new(at, card.center().y - galley.size().y * 0.5),
                galley,
                fg,
            );
            y += card_h + gap;
        }
        if info.toast_queued > 0 {
            let badge =
                Rect::from_min_size(Pos2::new(area.right() - 38.0, y), egui::vec2(38.0, 17.0));
            p.rect_filled(badge, pal.r2, pal.surface_elevated);
            p.rect_stroke(
                badge,
                pal.r2,
                Stroke::new(1.0, pal.accent),
                StrokeKind::Inside,
            );
            p.text(
                badge.center(),
                Align2::CENTER_CENTER,
                format!("+{}", info.toast_queued),
                mono_font(10.5),
                pal.accent,
            );
        }
    } else if let Some(n) = info.notice {
        let at = Pos2::new(screen.center().x, screen.bottom() - 100.);
        let (at, anchor) = super::stage::placed(
            p,
            stage,
            "notice",
            Layer::Toast,
            at,
            Align2::CENTER_BOTTOM,
            n,
            15.,
        );
        super::goal::label_accent(p, pal, at, anchor, n, 15., pal.accent);
    }
    if let Some(frozen) = info.frozen_badge {
        let g = p.layout_no_wrap(frozen.to_owned(), semibold_font(p.ctx(), 11.5), pal.power);
        let want = Rect::from_min_size(
            Pos2::new(
                screen.center().x - g.size().x * 0.5 - 8.0,
                screen.top() + 12.0,
            ),
            egui::vec2(g.size().x + 16.0, g.size().y + 6.0),
        );
        let r = super::stage::from_layout(stage.place(
            "frozen_badge",
            Layer::Info,
            super::stage::to_layout(want),
            Shift::Down,
        ));
        paint_hud_skin(
            p,
            r,
            pal,
            info.skin.as_deref(),
            "panel_hud",
            pal.r1,
            Some(pal.power),
        );
        p.galley(Pos2::new(r.left() + 8.0, r.top() + 3.0), g, pal.power);
    }
}
