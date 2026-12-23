//! 联机库网终端的 BOM 多目标工单预演队列与幂等派发。

use mw_items::bom::deduct_live_stock;
use mw_net::{PlanAsk, VaultOp};
use mw_play::VoxelGame;
use mw_ui::{DispatchRow, DispatchTargetPreview, UiAction, VaultDispatchPreview};
use mw_world::Coord;

use super::craft::remote_stock_map;
use crate::voxel_ui::VoxelUi;

/// 联机 BOM 多目标工单预演队列：逐项向服务端发 `PlanAsk` 并汇总为确认弹窗。
#[derive(Default)]
pub(super) struct RemoteDispatchState {
    pending: Vec<(String, u64)>,
    done: Vec<DispatchTargetPreview>,
    local_steps: Vec<(String, u32)>,
    missing_patterns: Vec<String>,
}

impl VoxelUi {
    /// 处理联机终端页的 BOM 工单预演与确认派发动作。返回是否已消费。
    pub(super) fn online_dispatch_action(&mut self, at: [Coord; 3], action: &UiAction) -> bool {
        match action {
            UiAction::VaultOrderDispatchPlan {
                targets,
                local_steps,
                missing_patterns,
            } => {
                let live = self
                    .online_terminal
                    .open
                    .as_ref()
                    .map(|o| remote_stock_map(&o.2))
                    .unwrap_or_default();
                let net = deduct_live_stock(targets, &live);
                if net.is_empty() {
                    self.online_terminal
                        .set_notice(mw_ui::i18n::tr("ui.vault.dispatch.already_stocked"));
                    return true;
                }
                let first = net[0].clone();
                self.online_terminal.dispatch = Some(RemoteDispatchState {
                    pending: net,
                    done: Vec::new(),
                    local_steps: local_steps.clone(),
                    missing_patterns: missing_patterns.clone(),
                });
                self.online_terminal.plan = Some(PlanAsk {
                    item: first.0,
                    qty: first.1,
                });
                self.online_terminal.refresh = true;
                true
            }
            UiAction::VaultOrderDispatchConfirm { targets } => {
                let live = self
                    .online_terminal
                    .open
                    .as_ref()
                    .map(|o| remote_stock_map(&o.2))
                    .unwrap_or_default();
                let net = deduct_live_stock(targets, &live);
                if net.is_empty() {
                    self.online_terminal
                        .set_notice(mw_ui::i18n::tr("ui.vault.dispatch.already_stocked"));
                    return true;
                }
                let n = net.len();
                for (item, qty) in net {
                    self.online_terminal
                        .ops
                        .push((at, VaultOp::OrderStart { item, qty }));
                }
                self.online_terminal.set_notice(mw_ui::i18n::tr_args(
                    "ui.vault.dispatch.dispatched",
                    &[("n", &n.to_string())],
                ));
                true
            }
            _ => false,
        }
    }

    /// 收到服务端 `RemotePlan` 后推进 BOM 多目标派单预演队列，全部到齐时弹出确认框。
    pub(super) fn advance_remote_dispatch_plan(&mut self, game: &VoxelGame) {
        let Some(state) = self.online_terminal.dispatch.as_mut() else {
            return;
        };
        let plan = self
            .online_terminal
            .open
            .as_ref()
            .and_then(|o| o.2.plan.as_ref())
            .cloned();
        let Some(plan) = plan.filter(|p| self.online_terminal.plan.as_ref() == Some(&p.ask)) else {
            return;
        };
        let rows = plan
            .rows
            .iter()
            .filter_map(|r| {
                Some(DispatchRow {
                    item: game.items().id(&r.item)?.0,
                    used: r.used,
                    missing: r.missing,
                    made: r.made,
                })
            })
            .collect();
        let item_id = game.items().id(&plan.ask.item).map_or(0, |id| id.0);
        state.done.push(DispatchTargetPreview {
            item_key: plan.ask.item.clone(),
            item: item_id,
            qty: plan.ask.qty,
            ready: plan.ready,
            rows,
        });
        if !state.pending.is_empty() {
            state.pending.remove(0);
        }
        if let Some((next_item, next_qty)) = state.pending.first().cloned() {
            self.online_terminal.plan = Some(PlanAsk {
                item: next_item,
                qty: next_qty,
            });
            self.online_terminal.refresh = true;
        } else {
            self.online_terminal.plan = None;
            let finished = self.online_terminal.dispatch.take().unwrap();
            self.ui
                .ui
                .set_vault_dispatch_preview(Some(VaultDispatchPreview {
                    targets: finished.done,
                    local_steps: finished.local_steps,
                    missing_patterns: finished.missing_patterns,
                }));
        }
    }
}
