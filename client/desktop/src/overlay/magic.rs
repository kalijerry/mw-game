//! 魔法玩法包 HUD 进度卡片、失稳预警横幅与通关结算弹窗（复用 `mw_ui::VictoryOverlay`）。
//!
//! 仅消费只读 `mw_ui::magic_hud::MagicHudView` 与 `mw_play::MagicVictorySummary`，
//! 不触碰规则逻辑，也不改写 `mw-mod-magic` 状态。

use super::stage::{from_layout, to_layout};
use super::{HudInfo, Overlay};
use egui::{Id, LayerId, Order, Pos2, Rect, Vec2};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::magic_hud::{
    build_magic_victory_summary, draw_magic_hud_card, draw_magic_warp_banner, MagicHudView,
    MagicVictorySummaryInput, MagicWarpAlert,
};
use mw_ui::{DrawList, UiSound, VictoryAction, VictoryOverlay};
use mw_uipaint::{paint_with_skin, FlatIcons};
use std::path::Path;

const MAGIC_VICTORY_FILE: &str = "magic_victory.txt";

/// 读取存档目录中的「已弹过魔法通关结算」标记（缺失或异常视为 `false`）。
pub(super) fn load_victory_shown(files: Option<&Path>) -> bool {
    files
        .and_then(|dir| std::fs::read_to_string(dir.join(MAGIC_VICTORY_FILE)).ok())
        .is_some_and(|text| text.trim() == "1")
}

/// 将 `mw-play` 只读魔法进度快照转换为 `mw-ui` 展示视图。
pub(crate) fn hud_view(state: &mw_play::MagicHudState, collapsed: bool) -> Option<MagicHudView> {
    if !state.active() {
        return None;
    }
    let warp_alert = match state.warp_severity {
        mw_play::MagicWarpSeverity::Normal => MagicWarpAlert::Normal,
        mw_play::MagicWarpSeverity::Warn => MagicWarpAlert::Warn,
        mw_play::MagicWarpSeverity::Stop => MagicWarpAlert::Stop,
    };
    Some(MagicHudView {
        collapsed,
        field_pct: state.field_pct,
        field_low_threshold: state.field_low_threshold,
        research_done: state.research_done,
        research_total: state.research_total,
        surveyed_zones: state.surveyed_zones,
        surveyed_total: state.surveyed_total,
        crystal_infused: state.crystal_infused,
        life_core_tier: state.life_core_tier,
        life_core_tier_target: state.life_core_tier_target,
        high_rituals_done: state.high_rituals_done,
        high_rituals_target: state.high_rituals_target,
        milestones_done: state.milestones_done,
        milestones_total: state.milestones_total,
        stable_run_done: state.stable_run_done,
        warp_counter: state.warp_counter,
        warp_warn_at: state.warp_warn_at,
        warp_stop_at: state.warp_stop_at,
        warp_alert,
        victory_completed: state.victory_completed,
        victory_total: state.victory_total,
        victory_settled: state.victory_settled,
    })
}

fn new_list(look: mw_ui::skin::Look) -> DrawList {
    let mut list = DrawList::default();
    list.set_look(look);
    list.set_collect_semantics(crate::agent::active());
    list
}

impl Overlay {
    fn persist_magic_victory_shown(&self) {
        if let Some(dir) = self.files.as_deref() {
            let _ = std::fs::write(dir.join(MAGIC_VICTORY_FILE), "1");
        }
    }

    /// 当前是否打开了魔法主线通关结算浮层。
    pub fn magic_victory_open(&self) -> bool {
        self.magic_victory.borrow().is_some()
    }

    /// 打开魔法主线通关结算浮层（`VictoryTrack::Pack("magic")`）。
    pub fn open_magic_victory(&mut self, size: (f32, f32), summary: mw_play::MagicVictorySummary) {
        let data = build_magic_victory_summary(MagicVictorySummaryInput {
            settled_at_ms: summary.settled_at_ms,
            completed_count: summary.completed_count,
            total_count: summary.total_count,
            research_done: summary.research_done,
            research_total: summary.research_total,
            milestones_done: summary.milestones_done,
            milestones_total: summary.milestones_total,
        });
        *self.magic_victory.borrow_mut() = Some(VictoryOverlay::new(size, data));
    }

    /// 同步 `mw_play::MagicHudState` 中的通关结算触发标记，幂等弹出一次。
    pub fn sync_magic_victory(
        &mut self,
        state: &mut mw_play::MagicHudState,
        size: (f32, f32),
    ) -> bool {
        if self.magic_victory_shown {
            state.seed_victory_shown(true);
            return false;
        }
        let Some(summary) = state.take_victory_popup() else {
            return false;
        };
        self.magic_victory_shown = true;
        self.persist_magic_victory_shown();
        self.open_magic_victory(size, summary);
        true
    }

    /// 投递 `egui` 输入事件至魔法通关结算浮层；点击继续或返回标题后永久不再自动重弹。
    pub fn feed_magic_victory_egui(&mut self, events: &[egui::Event], time: f64, size: (f32, f32)) {
        let mut slot = self.magic_victory.borrow_mut();
        let Some(overlay) = slot.as_mut() else {
            return;
        };
        overlay.set_size(size);
        let mut tr = self.victory_translator.borrow_mut();
        tr.set_scale(1.0);
        tr.window_open = true;
        let ui_events = tr.translate(events, time, false);
        let mut close = false;
        for ev in ui_events {
            if let Some(action) = overlay.event(&ev) {
                if matches!(
                    action,
                    VictoryAction::ContinuePlay | VictoryAction::ReturnTitle
                ) {
                    self.magic_victory_shown = true;
                    self.persist_magic_victory_shown();
                    close = true;
                }
                *self.magic_victory_action.borrow_mut() = Some(action);
            }
        }
        if close {
            *slot = None;
        }
    }

