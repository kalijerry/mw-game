//! 战斗玩法包通关结算浮层与试炼波次/首领 HUD 挂接。
//!
//! 复用 [`mw_ui::VictoryOverlay`]（[`mw_ui::VictoryTrack::Pack("combat")`]）与
//! [`mw_ui::combat_hud`] 纯展示组件；按 `run_id` 幂等弹窗，玩家选择
//! `ContinuePlay` 或 `ReturnTitle` 后同场次不再重复弹出。

use super::stage::{from_layout, to_layout};
use super::{HudInfo, Overlay};
use egui::{Id, LayerId, Order, Pos2, Rect, Vec2};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::combat_hud::{
    build_combat_victory_summary, draw_boss_banner, draw_wave_banner, CombatBannerView,
    CombatBossView,
};
use mw_ui::{DrawList, UiSound, VictoryAction, VictoryOverlay};
use mw_uipaint::{paint_with_skin, FlatIcons};
use std::collections::BTreeSet;

/// 战斗通关结算浮层状态（按 `run_id` 幂等去重）。
#[derive(Default)]
pub(super) struct CombatVictoryState {
    overlay: Option<VictoryOverlay>,
    #[cfg_attr(not(test), allow(dead_code))]
    shown_runs: BTreeSet<u64>,
    #[cfg_attr(not(test), allow(dead_code))]
    action: Option<VictoryAction>,
    #[cfg_attr(not(test), allow(dead_code))]
    sounds: Vec<UiSound>,
}

impl CombatVictoryState {
    pub(super) fn is_open(&self) -> bool {
        self.overlay.is_some()
    }
}

/// 在顶部居中绘制防线试炼准备/波次横幅或首领阶段血条，并写入语义快照。
pub(super) fn draw_trial_banner(
    ctx: &egui::Context,
    stage: &mut Stage,
    info: &HudInfo,
    trial: &mw_play::TrialHudPhase,
) {
    let screen = from_layout(stage.screen());
    if screen.width() < 180.0 || screen.height() < 80.0 {
        return;
    }
    let (h, id) = match trial {
        mw_play::TrialHudPhase::Prep { .. } | mw_play::TrialHudPhase::Wave { .. } => {
            (36.0, "combat_wave_banner")
        }
        mw_play::TrialHudPhase::Boss { .. } => (50.0, "combat_boss_bar"),
    };
    let w = (screen.width() - 32.0).clamp(180.0, 340.0);
    let want = Rect::from_min_size(
        Pos2::new(((screen.width() - w) * 0.5).floor(), 10.0),
        Vec2::new(w, h),
    );
    let placed = from_layout(stage.place(id, Layer::Info, to_layout(want), Shift::Down));
    let mut list = new_list(info.look);
    let drawn = match trial {
        mw_play::TrialHudPhase::Prep { remaining_ms } => draw_wave_banner(
            &mut list,
            placed.center().x,
            placed.top(),
            placed.width(),
            &CombatBannerView {
                prep_remaining_ms: Some(*remaining_ms),
                ..Default::default()
            },
        ),
        mw_play::TrialHudPhase::Wave {
            index,
            total,
            remaining_ms,
        } => draw_wave_banner(
            &mut list,
            placed.center().x,
            placed.top(),
            placed.width(),
            &CombatBannerView {
                wave: Some((*index, *total, *remaining_ms)),
                ..Default::default()
            },
        ),
        mw_play::TrialHudPhase::Boss {
            phase,
            hp,
            max_hp,
            affixes,
            enrage_remaining_ms,
        } => draw_boss_banner(
            &mut list,
            placed.center().x,
            placed.top(),
            placed.width(),
            &CombatBossView {
                phase: *phase,
                hp: *hp,
                max_hp: *max_hp,
                affixes: affixes.clone(),
                enrage_remaining_ms: *enrage_remaining_ms,
            },
        ),
    };
    if drawn.is_none() {
        return;
    }
    crate::agent::append_ui_snapshot(&list, 1.0);
    let layer = LayerId::new(Order::Foreground, Id::new("mw-combat-trial-banner"));
    paint_with_skin(
        &ctx.layer_painter(layer),
        &list,
        1.0,
        Vec2::ZERO,
        &FlatIcons,
        info.skin.as_deref(),
    );
}

