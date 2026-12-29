//! 右上角进度里程碑解锁弹窗：区分任务/目标/挑战三级框型、显示可选历练奖励并尊重减弱动效。

use super::theme_bridge::{mono_font, semibold_font, HudPalette};
use super::Overlay;
use egui::{Align2, Color32, FontId, LayerId, Order, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::i18n::tr;
use mw_ui::quests::AdvFrame;
use std::collections::VecDeque;

const MAX_VISIBLE: usize = 3;
const MAX_QUEUED: usize = 16;
const TOAST_TTL_SEC: f64 = 4.5;
const SLIDE_SEC: f64 = 0.35;

/// 单条待展示的进度解锁弹窗。
#[derive(Clone, Debug, PartialEq)]
pub struct AdvancementToast {
    /// 节点标题。
    pub title: String,
    /// 三级框型。
    pub frame: AdvFrame,
    /// 可选历练值奖励（0 时不显示徽章）。
    pub xp_reward: u64,
    /// 入队时刻（`Overlay::now` 秒）。
    pub born_at: f64,
}

/// 右上角进度解锁弹窗队列。
#[derive(Default)]
pub(super) struct AdvancementToastQueue {
    items: VecDeque<AdvancementToast>,
}

impl AdvancementToastQueue {
    pub(super) fn push(&mut self, mut toast: AdvancementToast) {
        if self.items.len() >= MAX_QUEUED {
            self.items.pop_front();
        }
        toast.born_at = toast.born_at.max(0.0);
        self.items.push_back(toast);
    }

    pub(super) fn prune(&mut self, now: f64) {
        self.items.retain(|t| now - t.born_at < TOAST_TTL_SEC);
    }

    pub(super) fn visible(&self) -> impl Iterator<Item = &AdvancementToast> {
        self.items.iter().take(MAX_VISIBLE)
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.items.len()
    }
}

/// 返回三级框型对应的主边框与强调色。
pub(super) fn frame_accent(frame: AdvFrame) -> Color32 {
    match frame {
        AdvFrame::Task => Color32::from_rgb(0x52, 0xb0, 0x76),
        AdvFrame::Goal => Color32::from_rgb(0x3b, 0xb8, 0xd8),
        AdvFrame::Challenge => Color32::from_rgb(0xe8, 0xb2, 0x3f),
    }
}

/// 返回三级框型弹窗顶部的翻译标签键。
pub(super) fn frame_toast_key(frame: AdvFrame) -> &'static str {
    match frame {
        AdvFrame::Task => "ui.adv.toast.task",
        AdvFrame::Goal => "ui.adv.toast.goal",
        AdvFrame::Challenge => "ui.adv.toast.challenge",
    }
}

impl Overlay {
    /// 推入一条进度里程碑解锁弹窗（由 `quest_link` 在收到新解锁节点时调用）。
    pub fn push_advancement_toast(&self, title: String, frame: AdvFrame, xp_reward: u64) {
        self.advancement_toasts.borrow_mut().push(AdvancementToast {
            title,
            frame,
            xp_reward,
            born_at: self.now,
        });
    }

