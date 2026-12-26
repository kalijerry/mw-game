//! 底座四幕主线 HUD、首领血条与通关结算/致谢页在桌面叠加层中的挂接。
//!
//! 只读消费 `mw_play::MainlineHudState` 渲染 `mw_ui::mainline` 与 `mw_ui::VictoryOverlay` /
//! `CreditsPage`；不依赖任何可选玩法包，也不自行推算通关判定。

use super::stage::{from_layout, to_layout};
use super::{HudInfo, Overlay};
use egui::{Id, LayerId, Order, Pos2, Rect, Vec2};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::mainline::{draw_act_card, draw_boss_bar, MainlineHudView};
use mw_ui::{DrawList, UiSound, VictoryAction};
use mw_uipaint::{paint_with_skin, FlatIcons};
use std::path::Path;

const VICTORY_FILE: &str = "mainline_victory.txt";

/// 将 `mw-play` 只读主线状态转为 `mw-ui` 纯展示快照。
pub(crate) fn hud_view(state: &mw_play::MainlineHudState) -> Option<MainlineHudView> {
    if !state.active() {
        return None;
    }
    Some(MainlineHudView {
        act: state.act,
        sanctum_hint: state.sanctum_hint.clone(),
        pedestals_lit: state.pedestals_lit,
        boss_active: state.boss_active,
        boss_hp: state.boss_hp,
        boss_max_hp: state.boss_max_hp,
        crystals_alive: state.crystals_alive,
        victory: state.victory,
    })
}

/// 读取存档目录中的「已弹过通关结算」标记（缺失或异常视为 `false`）。
pub(super) fn load_victory_shown(files: Option<&Path>) -> bool {
    files
        .and_then(|dir| std::fs::read_to_string(dir.join(VICTORY_FILE)).ok())
        .is_some_and(|text| text.trim() == "1")
}

impl Overlay {
    fn persist_victory_shown(&self) {
        if let Some(dir) = self.files.as_deref() {
            let _ = std::fs::write(dir.join(VICTORY_FILE), "1");
        }
    }

    /// 当前是否打开了主线通关结算或致谢浮层。
    pub fn victory_open(&self) -> bool {
        self.mainline_victory.borrow().is_open()
    }

    /// 当前是否处于致谢页。
    pub fn victory_in_credits(&self) -> bool {
        self.mainline_victory.borrow().in_credits()
    }

    /// 打开底座主线通关结算浮层。
    pub fn open_mainline_victory(
        &mut self,
        size: (f32, f32),
        summary: mw_play::MainlineVictorySummary,
    ) {
        let mut flow = self.mainline_victory.borrow_mut();
        self.active_victory_track
            .set(Some(mw_ui::VictoryTrack::BaseMainline));
        flow.open_summary(
            size,
            summary.clear_ms,
            summary.death_count,
            summary.clear_count,
        );
    }

    /// 直接打开致谢页（供暂停菜单或按键重看结算/致谢）。
    pub fn open_mainline_credits(&mut self, size: (f32, f32)) {
        self.active_victory_track
            .set(Some(mw_ui::VictoryTrack::BaseMainline));
        self.mainline_victory.borrow_mut().open_credits(size);
    }

    /// 同步 `VoxelGame` 中的主线通关标志；首次触发弹窗时返回 `true` 以便宿主释放鼠标。
    pub fn sync_mainline_victory(
        &mut self,
        game: &mut mw_play::VoxelGame,
        size: (f32, f32),
    ) -> bool {
        if self.victory_shown {
            game.seed_mainline_victory_shown(true);
            return false;
        }
        let Some(summary) = game.take_mainline_victory_popup() else {
            return false;
        };
        self.victory_shown = true;
        self.persist_victory_shown();
        self.open_mainline_victory(size, summary);
        true
    }

    /// 投递 `egui` 输入事件至通关结算/致谢浮层。
    pub fn feed_victory_egui(&mut self, events: &[egui::Event], time: f64, size: (f32, f32)) {
        if !self.victory_open() {
            return;
        }
        let mut flow = self.mainline_victory.borrow_mut();
        flow.set_size(size);
        let mut tr = self.victory_translator.borrow_mut();
        tr.set_scale(1.0);
        tr.window_open = true;
        let ui_events = tr.translate(events, time, false);
        for ev in ui_events {
            // 浮层处理完事件可能已关闭，所属路线要先记下。
            let track = flow.active_track();
            if let Some(action) = flow.event(&ev) {
                if matches!(
                    action,
                    VictoryAction::ContinuePlay | VictoryAction::ReturnTitle
                ) {
                    if track
                        == Some(mw_ui::VictoryTrack::Pack(
                            mw_ui::expedition::EXPEDITION_TRACK_ID,
                        ))
                    {
                        self.expedition_victory_shown = true;
                        self.persist_expedition_victory_shown();
                    } else if track == Some(mw_ui::VictoryTrack::FactoryWarpGate) {
                        self.factory_victory_shown = true;
                        self.persist_factory_victory_shown();
                    } else {
                        self.victory_shown = true;
                        self.persist_victory_shown();
                    }
                }
                *self.victory_action.borrow_mut() = Some(action);
            }
        }
    }