impl Overlay {
    /// 当前是否打开了战斗试炼通关结算浮层。
    pub fn combat_victory_open(&self) -> bool {
        self.combat_victory.borrow().is_open()
    }

    /// 幂等打开战斗试炼通关结算浮层；同一 `run_id` 已弹过时返回 `false` 不重复弹窗。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn open_combat_victory(
        &mut self,
        size: (f32, f32),
        summary: mw_play::CombatVictorySummary,
    ) -> bool {
        let mut st = self.combat_victory.borrow_mut();
        if !st.shown_runs.insert(summary.run_id) {
            return false;
        }
        let data = build_combat_victory_summary(
            summary.run_id,
            summary.first_clear,
            summary.cleared_at_ms,
            summary.kills,
            summary.reward_items,
        );
        st.overlay = Some(VictoryOverlay::new(size, data));
        true
    }

    /// 同步 `VoxelGame` 中的战斗试炼通关摘要；首次触发弹窗时返回 `true`。
    #[allow(dead_code)]
    pub fn sync_combat_victory(&mut self, game: &mw_play::VoxelGame, size: (f32, f32)) -> bool {
        let Some(summary) = game.combat_victory_summary() else {
            return false;
        };
        self.open_combat_victory(size, summary)
    }

    /// 投递 `egui` 输入事件至战斗通关结算浮层。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn feed_combat_victory_egui(
        &mut self,
        events: &[egui::Event],
        time: f64,
        size: (f32, f32),
    ) {
        if !self.combat_victory_open() {
            return;
        }
        let mut tr = self.victory_translator.borrow_mut();
        tr.set_scale(1.0);
        tr.window_open = true;
        let ui_events = tr.translate(events, time, false);
        drop(tr);

        let mut st = self.combat_victory.borrow_mut();
        let Some(overlay) = st.overlay.as_mut() else {
            return;
        };
        overlay.set_size(size);
        let mut close = false;
        let mut new_sounds = Vec::new();
        let mut new_action = None;
        for ev in ui_events {
            if let Some(action) = overlay.event(&ev) {
                new_sounds.extend(overlay.take_sounds());
                if matches!(
                    action,
                    VictoryAction::ContinuePlay | VictoryAction::ReturnTitle
                ) {
                    close = true;
                }
                new_action = Some(action);
            }
        }
        st.sounds.extend(new_sounds);
        if let Some(action) = new_action {
            st.action = Some(action);
        }
        if close {
            st.overlay = None;
        }
    }

    /// 取走战斗通关结算浮层产生的最新动作。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn take_combat_victory_action(&mut self) -> Option<VictoryAction> {
        self.combat_victory.borrow_mut().action.take()
    }

    /// 取走战斗通关结算浮层积攒的界面音效。
    #[allow(dead_code)]
    pub fn take_combat_victory_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.combat_victory.borrow_mut().sounds)
    }

    /// 绘制战斗通关结算浮层并写入 `mw-agent` 语义快照。
    pub(super) fn draw_combat_victory(&self, ctx: &egui::Context, info: &HudInfo) {
        let mut st = self.combat_victory.borrow_mut();
        let Some(overlay) = st.overlay.as_mut() else {
            return;
        };
        let screen = ctx.content_rect();
        overlay.set_size((screen.width(), screen.height()));
        let mut list = new_list(info.look);
        overlay.draw(&mut list, info.reduced_motion);
        drop(st);
        crate::agent::set_ui_snapshot(&list, 1.0);
        let layer = LayerId::new(Order::Foreground, Id::new("mw-combat-victory-modal"));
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

fn new_list(look: mw_ui::skin::Look) -> DrawList {
    let mut list = DrawList::default();
    list.set_look(look);
    list.set_collect_semantics(crate::agent::active());
    list
}
