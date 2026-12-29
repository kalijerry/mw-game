//! 左上角的开局目标提示。进度存在世界目录的 `first_line.txt`，只在生存模式显示。

use super::hud::HudInfo;
use super::stage::to_layout;
use super::theme_bridge::{paint_hud_panel, paint_hud_skin, semibold_font, HudPalette};
use super::Overlay;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect};
use mw_hudlayout::{Layer, Stage};
use mw_play::first_line::{FirstLine, FIRST_LINE_STEPS};
use mw_ui::i18n::{tr, tr_args};
use std::path::Path;

const FILE: &str = "first_line.txt";
/// HUD 标签外边距（文字与描边之间的留白）。
pub(super) const LABEL_PAD: egui::Vec2 = egui::vec2(6., 2.);

/// 统一 E1 轻盈透视层 HUD 底板（跟随暗色「暮锻」/浅色「瓷昼」/经典外观切换）。
pub(super) fn paint_chip(p: &Painter, outer: Rect, pal: &HudPalette, accent: bool) {
    let bar = accent.then_some(pal.accent);
    paint_hud_panel(p, outer, pal, pal.r1, bar);
}

/// 带左侧功能色强调条的 HUD 标签（用于通知与目标标题）。
pub(super) fn label_accent(
    p: &Painter,
    pal: &HudPalette,
    at: Pos2,
    anchor: Align2,
    text: &str,
    size: f32,
    color: Color32,
) -> Rect {
    let galley = p.layout_no_wrap(text.to_string(), semibold_font(p.ctx(), size), color);
    let rect = anchor.anchor_size(at, galley.size());
    paint_hud_panel(p, rect.expand2(LABEL_PAD), pal, pal.r1, Some(color));
    p.galley(rect.min, galley, color);
    rect
}

/// 计算左上角目标/试玩卡片的最大折行宽度：避开准星中心区与右侧已占元素。
pub(super) fn goal_wrap_width(stage: &Stage, text_left: f32, max_w: f32) -> f32 {
    let screen = super::stage::from_layout(stage.screen());
    let mut right_limit = screen.right() - 12.;
    if screen.width() > 0. {
        right_limit = right_limit.min(screen.center().x - super::stage::CROSSHAIR_HALF);
    }
    for e in stage.entries() {
        if matches!(
            e.id,
            "minimap" | "coords" | "clock" | "net_badge" | "probe_panel"
        ) && e.rect.x > screen.center().x
        {
            right_limit = right_limit.min(e.rect.x - 8.);
        }
    }
    (right_limit - text_left - LABEL_PAD.x).min(max_w).max(1.)
}

/// 绘制左上角标题 + 折行正文卡片，并向 `Stage` 登记占位矩形。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_goal_card(
    p: &Painter,
    stage: &mut Stage,
    pal: &HudPalette,
    skin: Option<&mw_uipaint::GuiSkin>,
    ids: (&'static str, &'static str),
    title: &str,
    body: &str,
    max_w: f32,
) -> Option<(Rect, Rect)> {
    let screen = super::stage::from_layout(stage.screen());
    if screen.width() < 80. || screen.height() < 60. {
        return None;
    }
    let text_left = 12.;
    let wrap_w = goal_wrap_width(stage, text_left, max_w);
    let top = stage
        .entries()
        .iter()
        .find(|e| e.id == "fps")
        .map_or(12. - LABEL_PAD.y, |e| e.rect.bottom() + 4.);

    let title_galley = p.layout(
        title.to_string(),
        semibold_font(p.ctx(), 14.5),
        pal.accent,
        wrap_w,
    );
    let title_at = Pos2::new(text_left, top + LABEL_PAD.y);
    let title_outer = Rect::from_min_size(title_at, title_galley.size()).expand2(LABEL_PAD);
    paint_hud_skin(
        p,
        title_outer,
        pal,
        skin,
        "panel_hud",
        pal.r1,
        Some(pal.accent),
    );
    p.galley(title_at, title_galley, pal.accent);
    stage.reserve(ids.0, Layer::Hud, to_layout(title_outer));

    let body_galley = p.layout(
        body.to_string(),
        FontId::proportional(13.5),
        pal.text_primary,
        wrap_w,
    );
    let body_at = Pos2::new(text_left, title_outer.bottom() + 3. + LABEL_PAD.y);
    let body_outer = Rect::from_min_size(body_at, body_galley.size()).expand2(LABEL_PAD);
    paint_hud_skin(p, body_outer, pal, skin, "panel_hud", pal.r1, None);
    p.galley(body_at, body_galley, pal.text_primary);
    stage.reserve(ids.1, Layer::Hud, to_layout(body_outer));
    Some((title_outer, body_outer))
}

pub(super) fn load(world: Option<&Path>) -> FirstLine {
    world
        .and_then(|w| std::fs::read_to_string(w.join(FILE)).ok())
        .map_or_else(FirstLine::default, |t| FirstLine::from_text(&t))
}

