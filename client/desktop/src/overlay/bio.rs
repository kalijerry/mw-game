//! 农牧生态进度小卡与 `VictoryTrack::Pack("bio")` 通关结算弹窗在桌面叠加层的挂接。
//!
//! 只读消费 `mw_play::bio_hud::BioHudState` 渲染 `mw_ui::bio_hud` 与 `mw_ui::VictoryOverlay`；
//! 不依赖任何可选玩法规则包，也不自行推算通关判定。

use super::stage::{from_layout, to_layout};
use super::{HudInfo, Overlay};
use egui::{Id, LayerId, Order, Pos2, Rect, Vec2};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::bio_hud::{build_bio_victory_summary, draw_bio_card, BioHudView};
use mw_ui::{DrawList, UiSound, VictoryAction, VictoryOverlay};
use mw_uipaint::{paint_with_skin, FlatIcons};
use std::path::Path;

const BIO_VICTORY_FILE: &str = "bio_victory.txt";

/// 将 `mw-play` 只读农牧进度状态转为 `mw-ui` 纯展示视图快照。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn bio_hud_view(
    state: &mw_play::bio_hud::BioHudState,
    collapsed: bool,
) -> Option<BioHudView> {
    if !state.active() {
        return None;
    }
    let p = state.progress;
    Some(BioHudView {
        active: true,
        best_trait_sum: p.best_trait_sum,
        greenhouse_tier: p.greenhouse_tier,
        active_greenhouse_slots: p.active_greenhouse_slots,
        greenhouse_has_supply: p.greenhouse_has_supply,
        functional_bee_count: p.functional_bee_count,
        bank_key_loci_covered: p.bank_key_loci_covered,
        bank_key_loci_total: p.bank_key_loci_total,
        distinct_dishes_cooked: p.distinct_dishes_cooked,
        distinct_later_dishes_cooked: p.distinct_later_dishes_cooked,
        variety_tier: p.variety_tier,
        nutrients_balanced: p.nutrients_balanced,
        milestones_latched: state.latched,
        settled: state.settled,
        settled_at_ms: state.settled_at_ms,
        collapsed,
    })
}

/// 读取存档目录中的「已弹过农牧通关结算」标记（缺失或异常视为 `false`）。
pub(super) fn load_bio_victory_shown(files: Option<&Path>) -> bool {
    files
        .and_then(|dir| std::fs::read_to_string(dir.join(BIO_VICTORY_FILE)).ok())
        .is_some_and(|text| text.trim() == "1")
}

impl Overlay {
    #[cfg_attr(not(test), allow(dead_code))]
    fn persist_bio_victory_shown(&self) {
        if let Some(dir) = self.files.as_deref() {
            let _ = std::fs::write(dir.join(BIO_VICTORY_FILE), "1");
        }
    }

    /// 当前是否打开了农牧生态通关结算浮层。
    pub fn bio_victory_open(&self) -> bool {
        self.bio_victory.borrow().is_some()
    }