    /// 在右上角绘制进度里程碑解锁弹窗堆栈（三级框型视觉区分，避让 HUD 其它元素）。
    pub(super) fn draw_advancement_toasts(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &HudPalette,
        reduced_motion: bool,
    ) {
        let now = self.now;
        let items: Vec<AdvancementToast> = {
            let mut q = self.advancement_toasts.borrow_mut();
            q.prune(now);
            q.visible().cloned().collect()
        };
        if items.is_empty() {
            return;
        }
        let layer = p
            .ctx()
            .layer_painter(LayerId::new(Order::Tooltip, "mw-adv-toast".into()));
        let screen = super::stage::from_layout(stage.screen());
        let card_w = (screen.width() - 32.0).clamp(180.0, 276.0);
        let card_h = 54.0;
        let gap = 6.0;
        let total_h = items.len() as f32 * card_h + items.len().saturating_sub(1) as f32 * gap;
        let want = Rect::from_min_size(
            Pos2::new(screen.right() - 12.0 - card_w, screen.top() + 12.0),
            egui::vec2(card_w, total_h),
        );
        let area = super::stage::from_layout(stage.place(
            "adv_toasts",
            Layer::Toast,
            super::stage::to_layout(want),
            Shift::Down,
        ));
        for (idx, item) in items.iter().enumerate() {
            let age = (now - item.born_at).max(0.0);
            let slide = if reduced_motion {
                0.0
            } else if age < SLIDE_SEC {
                let t = 1.0 - (age / SLIDE_SEC) as f32;
                t * t * (card_w + 18.0)
            } else if age > TOAST_TTL_SEC - SLIDE_SEC {
                let t = ((age - (TOAST_TTL_SEC - SLIDE_SEC)) / SLIDE_SEC) as f32;
                t * t * (card_w + 18.0)
            } else {
                0.0
            };
            let accent = frame_accent(item.frame);
            let y = area.top() + idx as f32 * (card_h + gap);
            let card = Rect::from_min_size(
                Pos2::new(area.left() + slide, y),
                egui::vec2(card_w, card_h),
            );
            draw_toast_card(&layer, pal, card, item, accent);
        }
    }
}

fn draw_toast_card(
    p: &Painter,
    pal: &HudPalette,
    card: Rect,
    item: &AdvancementToast,
    accent: Color32,
) {
    let bg = pal.surface_elevated.gamma_multiply(0.95);
    match item.frame {
        AdvFrame::Task => {
            p.rect_filled(card, pal.r2, bg);
            p.rect_stroke(card, pal.r2, Stroke::new(1.5, accent), StrokeKind::Inside);
        }
        AdvFrame::Goal => {
            p.rect_filled(card, pal.r1, bg);
            p.rect_stroke(card, pal.r1, Stroke::new(2.0, accent), StrokeKind::Inside);
            p.rect_stroke(
                card.shrink(3.5),
                pal.r1,
                Stroke::new(1.0, accent.gamma_multiply(0.7)),
                StrokeKind::Inside,
            );
        }
        AdvFrame::Challenge => {
            p.rect_filled(card, pal.r1, bg);
            p.rect_stroke(card, pal.r1, Stroke::new(2.5, accent), StrokeKind::Inside);
            p.rect_stroke(
                card.shrink(4.0),
                0.0,
                Stroke::new(1.0, accent),
                StrokeKind::Inside,
            );
        }
    }
    p.rect_filled(
        Rect::from_min_size(card.min, egui::vec2(5.0, card.height())),
        0.0,
        accent,
    );
    p.text(
        Pos2::new(card.left() + 14.0, card.top() + 10.0),
        Align2::LEFT_TOP,
        tr(frame_toast_key(item.frame)),
        semibold_font(p.ctx(), 11.5),
        accent,
    );
    if item.xp_reward > 0 {
        p.text(
            Pos2::new(card.right() - 10.0, card.top() + 11.0),
            Align2::RIGHT_TOP,
            format!("+{} XP", item.xp_reward),
            mono_font(10.5),
            accent,
        );
    }
    p.text(
        Pos2::new(card.left() + 14.0, card.top() + 29.0),
        Align2::LEFT_TOP,
        &item.title,
        FontId::proportional(13.0),
        pal.text_primary,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_caps_visible_and_expires_old_toasts() {
        let mut q = AdvancementToastQueue::default();
        for i in 0..5 {
            q.push(AdvancementToast {
                title: format!("n{i}"),
                frame: AdvFrame::Task,
                xp_reward: 10,
                born_at: i as f64,
            });
        }
        assert_eq!(q.visible().count(), MAX_VISIBLE);
        q.prune(4.6);
        assert_eq!(q.len(), 4);
        assert_ne!(frame_accent(AdvFrame::Task), frame_accent(AdvFrame::Goal));
        assert_ne!(
            frame_accent(AdvFrame::Goal),
            frame_accent(AdvFrame::Challenge)
        );
    }
}
