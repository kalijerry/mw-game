//! 联机库网终端的合成预览与单步/连锁合成指令发送。
//!
//! 纯库网库存足够时沿用 `VaultOp::Craft { pattern, all }`（保持既有线协议与测试兼容），
//! 需要从玩家背包联合补料时发送 `VaultOp::CraftRecipe`，连锁合成发送 `VaultOp::ChainCraft`。

use std::collections::{BTreeMap, BTreeSet};

use mw_items::ItemId;
use mw_net::{TerminalView, VaultOp};
use mw_play::{max_vault_craft_batches, plan_vault_craft, VaultCraftConfig, VoxelGame};
use mw_ui::{Screen, UiAction, VaultPreview};
use mw_world::Coord;

use crate::voxel_ui::VoxelUi;

const MAX_REPEAT: u32 = 64;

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

    fn send_online_craft(
        &mut self,
        game: &VoxelGame,
        at: [Coord; 3],
        pattern: &[Option<u32>; 9],
        all: bool,
    ) {
        let Some(rid) = game.vault_recipe_for_pattern(pattern) else {
            return;
        };
        let Some((_, _, view)) = self.online_terminal.open.as_ref() else {
            return;
        };
        let stock = remote_stock_map(view);
        let cap = if all { MAX_REPEAT } else { 1 };
        let pure_batches = max_vault_craft_batches(
            &rid,
            cap,
            game.items(),
            game.recipes(),
            &stock,
            self.ui.player(),
            VaultCraftConfig {
                pull_player: false,
                overflow_to_vault: false,
            },
        );
        let joint_batches = max_vault_craft_batches(
            &rid,
            cap,
            game.items(),
            game.recipes(),
            &stock,
            self.ui.player(),
            VaultCraftConfig {
                pull_player: true,
                overflow_to_vault: false,
            },
        );
        if joint_batches == 0 {
            return;
        }
        let op = if pure_batches >= joint_batches {
            let key = |k: Option<u32>| k.map(|k| game.items().get(ItemId(k)).key.clone());
            VaultOp::Craft {
                pattern: Box::new((*pattern).map(key)),
                all,
            }
        } else {
            VaultOp::CraftRecipe {
                recipe_id: rid,
                batches: joint_batches,
                pull_player: true,
            }
        };
        self.online_terminal.ops.push((at, op));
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
                self.send_online_craft(game, at, pattern, *all);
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
            _ => self.online_dispatch_action(at, action),
        }
    }
}