    /// 取走魔法通关结算浮层产生的最新动作。
    pub fn take_magic_victory_action(&mut self) -> Option<VictoryAction> {
        self.magic_victory_action.borrow_mut().take()
    }

    /// 取走魔法通关结算浮层积攒的界面音效事件。
    pub fn take_magic_victory_sounds(&mut self) -> Vec<UiSound> {
        self.magic_victory
            .borrow_mut()
            .as_mut()
            .map(VictoryOverlay::take_sounds)
            .unwrap_or_default()
    }

    /// 在左侧避让既有 `Stage` 元素绘制魔法进度引导卡片。
    pub(super) fn draw_magic_hud(&self, ctx: &egui::Context, stage: &mut Stage, info: &HudInfo) {
        let Some(view) = info.magic.as_ref() else {
            return;
        };
        let screen = from_layout(stage.screen());
        if screen.width() < 160.0 || screen.height() < 100.0 {
            return;
        }
        let max_w = super::goal::goal_wrap_width(stage, 12.0, 320.0);
        let top = stage
            .entries()
            .iter()
            .filter(|e| matches!(e.id, "fps" | "mainline_act" | "goal_title" | "goal_hint"))
            .map(|e| e.rect.bottom() + 6.0)
            .fold(12.0_f32, f32::max);
        let mut measure_list = new_list(info.look);
        let Some(est) = draw_magic_hud_card(&mut measure_list, (12.0, top), max_w, view) else {
            return;
        };
        let want = Rect::from_min_size(Pos2::new(est.x, est.y), Vec2::new(est.w, est.h));
        let placed =
            from_layout(stage.place("magic_hud", Layer::Hud, to_layout(want), Shift::Down));
        let mut list = new_list(info.look);
        if draw_magic_hud_card(
            &mut list,
            (placed.left(), placed.top()),
            placed.width(),
            view,
        )
        .is_none()
        {
            return;
        }
        if !self.victory_open() && !self.magic_victory_open() {
            crate::agent::append_ui_snapshot(&list, 1.0);
        }
        let layer = LayerId::new(Order::Foreground, Id::new("mw-magic-hud"));
        paint_with_skin(
            &ctx.layer_painter(layer),
            &list,
            1.0,
            Vec2::ZERO,
            &FlatIcons,
            info.skin.as_deref(),
        );
    }

    /// 失稳预警、停机或谐场低于阈值时，在顶部居中避让既有元素绘制预警横幅。
    pub(super) fn draw_magic_warp_banner(
        &self,
        ctx: &egui::Context,
        stage: &mut Stage,
        info: &HudInfo,
    ) {
        let Some(view) = info.magic.as_ref().filter(|v| v.banner_text().is_some()) else {
            return;
        };
        let screen = from_layout(stage.screen());
        if screen.width() < 180.0 || screen.height() < 80.0 {
            return;
        }
        let max_w = (screen.width() - 32.0).clamp(160.0, 420.0);
        let mut measure_list = new_list(info.look);
        let Some(est) =
            draw_magic_warp_banner(&mut measure_list, screen.center().x, 10.0, max_w, view)
        else {
            return;
        };
        let want = Rect::from_min_size(Pos2::new(est.x, est.y), Vec2::new(est.w, est.h));
        let placed = from_layout(stage.place(
            "magic_warp_banner",
            Layer::Info,
            to_layout(want),
            Shift::Down,
        ));
        let mut list = new_list(info.look);
        if draw_magic_warp_banner(
            &mut list,
            placed.center().x,
            placed.top(),
            placed.width(),
            view,
        )
        .is_none()
        {
            return;
        }
        if !self.victory_open() && !self.magic_victory_open() {
            crate::agent::append_ui_snapshot(&list, 1.0);
        }
        let layer = LayerId::new(Order::Foreground, Id::new("mw-magic-warp-banner"));
        paint_with_skin(
            &ctx.layer_painter(layer),
            &list,
            1.0,
            Vec2::ZERO,
            &FlatIcons,
            info.skin.as_deref(),
        );
    }

    /// 绘制魔法主线通关结算浮层并写入语义快照。
    pub(super) fn draw_magic_victory(&self, ctx: &egui::Context, info: &HudInfo) {
        let mut slot = self.magic_victory.borrow_mut();
        let Some(overlay) = slot.as_mut() else {
            return;
        };
        let screen = ctx.content_rect();
        overlay.set_size((screen.width(), screen.height()));
        let mut list = new_list(info.look);
        overlay.draw(&mut list, info.reduced_motion);
        drop(slot);
        crate::agent::set_ui_snapshot(&list, 1.0);
        let layer = LayerId::new(Order::Foreground, Id::new("mw-magic-victory-modal"));
        paint_with_skin(
            &ctx.layer_painter(layer),
            &list,
            1.0,
            Vec2::ZERO,
            &FlatIcons,
            info.skin.as_deref(),
        );
    }
}