    /// 取走通关结算浮层产生的最新动作。
    pub fn take_victory_action(&mut self) -> Option<VictoryAction> {
        self.victory_action.borrow_mut().take()
    }

    /// 最近一次打开的通关结算浮层路线。
    pub(crate) fn last_victory_track(&self) -> Option<mw_ui::VictoryTrack> {
        self.active_victory_track.get()
    }

    /// 取走通关结算或致谢页积攒的音效事件。
    pub fn take_victory_sounds(&mut self) -> Vec<UiSound> {
        self.mainline_victory.borrow_mut().take_sounds()
    }

    /// 在纯底座模式下替代 `FirstLine` 绘制左上角四幕主线进度卡片。
    pub(super) fn draw_mainline_act(
        &self,
        ctx: &egui::Context,
        stage: &mut Stage,
        info: &HudInfo,
        view: &MainlineHudView,
    ) {
        let screen = from_layout(stage.screen());
        if screen.width() < 80.0 || screen.height() < 60.0 {
            return;
        }
        let top = stage
            .entries()
            .iter()
            .find(|e| e.id == "fps")
            .map_or(12.0, |e| e.rect.bottom() + 6.0);
        let max_w = super::goal::goal_wrap_width(stage, 12.0, 360.0);
        let mut list = new_list(info.look);
        let Some(rect) = draw_act_card(&mut list, (12.0, top), max_w, view) else {
            return;
        };
        let egui_rect = Rect::from_min_size(Pos2::new(rect.x, rect.y), Vec2::new(rect.w, rect.h));
        stage.reserve("mainline_act", Layer::Hud, to_layout(egui_rect));
        if !self.victory_open() {
            crate::agent::append_ui_snapshot(&list, 1.0);
        }
        let layer = LayerId::new(Order::Foreground, Id::new("mw-mainline-act"));
        paint_with_skin(
            &ctx.layer_painter(layer),
            &list,
            1.0,
            Vec2::ZERO,
            &FlatIcons,
            info.skin.as_deref(),
        );
    }

    /// 首领战激活时在顶部居中绘制界核守卫血条与 4 枚晶柱护盾槽。
    pub(super) fn draw_mainline_boss(
        &self,
        ctx: &egui::Context,
        stage: &mut Stage,
        info: &HudInfo,
    ) {
        let Some(view) = info.mainline.as_ref().filter(|v| v.boss_active) else {
            return;
        };
        let screen = from_layout(stage.screen());
        if screen.width() < 180.0 || screen.height() < 80.0 {
            return;
        }
        let w = (screen.width() - 32.0).clamp(160.0, 340.0);
        let want = Rect::from_min_size(
            Pos2::new(((screen.width() - w) * 0.5).floor(), 10.0),
            Vec2::new(w, 48.0),
        );
        let placed =
            from_layout(stage.place("mainline_boss", Layer::Info, to_layout(want), Shift::Down));
        let mut list = new_list(info.look);
        if draw_boss_bar(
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
        if !self.victory_open() {
            crate::agent::append_ui_snapshot(&list, 1.0);
        }
        let layer = LayerId::new(Order::Foreground, Id::new("mw-mainline-boss"));
        paint_with_skin(
            &ctx.layer_painter(layer),
            &list,
            1.0,
            Vec2::ZERO,
            &FlatIcons,
            info.skin.as_deref(),
        );
    }

    /// 绘制通关结算浮层或致谢页，并将语义节点写入 `mw-agent` 快照。
    pub(super) fn draw_mainline_victory(&self, ctx: &egui::Context, info: &HudInfo) {
        if !self.victory_open() {
            return;
        }
        let screen = ctx.content_rect();
        let size = (screen.width(), screen.height());
        let mut flow = self.mainline_victory.borrow_mut();
        flow.set_size(size);
        let mut list = new_list(info.look);
        flow.draw(&mut list, info.reduced_motion);
        drop(flow);
        crate::agent::set_ui_snapshot(&list, 1.0);
        let layer = LayerId::new(Order::Foreground, Id::new("mw-victory-modal"));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mainline_credits_replay_entry_sets_track_and_opens_credits() {
        let mut overlay = Overlay::new(None);
        assert!(!overlay.victory_open());
        overlay.open_mainline_credits((800.0, 600.0));
        assert!(overlay.victory_open());
        assert!(overlay.victory_in_credits());
        assert_eq!(
            overlay.last_victory_track(),
            Some(mw_ui::VictoryTrack::BaseMainline)
        );
    }
}
