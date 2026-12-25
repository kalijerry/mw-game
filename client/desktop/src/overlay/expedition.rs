//! 废城探险任务追踪 HUD、返回报告视图与通关结算弹窗在桌面叠加层中的挂接。
//!
//! 只读消费 `mw_play::ExpeditionHudState` 渲染 `mw_ui::expedition` 与共享的
//! `mw_ui::VictoryOverlay`（`VictoryTrack::Pack("expedition")`）；不自行推算通关判定。

use super::stage::{from_layout, to_layout};
use super::{HudInfo, Overlay};
use egui::{Id, LayerId, Order, Pos2, Rect, Vec2};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::expedition::{
    build_expedition_victory_summary, draw_return_report, draw_tracker_card, ExpeditionHudView,
    ExpeditionOrderRow, ExpeditionOrderView, ExpeditionPowerPriority, ExpeditionReturnReportView,
    ExpeditionStopReason, EXPEDITION_TRACK_ID,
};
use mw_ui::{DrawList, VictoryTrack};
use mw_uipaint::{paint_with_skin, FlatIcons};
use std::path::Path;

const VICTORY_FILE: &str = "expedition_victory.txt";
const COLLAPSED_FILE: &str = "expedition_collapsed.txt";

fn map_priority(p: mw_play::ExpeditionPowerPriority) -> ExpeditionPowerPriority {
    match p {
        mw_play::ExpeditionPowerPriority::PumpFirst => ExpeditionPowerPriority::PumpFirst,
        mw_play::ExpeditionPowerPriority::LiftFirst => ExpeditionPowerPriority::LiftFirst,
    }
}

fn map_stop(r: mw_play::ExpeditionStopReason) -> ExpeditionStopReason {
    match r {
        mw_play::ExpeditionStopReason::None => ExpeditionStopReason::None,
        mw_play::ExpeditionStopReason::MissingParts => ExpeditionStopReason::MissingParts,
        mw_play::ExpeditionStopReason::NoPower => ExpeditionStopReason::NoPower,
        mw_play::ExpeditionStopReason::PowerShortage => ExpeditionStopReason::PowerShortage,
        mw_play::ExpeditionStopReason::TankFull => ExpeditionStopReason::TankFull,
        mw_play::ExpeditionStopReason::OutOfFilter => ExpeditionStopReason::OutOfFilter,
    }
}

fn map_order(
    title_key: &'static str,
    order: &mw_play::ExpeditionOrderSnapshot,
) -> ExpeditionOrderView {
    ExpeditionOrderView {
        title_key,
        complete: order.complete,
        rows: order
            .rows
            .iter()
            .map(|r| ExpeditionOrderRow {
                item: r.item.clone(),
                delivered: r.delivered,
                total: r.total,
            })
            .collect(),
    }
}

/// 将 `mw-play` 只读废城探险状态转为 `mw-ui` 纯展示快照。
pub(crate) fn hud_view(state: &mw_play::ExpeditionHudState) -> Option<ExpeditionHudView> {
    if !state.active() {
        return None;
    }
    let snap = &state.snapshot;
    Some(ExpeditionHudView {
        lighting: map_order("ui.expedition.order.lighting", &snap.lighting),
        drainage: map_order("ui.expedition.order.drainage", &snap.drainage),
        lift: map_order("ui.expedition.order.lift", &snap.lift),
        grid_powered: snap.power.grid_powered,
        priority: map_priority(snap.power.priority),
        pump_shortfall_w: snap.power.pump_shortfall_w,
        lift_shortfall_w: snap.power.lift_shortfall_w,
        water_ml: snap.power.water_ml,
        dry_ml: snap.power.dry_ml,
        pumped_ml: snap.power.pumped_ml,
        usable_filters: snap.service.usable_on_hand,
        in_transit_filters: snap.service.in_transit,
        filter_gap: snap.service.gap,
        stable_service_cycles: snap.service.stable_cycles,
        required_service_cycles: snap.service.required_cycles,
        current_stop: map_stop(snap.current_stop),
        report: snap.report.map(|rep| ExpeditionReturnReportView {
            from_ms: rep.from_ms,
            to_ms: rep.to_ms,
            longest_stop: map_stop(rep.longest_stop),
            longest_stop_ms: rep.longest_stop_ms,
            delivered_total: rep.delivered_total,
            in_transit: rep.in_transit,
            shortfall: rep.shortfall,
        }),
        victory_achieved: snap.victory_achieved,
        achieved_at_ms: snap.achieved_at_ms,
        collapsed: state.collapsed,
    })
}

/// 读取存档目录中的「已弹过废城通关结算」标记（缺失或异常视为 `false`）。
pub(super) fn load_victory_shown(files: Option<&Path>) -> bool {
    files
        .and_then(|dir| std::fs::read_to_string(dir.join(VICTORY_FILE)).ok())
        .is_some_and(|text| text.trim() == "1")
}

/// 读取存档目录中的「废城任务追踪已收起」标记（缺失或异常视为 `false`）。
pub(super) fn load_collapsed(files: Option<&Path>) -> bool {
    files
        .and_then(|dir| std::fs::read_to_string(dir.join(COLLAPSED_FILE)).ok())
        .is_some_and(|text| text.trim() == "1")
}