impl Overlay {
    /// 按背包和产线现状推进目标，有变化就写盘。
    pub fn update_goal(&mut self, has: impl Fn(&str) -> bool, running: impl FnOnce() -> bool) {
        let before = self.goal;
        let Some(step) = before.current() else { return };
        self.goal.note_items(has);
        if step + 1 == FIRST_LINE_STEPS && running() {
            self.goal.note_running();
        }
        if self.goal != before {
            if let Some(w) = self.files.as_deref() {
                let _ = std::fs::write(w.join(FILE), self.goal.to_text());
            }
        }
    }

    /// 左上角换成试玩场景的提示，不再显示开局目标。
    #[cfg(feature = "trials")]
    pub fn show_trial(&mut self, id: &'static str, note: Option<String>) {
        self.trial = Some((id, note));
    }

    fn draw_trial(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &HudPalette,
        skin: Option<&mw_uipaint::GuiSkin>,
        id: &str,
        note: Option<&str>,
    ) {
        let name = tr(&format!("ui.trial.{id}.name"));
        let title = format!("{} · {name}", tr("desk.trial.label"));
        let mut hint = tr(&format!("ui.trial.{id}.hint"));
        if let Some(note) = note {
            hint = format!("{note}\n{hint}");
        }
        draw_goal_card(
            p,
            stage,
            pal,
            skin,
            ("trial_title", "trial_body"),
            &title,
            &hint,
            360.,
        );
    }

    /// 当前是否由左上角 `draw_goal` 承载任务书卡片（避免与 `mw-ui` 追踪条重复绘制）。
    pub(crate) fn shows_quest_goal(&self, info: &HudInfo) -> bool {
        !self.window_open
            && self.trial.is_none()
            && !self.debug
            && !info.pure_base
            && !info.creative
            && info.quest_goal.is_some()
    }

    pub(super) fn draw_goal(
        &self,
        ctx: &egui::Context,
        p: &Painter,
        stage: &mut Stage,
        pal: &HudPalette,
        info: &HudInfo,
    ) {
        if self.window_open {
            return;
        }
        if let Some((id, note)) = &self.trial {
            if !self.debug {
                self.draw_trial(p, stage, pal, info.skin.as_deref(), id, note.as_deref());
            }
            return;
        }
        if info.pure_base {
            if let Some(view) = info
                .mainline
                .as_ref()
                .filter(|_| !info.creative && !self.debug)
            {
                self.draw_mainline_act(ctx, stage, info, view);
            }
            return;
        }
        if let Some(goal) = info
            .quest_goal
            .as_ref()
            .filter(|_| !info.creative && !self.debug)
        {
            draw_goal_card(
                p,
                stage,
                pal,
                info.skin.as_deref(),
                ("goal_title", "goal_body"),
                &goal.title,
                &goal.body,
                400.,
            );
            return;
        }
        let Some((title, body)) = self.goal_text(info.creative) else {
            return;
        };
        draw_goal_card(
            p,
            stage,
            pal,
            info.skin.as_deref(),
            ("goal_title", "goal_body"),
            &title,
            &body,
            400.,
        );
    }

    /// 加载页预排字形和局内绘制都读取当前目标，不推进进度。
    pub(crate) fn goal_text(&self, creative: bool) -> Option<(String, String)> {
        let step = self
            .goal
            .current()
            .filter(|_| !creative && !self.debug && !self.quests_only)?;
        const KEYS: [&str; FIRST_LINE_STEPS] = [
            "desk.goal.bench",
            "desk.goal.pick",
            "desk.goal.chest",
            "desk.goal.furnace",
            "desk.goal.copper_pick",
            "desk.goal.iron",
            "desk.goal.power",
            "desk.goal.crusher",
            "desk.goal.pipes",
            "desk.goal.line",
        ];
        let (n, total) = ((step + 1).to_string(), FIRST_LINE_STEPS.to_string());
        let title = tr_args("desk.goal.title", &[("n", &n), ("total", &total)]);
        Some((title, tr(KEYS[step])))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests_stage::empty_info;
    use super::*;

    #[test]
    fn pure_base_mainline_act_hidden_in_creative_mode() {
        let ctx = egui::Context::default();
        let pal = HudPalette::for_look(mw_ui::skin::Look::Dark);
        let mut info = empty_info(mw_ui::skin::Look::Dark);
        info.pure_base = true;
        info.creative = true;
        info.mainline = Some(mw_ui::mainline::MainlineHudView {
            act: 2,
            ..Default::default()
        });
        let o = Overlay::new(None);
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |root| {
            let p = root
                .ctx()
                .layer_painter(egui::LayerId::new(egui::Order::Foreground, "goal".into()));
            let mut stage = Stage::new(to_layout(screen), 4.0);
            o.draw_goal(root.ctx(), &p, &mut stage, &pal, &info);
            assert!(stage.entries().iter().all(|e| e.id != "mainline_act"));
        });
    }
}
