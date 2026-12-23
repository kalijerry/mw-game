//! 库网终端页和游戏之间的接线：打开、换查询条件、取出到背包、把手持物品存回。
//!
//! 界面只交出意图，这里借游戏的终端入口执行，再把新条目换给界面。

mod dispatch;
mod fluid;
mod online;

use crate::voxel_ui::VoxelUi;
use mw_items::{ItemId, ItemStack};
use mw_play::{VaultFilter, VaultLine, VoxelGame};
use mw_ui::{UiAction, VaultDisks, VaultQuery, VaultRow, VaultSort, VaultTab};
use mw_world::BlockPos;

pub(crate) use online::OnlineTerminal;

fn rows(lines: Vec<VaultLine>) -> Vec<VaultRow> {
    lines
        .into_iter()
        .map(|l| VaultRow {
            key: l.key,
            fluid: l.fluid,
            name: l.name,
            count: l.count,
            craftable: l.craftable,
        })
        .collect()
}

fn local_fluid_keys(
    game: &VoxelGame,
    lines: &[VaultLine],
) -> std::collections::HashMap<u32, String> {
    lines
        .iter()
        .filter(|l| l.fluid)
        .filter_map(|l| Some((l.key, game.vault_fluid_key(l.key)?)))
        .collect()
}

fn disk_bar(d: mw_play::VaultDiskUse) -> VaultDisks {
    VaultDisks {
        disks: d.disks,
        used: d.used,
        cap: d.cap,
        kinds: d.kinds,
        kinds_cap: d.kinds_cap,
    }
}

fn filter(q: &VaultQuery) -> VaultFilter {
    VaultFilter {
        search: q.search.clone(),
        items: q.tab != VaultTab::Fluids,
        fluids: q.tab != VaultTab::Items,
        by_count: q.sort == VaultSort::Count,
        descending: q.descending,
    }
}

impl VoxelUi {
    /// 本帧右键了终端就打开它的页面。
    pub(crate) fn open_requested_terminal(
        &mut self,
        game: &mut VoxelGame,
        at: Option<BlockPos>,
        notices: &mut Vec<String>,
    ) {
        if let Some(pos) = at {
            if self.is_online() {
                let held = self.ui.with_survival(|s| s.inv.held());
                if let Some(toggle) = game.online_bulk_look(pos, held) {
                    self.online_terminal.bulk_look(pos, toggle);
                    self.refresh_orders(game);
                    return;
                }
                if game.online_rack_takes(pos, held) {
                    let slot = self.ui.with_survival(|s| s.inv.selected);
                    self.online_terminal.insert_disk(pos, slot as u16);
                    self.refresh_orders(game);
                    return;
                }
                match game.online_bulk_lock(pos, held) {
                    Some((item, notice)) => {
                        if item.is_some() {
                            self.online_terminal.bulk_lock(pos, item);
                        }
                        notices.push(notice);
                    }
                    // 导出口没有窗口：空手右键换液体，随后问一次换成了什么。
                    None if game.online_export_port(pos) => {
                        let item = game.online_port_item(held);
                        self.online_terminal.use_port(pos, item);
                    }
                    // 信号口同理：拿着东西指定看哪种，随后问一次现状。
                    None if held.is_some() && game.online_signal_port(pos) => {
                        let item = game.online_port_item(held);
                        self.online_terminal.use_port(pos, item);
                    }
                    None => self.online_terminal.ask(pos),
                }
            } else {
                self.open_terminal(game, pos);
            }
        }
        self.refresh_orders(game);
    }

    pub(crate) fn open_terminal(&mut self, game: &mut VoxelGame, pos: BlockPos) {
        if self.open_cabinet(game, pos)
            || self.open_drive(game, pos)
            || self.open_card_window(game, pos)
        {
            return;
        }
        let f = VaultFilter {
            items: true,
            fluids: true,
            ..VaultFilter::default()
        };
        // 终端没联网时不打开，玩家看不到空白页。
        let Some(lines) = game.vault_lines(pos, &f) else {
            return;
        };
        let capacity = self.ui.player().inv.len();
        let fkeys = local_fluid_keys(game, &lines);
        self.ui.ui.open_vault(rows(lines), capacity);
        if let mw_ui::Screen::Vault(s) = &mut self.ui.ui.screen {
            s.set_fluid_keys(fkeys);
        }
        self.sync_local_vault_catalog(game, pos);
        self.ui
            .ui
            .set_vault_disks(disk_bar(game.vault_disk_use(pos)));
        self.terminal = Some((pos, f));
        self.ui.notify(UiAction::Opened);
    }

