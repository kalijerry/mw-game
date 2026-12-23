//! 库网终端内 BOM 工单派发确认浮层与侧栏快捷按钮。
//!
//! 展示经 `mw-vault::plan::expand`（`Plan::confirmable()`）预演后的消耗原料与缺口，
//! 确认后批量提交 `VaultOrderDispatchConfirm`，同时保留「立即本地合成工作台段」快捷按钮。

use mw_items::bom::BomDispatchPlan;
use mw_items::{ItemId, ItemRegistry};

pub use super::dispatch_types::{
    DispatchRow, DispatchTargetPreview, VaultDispatchPreview, VaultOrderDispatch,
};
use super::*;
use crate::draw::{Align, DrawList, Rect};
use crate::i18n::{tr, tr_args};
use crate::metal::{metal_panel, side_button};
use crate::widgets::{button, tooltip_lines};

/// 左侧栏第 5 个按钮：BOM 工单一键派发。
pub(super) const DISPATCH_BUTTON: usize = 5;

struct ModalLayout {
    panel: Rect,
    confirm: Rect,
    local: Option<Rect>,
    cancel: Rect,
}

fn modal_layout(size: (f32, f32), has_local: bool) -> ModalLayout {
    let w = 390.0f32.min(size.0 - 24.0).max(260.0);
    let h = 276.0f32.min(size.1 - 24.0).max(200.0);
    let panel = Rect::new(
        ((size.0 - w) * 0.5).floor(),
        ((size.1 - h) * 0.5).floor(),
        w,
        h,
    );
    let y = panel.bottom() - 34.0;
    let cancel = Rect::new(panel.right() - 74.0, y, 64.0, 24.0);
    let confirm = Rect::new(panel.x + 10.0, y, 120.0, 24.0);
    let local = has_local.then(|| {
        let x = confirm.right() + 8.0;
        let lw = (cancel.x - 8.0 - x).max(96.0);
        Rect::new(x, y, lw, 24.0)
    });
    ModalLayout {
        panel,
        confirm,
        local,
        cancel,
    }
}

fn item_label(items: &ItemRegistry, id: u32, fallback: &str) -> String {
    if (id as usize) < items.len() {
        items.get(ItemId(id)).name.clone()
    } else {
        fallback.to_owned()
    }
}

impl VaultScreen {
    /// 左侧栏「派单」按钮区域。
    pub fn dispatch_rect(&self) -> Rect {
        self.side_rect(DISPATCH_BUTTON)
    }

    /// 更新当前收藏配方组推导出的可派单计划摘要。
    pub fn set_dispatch_plan(&mut self, plan: Option<BomDispatchPlan>) {
        self.dispatch.plan = plan;
    }

    /// 读取当前可派单计划摘要。
    pub fn dispatch_plan(&self) -> Option<&BomDispatchPlan> {
        self.dispatch.plan.as_ref()
    }

    /// 打开或关闭经 `mw-vault::plan::expand` 算出的工单派发确认弹窗。
    pub fn set_dispatch_preview(&mut self, preview: Option<VaultDispatchPreview>) {
        self.dispatch.modal = preview;
    }

    /// 工单派发确认弹窗是否处于打开状态。
    pub fn dispatch_modal_open(&self) -> bool {
        self.dispatch.modal.is_some()
    }

    /// 确认弹窗底部按钮矩形（供测试精确点击）。
    pub fn dispatch_modal_buttons(&self) -> Option<(Rect, Option<Rect>, Rect)> {
        let modal = self.dispatch.modal.as_ref()?;
        let lay = modal_layout(self.size, !modal.local_steps.is_empty());
        Some((lay.confirm, lay.local, lay.cancel))
    }

    pub(super) fn dispatch_button_click(&mut self) -> Option<Vec<UiAction>> {
        let (x, y) = self.pointer;
        if !self.dispatch_rect().contains(x, y) {
            return None;
        }
        let action = self
            .dispatch
            .plan
            .as_ref()
            .filter(|p| p.has_orders())
            .map(|plan| {
                let missing_patterns = plan
                    .manual_or_missing
                    .iter()
                    .filter(|m| m.reason == mw_items::bom::ManualReason::MissingPattern)
                    .map(|m| m.item_key.clone())
                    .collect();
                UiAction::VaultOrderDispatchPlan {
                    targets: plan.target_pairs(),
                    local_steps: plan.local_steps(),
                    missing_patterns,
                }
            });
        match action {
            Some(act) => {
                self.push_sound(UiSound::Click);
                Some(vec![act])
            }
            None => {
                self.push_sound(UiSound::Denied);
                Some(vec![])
            }
        }
    }