    /// 打开农牧生态通关结算浮层（复用 [`VictoryOverlay`] 与 `VictoryTrack::Pack("bio")`）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn open_bio_victory(&mut self, size: (f32, f32), view: &BioHudView) {
        let summary = build_bio_victory_summary(view);
        *self.bio_victory.borrow_mut() = Some(VictoryOverlay::new(size, summary));
    }

    /// 同步农牧通关标志；首次触发弹窗时返回 `true` 以便宿主释放鼠标。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn sync_bio_victory(
        &mut self,
        state: &mut mw_play::bio_hud::BioHudState,
        size: (f32, f32),
    ) -> bool {
        if self.bio_victory_shown {
            state.seed_victory_shown(true);
            return false;
        }
        let Some(_popup) = state.take_victory_popup() else {
            return false;
        };
        let Some(view) = bio_hud_view(state, false) else {
            return false;
        };
        self.bio_victory_shown = true;
        self.persist_bio_victory_shown();
        self.open_bio_victory(size, &view);
        true
    }

    /// 投递 `egui` 输入事件至农牧通关结算浮层。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn feed_bio_victory_egui(&mut self, events: &[egui::Event], time: f64, size: (f32, f32)) {
        let mut slot = self.bio_victory.borrow_mut();
        let Some(overlay) = slot.as_mut() else {
            return;
        };
        overlay.set_size(size);
        let mut tr = self.victory_translator.borrow_mut();
        tr.set_scale(1.0);
        tr.window_open = true;
        let ui_events = tr.translate(events, time, false);
        let mut close_now = false;
        for ev in ui_events {
            if let Some(action) = overlay.event(&ev) {
                if matches!(
                    action,
                    VictoryAction::ContinuePlay | VictoryAction::ReturnTitle
                ) {
                    self.bio_victory_shown = true;
                    self.persist_bio_victory_shown();
                    close_now = true;
                }
                *self.bio_victory_action.borrow_mut() = Some(action);
            }
        }
        if close_now {
            *slot = None;
        }
    }

    /// 取走农牧通关结算浮层产生的最新动作。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn take_bio_victory_action(&mut self) -> Option<VictoryAction> {
        self.bio_victory_action.borrow_mut().take()
    }

    /// 取走农牧通关结算浮层积攒的界面音效事件。
    #[allow(dead_code)]
    pub fn take_bio_victory_sounds(&mut self) -> Vec<UiSound> {
        self.bio_victory
            .borrow_mut()
            .as_mut()
            .map(VictoryOverlay::take_sounds)
            .unwrap_or_default()
    }

    /// 在右上/侧边空余区域绘制可收起的农牧生态进度小卡。
    pub(super) fn draw_bio_hud(&self, ctx: &egui::Context, stage: &mut Stage, info: &HudInfo) {
        let Some(view) = info.bio.as_ref().filter(|v| v.active) else {
            return;
        };
        let screen = from_layout(stage.screen());
        if screen.width() < 220.0 || screen.height() < 120.0 {
            return;
        }
        let max_w = (screen.width() * 0.28).clamp(160.0, 260.0);
        let top = 12.0;
        let want = Rect::from_min_size(
            Pos2::new((screen.right() - 12.0 - max_w).max(12.0), top),
            Vec2::new(max_w, if view.collapsed { 34.0 } else { 150.0 }),
        );
        let placed = from_layout(stage.place("bio_hud", Layer::Info, to_layout(want), Shift::Down));
        let mut list = new_list(info.look);
        if draw_bio_card(
            &mut list,
            (placed.left(), placed.top()),
            placed.width(),
            view,
        )
        .is_none()
        {
            return;
        }
        if !self.victory_open() && !self.bio_victory_open() {
            crate::agent::append_ui_snapshot(&list, 1.0);
        }
        let layer = LayerId::new(Order::Foreground, Id::new("mw-bio-hud"));
        paint_with_skin(
            &ctx.layer_painter(layer),
            &list,
            1.0,
            Vec2::ZERO,
            &FlatIcons,
            info.skin.as_deref(),
        );
    }

    /// 绘制农牧生态通关结算浮层，并将语义节点写入 `mw-agent` 快照。
    pub(super) fn draw_bio_victory(&self, ctx: &egui::Context, info: &HudInfo) {
        let mut slot = self.bio_victory.borrow_mut();
        let Some(overlay) = slot.as_mut() else {
            return;
        };
        let screen = ctx.content_rect();
        overlay.set_size((screen.width(), screen.height()));
        let mut list = new_list(info.look);
        overlay.draw(&mut list, info.reduced_motion);
        drop(slot);
        crate::agent::set_ui_snapshot(&list, 1.0);
        let layer = LayerId::new(Order::Foreground, Id::new("mw-bio-victory-modal"));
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
