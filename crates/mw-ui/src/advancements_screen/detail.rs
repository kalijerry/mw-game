//! 进度里程碑树选中节点详情卡绘制。

use super::draw::COLOR_TASK_DONE;
use super::AdvancementsScreen;
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::i18n::tr;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION};
use crate::widgets::bar;

impl AdvancementsScreen {
    pub(super) fn draw_detail(&self, out: &mut DrawList, panel: Rect, canvas: Rect) {
        let tokens = out.look.tokens();
        let box_r = Rect::new(
            panel.x + 12.0,
            canvas.bottom() + 8.0,
            panel.w - 24.0,
            (panel.bottom() - canvas.bottom() - 18.0).max(56.0),
        );
        out.fill_rounded(
            box_r,
            Radius::R2.corners(),
            tokens.surface_elevated.with_alpha(238),
        );
        out.frame_rounded(box_r, Radius::R2.corners(), tokens.border_default, 1.0);
        let Some(node) = self.selected.as_deref().and_then(|id| self.tree.get(id)) else {
            return;
        };
        let frame_label = tr(node.frame.label_key());
        let title_line = format!("[{frame_label}] {}", node.title.get(&self.lang));
        out.styled_text(
            box_r.x + 12.0,
            box_r.y + 8.0,
            title_line,
            FONT_BODY,
            FontStyle::Semibold,
            Some((box_r.w - 180.0).max(120.0)),
            tokens.text_primary,
            Align::Left,
        );
        let count = self.progress.count(&node.id).min(node.target);
        let status_key = if self.progress.is_unlocked(&node.id) {
            "ui.adv.status.done"
        } else if self.progress.parent_met(node) {
            "ui.adv.status.open"
        } else {
            "ui.adv.status.locked"
        };
        let right_info = if node.xp_reward > 0 {
            format!("{} | +{} XP", tr(status_key), node.xp_reward)
        } else {
            tr(status_key)
        };
        out.styled_text(
            box_r.right() - 12.0,
            box_r.y + 8.0,
            right_info,
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(180.0),
            tokens.text_secondary,
            Align::Right,
        );
        out.styled_text(
            box_r.x + 12.0,
            box_r.y + 30.0,
            node.desc.get(&self.lang).to_owned(),
            FONT_CAPTION,
            FontStyle::Regular,
            Some((box_r.w - 24.0).max(120.0)),
            tokens.text_secondary,
            Align::Left,
        );
        let bar_r = Rect::new(
            box_r.x + 12.0,
            box_r.bottom() - 18.0,
            (box_r.w - 140.0).max(60.0),
            8.0,
        );
        let frac = (count as f32 / node.target.max(1) as f32).clamp(0.0, 1.0);
        bar(out, bar_r, frac, COLOR_TASK_DONE);
        out.styled_text(
            box_r.right() - 12.0,
            box_r.bottom() - 20.0,
            format!("{count} / {}", node.target),
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(110.0),
            tokens.text_primary,
            Align::Right,
        );
    }
}