fn new_list(look: mw_ui::skin::Look) -> DrawList {
    let mut list = DrawList::default();
    list.set_look(look);
    list.set_collect_semantics(crate::agent::active());
    list
}

impl Overlay {
    pub(super) fn persist_expedition_victory_shown(&self) {
        if let Some(dir) = self.files.as_deref() {
            let _ = std::fs::write(dir.join(VICTORY_FILE), "1");
        }
    }

    /// 设置并持久化废城任务追踪卡收起状态。
    #[cfg(test)]
    pub(crate) fn set_expedition_collapsed(&mut self, collapsed: bool) {
        self.expedition_collapsed = collapsed;
        if let Some(dir) = self.files.as_deref() {
            let _ = std::fs::write(dir.join(COLLAPSED_FILE), if collapsed { "1" } else { "0" });
        }
    }

    /// 当前废城任务追踪卡是否处于收起状态。
    #[cfg(test)]
    pub(crate) fn expedition_collapsed(&self) -> bool {
        self.expedition_collapsed
    }

    /// 打开废城探险通关结算浮层（复用 `VictoryOverlay` 与 `VictoryTrack::Pack("expedition")`）。
    pub fn open_expedition_victory(
        &mut self,
        size: (f32, f32),
        summary: mw_play::ExpeditionVictorySummary,
    ) {
        let data = build_expedition_victory_summary(
            summary.achieved_at_ms,
            summary.delivered_total,
            summary.pumped_ml,
            summary.stable_cycles,
        );
        self.active_victory_track
            .set(Some(VictoryTrack::Pack(EXPEDITION_TRACK_ID)));
        self.mainline_victory
            .borrow_mut()
            .open_custom_summary(size, data);
    }

    /// 同步 `VoxelGame` 中的废城竣工标志；首次触发弹窗时返回 `true` 以便宿主释放鼠标。
    pub fn sync_expedition_victory(
        &mut self,
        game: &mut mw_play::VoxelGame,
        size: (f32, f32),
    ) -> bool {
        if self.expedition_victory_shown {
            game.seed_expedition_victory_shown(true);
            return false;
        }
        if self.victory_open() {
            return false;
        }
        let Some(summary) = game.take_expedition_victory_popup() else {
            return false;
        };
        self.expedition_victory_shown = true;
        self.persist_expedition_victory_shown();
        self.open_expedition_victory(size, summary);
        true
    }

    /// 绘制废城探险任务追踪卡与可选返回报告卡。
    pub(super) fn draw_expedition_hud(
        &self,
        ctx: &egui::Context,
        stage: &mut Stage,
        info: &HudInfo,
    ) {
        let Some(raw) = info.expedition.as_ref() else {
            return;
        };
        let screen = from_layout(stage.screen());
        if screen.width() < 160.0 || screen.height() < 100.0 {
            return;
        }
        let mut view = raw.clone();
        view.collapsed |= self.expedition_collapsed;

        let max_w = (screen.width() * 0.42).clamp(156.0, 360.0);
        let mut list = new_list(info.look);
        let Some(rect) = draw_tracker_card(&mut list, (0.0, 0.0), max_w, &view) else {
            return;
        };
        let want = Rect::from_min_size(
            Pos2::new(screen.right() - 12.0 - rect.w, 12.0),
            Vec2::new(rect.w, rect.h),
        );
        let placed = from_layout(stage.place(
            "expedition_tracker",
            Layer::Info,
            to_layout(want),
            Shift::Down,
        ));
        let mut placed_list = new_list(info.look);
        let _ = draw_tracker_card(
            &mut placed_list,
            (placed.left(), placed.top()),
            max_w,
            &view,
        );
        if !self.victory_open() {
            crate::agent::append_ui_snapshot(&placed_list, 1.0);
        }
        let layer = LayerId::new(Order::Foreground, Id::new("mw-expedition-tracker"));
        paint_with_skin(
            &ctx.layer_painter(layer),
            &placed_list,
            1.0,
            Vec2::ZERO,
            &FlatIcons,
            info.skin.as_deref(),
        );

        if let Some(report) = view.report.as_ref() {
            if !view.collapsed {
                let mut probe = new_list(info.look);
                if let Some(rr) = draw_return_report(&mut probe, (0.0, 0.0), max_w, report) {
                    let rep_want = Rect::from_min_size(
                        Pos2::new(placed.left(), placed.bottom() + 6.0),
                        Vec2::new(rr.w, rr.h),
                    );
                    let rep_placed = from_layout(stage.place(
                        "expedition_report",
                        Layer::Info,
                        to_layout(rep_want),
                        Shift::Down,
                    ));
                    let mut rep_list = new_list(info.look);
                    let _ = draw_return_report(
                        &mut rep_list,
                        (rep_placed.left(), rep_placed.top()),
                        max_w,
                        report,
                    );
                    if !self.victory_open() {
                        crate::agent::append_ui_snapshot(&rep_list, 1.0);
                    }
                    let rep_layer =
                        LayerId::new(Order::Foreground, Id::new("mw-expedition-report"));
                    paint_with_skin(
                        &ctx.layer_painter(rep_layer),
                        &rep_list,
                        1.0,
                        Vec2::ZERO,
                        &FlatIcons,
                        info.skin.as_deref(),
                    );
                }
            }
        }
    }
}