    pub(super) fn dispatch_modal_event(&mut self, ev: &UiEvent) -> Option<Vec<UiAction>> {
        let modal = self.dispatch.modal.as_ref()?;
        if matches!(ev.key_info(), Some((Key::Escape, _))) {
            self.dispatch.modal = None;
            self.push_sound(UiSound::Back);
            return Some(vec![]);
        }
        let (Button::Left, _) = ev.press_info()? else {
            return Some(vec![]);
        };
        let (x, y) = self.pointer;
        let lay = modal_layout(self.size, !modal.local_steps.is_empty());
        if lay.cancel.contains(x, y) || !lay.panel.contains(x, y) {
            self.dispatch.modal = None;
            self.push_sound(UiSound::Back);
            return Some(vec![]);
        }
        if lay.confirm.contains(x, y) {
            let ready = modal.confirmable_targets();
            if ready.is_empty() {
                self.push_sound(UiSound::Denied);
                return Some(vec![]);
            }
            self.dispatch.modal = None;
            self.push_sound(UiSound::Click);
            return Some(vec![UiAction::VaultOrderDispatchConfirm { targets: ready }]);
        }
        if lay.local.is_some_and(|r| r.contains(x, y)) {
            let steps = modal.local_steps.clone();
            self.dispatch.modal = None;
            self.push_sound(UiSound::Click);
            return Some(vec![UiAction::VaultChainCraft {
                steps,
                pull_player: true,
            }]);
        }
        Some(vec![])
    }

    pub(super) fn draw_dispatch_button(&self, out: &mut DrawList) {
        let r = self.dispatch_rect();
        let hover = r.contains(self.pointer.0, self.pointer.1);
        let active = self.dispatch.plan.as_ref().is_some_and(|p| p.has_orders());
        side_button(out, r, &tr("ui.vault.side.dispatch"), hover, active);
        if active {
            out.frame(r, CYAN, 1.5);
        }
    }

    pub(super) fn draw_dispatch_tip(&self, out: &mut DrawList) -> bool {
        let (x, y) = self.pointer;
        if !self.dispatch_rect().contains(x, y) {
            return false;
        }
        let tip = match self.dispatch.plan.as_ref().filter(|p| p.has_orders()) {
            Some(p) => tr_args(
                "ui.vault.dispatch.tip_ready",
                &[
                    ("orders", &p.order_targets.len().to_string()),
                    ("local", &p.local_table_steps.len().to_string()),
                    ("missing", &p.manual_or_missing.len().to_string()),
                ],
            ),
            None => tr("ui.vault.dispatch.tip_empty"),
        };
        tooltip_lines(out, &[&tip], x, y, self.size);
        true
    }

    pub(super) fn draw_dispatch_modal(&self, items: &ItemRegistry, out: &mut DrawList) {
        let Some(modal) = &self.dispatch.modal else {
            return;
        };
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let lay = modal_layout(self.size, !modal.local_steps.is_empty());
        metal_panel(out, lay.panel, &tr("ui.vault.dispatch.modal_title"));
        let mut y = lay.panel.y + 34.0;
        let max_y = lay.confirm.y - 10.0;
        for t in &modal.targets {
            if y + 16.0 > max_y {
                break;
            }
            let name = item_label(items, t.item, &t.item_key);
            let key = if t.ready {
                "ui.vault.dispatch.target_ok"
            } else {
                "ui.vault.dispatch.target_missing"
            };
            let line = tr_args(key, &[("name", &name), ("qty", &t.qty.to_string())]);
            let col = if t.ready { CYAN } else { WARN };
            out.text(lay.panel.x + 12.0, y, line, TEXT_SIZE, col, Align::Left);
            y += 18.0;
            for r in t.rows.iter().take(2) {
                if y + 14.0 > max_y {
                    break;
                }
                let (k, n, c) = if r.missing > 0 {
                    ("ui.vault.dispatch.short", r.missing, WARN)
                } else {
                    ("ui.vault.dispatch.used", r.used, TEXT_DIM)
                };
                if n > 0 {
                    let rname = item_label(items, r.item, "");
                    let s = tr_args(k, &[("name", &rname), ("n", &n.to_string())]);
                    out.text(lay.panel.x + 22.0, y, s, TEXT_SIZE - 1.0, c, Align::Left);
                    y += 15.0;
                }
            }
        }
        if !modal.local_steps.is_empty() && y + 16.0 <= max_y {
            let s = tr_args(
                "ui.vault.dispatch.local_summary",
                &[("n", &modal.local_steps.len().to_string())],
            );
            out.text(
                lay.panel.x + 12.0,
                y,
                s,
                TEXT_SIZE - 1.0,
                ACCENT,
                Align::Left,
            );
            y += 16.0;
        }
        for pat in modal.missing_patterns.iter().take(2) {
            if y + 15.0 > max_y {
                break;
            }
            let s = tr_args("ui.vault.dispatch.no_pattern", &[("name", pat)]);
            out.text(lay.panel.x + 12.0, y, s, TEXT_SIZE - 1.0, WARN, Align::Left);
            y += 15.0;
        }
        let (px, py) = self.pointer;
        let ready_n = modal.confirmable_targets().len();
        let lbl = tr_args("ui.vault.dispatch.confirm", &[("n", &ready_n.to_string())]);
        button(
            out,
            lay.confirm,
            &lbl,
            lay.confirm.contains(px, py),
            ready_n > 0,
        );
        if let Some(lr) = lay.local {
            button(
                out,
                lr,
                &tr("ui.vault.dispatch.local_now"),
                lr.contains(px, py),
                true,
            );
        }
        button(
            out,
            lay.cancel,
            &tr("ui.vault.dispatch.cancel"),
            lay.cancel.contains(px, py),
            true,
        );
    }
}