    fn refresh(&mut self, game: &mut VoxelGame) {
        let Some((pos, f)) = self.terminal.as_ref() else {
            return;
        };
        let pos = *pos;
        match game.vault_lines(pos, f) {
            Some(lines) => {
                let fkeys = local_fluid_keys(game, &lines);
                self.ui.ui.set_vault_rows(rows(lines));
                self.sync_local_vault_catalog(game, pos);
                self.ui
                    .ui
                    .set_vault_disks(disk_bar(game.vault_disk_use(pos)));
                // 库存变了，合成区的“材料够不够”也要重算（联合库网 + 背包）。
                let pat = match &mut self.ui.ui.screen {
                    mw_ui::Screen::Vault(s) => {
                        s.set_fluid_keys(fkeys);
                        Some(s.pattern())
                    }
                    _ => None,
                };
                if let Some(pat) = pat {
                    let preview = game.vault_craft_preview_with_player(pos, &pat, self.ui.player());
                    self.ui
                        .ui
                        .set_vault_preview(preview.map(|p| mw_ui::VaultPreview {
                            item: p.item,
                            count: p.count,
                            ready: p.ready,
                        }));
                }
            }
            None => {
                // 网络在页面开着时断了。
                self.terminal = None;
                self.ui.ui.close();
                self.ui.notify(UiAction::Closed);
            }
        }
    }

    /// 处理终端页和驱动器窗口的动作。其他动作不看。
    pub(crate) fn vault_action(&mut self, game: &mut VoxelGame, action: &UiAction) {
        if self.online_vault_action(game, action) {
            return;
        }
        self.drive_action(game, action);
        self.cabinet_action(game, action);
        self.card_action(game, action);
        self.order_action(game, action);
        let Some((pos, _)) = self.terminal.as_ref() else {
            return;
        };
        let pos = *pos;
        match action {
            UiAction::VaultQuery(q) => {
                if let Some((_, f)) = self.terminal.as_mut() {
                    *f = filter(q);
                }
            }
            UiAction::VaultTake {
                fluid: false,
                key,
                amount,
            } => {
                let want = (*amount).min(u64::from(u32::MAX)) as u32;
                let got = game.vault_take_item(pos, *key, want);
                if got > 0 {
                    let rest = self
                        .ui
                        .with_survival(|s| s.give_all([ItemStack::new(ItemId(*key), got)]));
                    // 背包放不下的退回网络。
                    for st in rest {
                        game.vault_put_item(pos, st.item.0, st.count);
                    }
                }
            }
            UiAction::VaultTake {
                fluid: true,
                key,
                amount,
            } => self.take_fluid_local(game, pos, *key, *amount),
            // 网络按种类记数：带附加数据的（盘、卡、用过的工具）存进去会丢内容，不收。
            UiAction::VaultPut { slot } => {
                let stack = self.ui.with_survival(|s| s.inv.inv.get(*slot));
                if let Some(stack) = stack.filter(|s| s.data.is_none()) {
                    let put = game.vault_put_item(pos, stack.item.0, stack.count);
                    self.ui.with_survival(|s| s.inv.inv.take_from(*slot, put));
                }
            }
            UiAction::VaultPutCursor { one } => {
                let held = self.ui.with_survival(|s| s.inv.cursor.0);
                if let Some(stack) = held.filter(|s| s.data.is_none()) {
                    let n = if *one { 1 } else { stack.count };
                    let put = game.vault_put_item(pos, stack.item.0, n);
                    self.ui.with_survival(|s| {
                        let left = stack.count - put;
                        s.inv.cursor.0 = (left > 0).then(|| stack.with_count(left));
                    });
                }
            }
            // 摆放变了：下面的刷新会重算成品预览。
            UiAction::VaultPattern(_) => {}
            UiAction::VaultCraft { pattern, all } => {
                if let Some(rid) = game.vault_recipe_for_pattern(pattern) {
                    let batches = if *all {
                        game.vault_max_craft_batches(pos, &rid, self.ui.player(), true)
                    } else {
                        1
                    };
                    if batches > 0 {
                        let _ = self.ui.with_survival(|s| {
                            game.vault_craft_steps(pos, &[(rid, batches)], s.inv, true)
                        });
                    }
                }
            }
            UiAction::VaultChainCraft { steps, pull_player } => {
                let _ = self
                    .ui
                    .with_survival(|s| game.vault_craft_steps(pos, steps, s.inv, *pull_player));
            }
            UiAction::VaultOrderDispatchPlan {
                targets,
                local_steps,
                missing_patterns,
            } => self.plan_local_dispatch(game, pos, targets, local_steps, missing_patterns),
            UiAction::VaultOrderDispatchConfirm { targets } => {
                self.confirm_local_dispatch(game, pos, targets);
            }
            _ => return,
        }
        self.refresh(game);
    }
}
