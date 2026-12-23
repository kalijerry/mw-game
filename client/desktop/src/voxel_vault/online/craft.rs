//! 联机库网终端的合成预览、单步/连锁合成指令发送及 BOM 批量工单预演与幂等派发。

use std::collections::{BTreeMap, BTreeSet};

use mw_items::bom::deduct_live_stock;
use mw_net::{PlanAsk, TerminalView, VaultOp};
use mw_play::{max_vault_craft_batches, plan_vault_craft, VaultCraftConfig, VoxelGame};
use mw_ui::{
    DispatchRow, DispatchTargetPreview, Screen, UiAction, VaultDispatchPreview, VaultPreview,
};
use mw_world::Coord;

use crate::voxel_ui::VoxelUi;

const MAX_REPEAT: u32 = 64;

/// 联机 BOM 多目标工单预演队列：逐项向服务端发 `PlanAsk` 并汇总为确认弹窗。
#[derive(Default)]
pub(super) struct RemoteDispatchState {
    pending: Vec<(String, u64)>,
    done: Vec<DispatchTargetPreview>,
    local_steps: Vec<(String, u32)>,
    missing_patterns: Vec<String>,
}

pub(super) fn remote_stock_map(view: &TerminalView) -> BTreeMap<String, u64> {
    let mut out = BTreeMap::new();
    for l in &view.lines {
        if !l.fluid && l.count > 0 {
            let e = out.entry(l.key.clone()).or_insert(0u64);
            *e = e.saturating_add(l.count);
        }
    }
    out
}

pub(super) fn remote_catalog(
    game: &VoxelGame,
    view: &TerminalView,
) -> (BTreeMap<u32, u64>, BTreeSet<u32>) {
    let mut stock = BTreeMap::new();
    let mut craftables = BTreeSet::new();
    for l in &view.lines {
        if l.fluid {
            continue;
        }
        let Some(id) = game.items().id(&l.key) else {
            continue;
        };
        if l.count > 0 {
            stock.insert(id.0, l.count);
        }
        if l.craftable {
            craftables.insert(id.0);
        }
    }
    (stock, craftables)
}

impl VoxelUi {
    /// 用最近一次联机终端快照 + 本地玩家背包重算合成区成品预览。
    pub(super) fn refresh_online_craft_preview(&mut self, game: &VoxelGame) {
        let pattern = match &self.ui.ui.screen {
            Screen::Vault(s) => s.pattern(),
            _ => return,
        };
        let Some(rid) = game.vault_recipe_for_pattern(&pattern) else {
            self.ui.ui.set_vault_preview(None);
            return;
        };
        let Some(recipe) = game.recipes().get(&rid) else {
            self.ui.ui.set_vault_preview(None);
            return;
        };
        let Some((_, _, view)) = self.online_terminal.open.as_ref() else {
            return;
        };
        let stock = remote_stock_map(view);
        let cfg = VaultCraftConfig {
            pull_player: true,
            overflow_to_vault: false,
        };
        let ready = plan_vault_craft(
            &[(rid, 1)],
            game.items(),
            game.recipes(),
            &stock,
            self.ui.player(),
            cfg,
        )
        .is_ok();
        self.ui.ui.set_vault_preview(Some(VaultPreview {
            item: recipe.output.item.0,
            count: recipe.output.count,
            ready,
        }));
    }

    /// 处理联机终端页的合成、连锁合成与 BOM 工单派发动作。返回是否已消费。
    pub(super) fn online_craft_action(
        &mut self,
        game: &VoxelGame,
        at: [Coord; 3],
        action: &UiAction,
    ) -> bool {
        match action {
            UiAction::VaultPattern(_) => {
                self.refresh_online_craft_preview(game);
                true
            }
            UiAction::VaultCraft { pattern, all } => {
                let Some(rid) = game.vault_recipe_for_pattern(pattern) else {
                    return true;
                };
                let Some((_, _, view)) = self.online_terminal.open.as_ref() else {
                    return true;
                };
                let stock = remote_stock_map(view);
                let cfg = VaultCraftConfig {
                    pull_player: true,
                    overflow_to_vault: false,
                };
                let batches = if *all {
                    max_vault_craft_batches(
                        &rid,
                        MAX_REPEAT,
                        game.items(),
                        game.recipes(),
                        &stock,
                        self.ui.player(),
                        cfg,
                    )
                } else if plan_vault_craft(
                    &[(rid.clone(), 1)],
                    game.items(),
                    game.recipes(),
                    &stock,
                    self.ui.player(),
                    cfg,
                )
                .is_ok()
                {
                    1
                } else {
                    0
                };
                if batches > 0 {
                    self.online_terminal.ops.push((
                        at,
                        VaultOp::Craft {
                            recipe_id: rid,
                            batches,
                            pull_player: true,
                        },
                    ));
                }
                true
            }
            UiAction::VaultChainCraft { steps, pull_player } => {
                if !steps.is_empty() {
                    self.online_terminal.ops.push((
                        at,
                        VaultOp::ChainCraft {
                            steps: steps.clone(),
                            pull_player: *pull_player,
                        },
                    ));
                }
                true
            }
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
