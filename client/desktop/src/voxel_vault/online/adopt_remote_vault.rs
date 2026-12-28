//! 从 `online` 拆出：`adopt_remote_vault`、`online_vault_action`。

use super::*;

impl VoxelUi {
    /// 服务端内容到了。`open` 为真时开窗；`view` 为空表示那里不是能用的终端。
    pub(crate) fn adopt_remote_vault(
        &mut self,
        game: &VoxelGame,
        pos: BlockPos,
        view: Option<TerminalView>,
        open: bool,
    ) {
        let current = self.online_vault_pos();
        if !open && current != Some(pos) {
            return;
        }
        let Some(view) = view else {
            if current == Some(pos) {
                self.online_terminal.open = None;
                self.ui.ui.close();
                self.ui.notify(UiAction::Closed);
            }
            return;
        };
        if open && view.page.is_some() {
            self.open_remote_page(game, &view);
            self.online_terminal.open = Some((pos, all(), view));
            self.ui.notify(UiAction::Opened);
        } else if open {
            let f = all();
            let capacity = self.ui.player().inv.len();
            let fkeys = super::super::fluid::remote_fluid_keys(&view);
            self.ui.ui.open_vault(shown(game, &view, &f), capacity);
            if let Screen::Vault(s) = &mut self.ui.ui.screen {
                s.set_fluid_keys(fkeys);
            }
            let (stock, craftables) = craft::remote_catalog(game, &view);
            self.ui.ui.set_vault_catalog(stock, craftables);
            self.ui
                .ui
                .set_vault_disks(super::super::disk_bar(view.disks));
            self.online_terminal.open = Some((pos, f, view));
            self.ui.notify(UiAction::Opened);
        } else if let Some((_, f, old)) = self.online_terminal.open.as_mut() {
            let fkeys = super::super::fluid::remote_fluid_keys(&view);
            self.ui.ui.set_vault_rows(shown(game, &view, f));
            if let Screen::Vault(s) = &mut self.ui.ui.screen {
                s.set_fluid_keys(fkeys);
            }
            let (stock, craftables) = craft::remote_catalog(game, &view);
            self.ui.ui.set_vault_catalog(stock, craftables);
            self.ui
                .ui
                .set_vault_disks(super::super::disk_bar(view.disks));
            *old = view;
            self.refresh_online_craft_preview(game);
            self.advance_remote_dispatch_plan(game);
            self.update_remote_page(game);
            self.show_remote_order(game);
        }
    }

    /// 联机终端页上的动作。返回是否处理过。
    pub(in super::super) fn online_vault_action(
        &mut self,
        game: &VoxelGame,
        action: &UiAction,
    ) -> bool {
        let Some(pos) = self.online_vault_pos() else {
            return false;
        };
        let at = [pos.x, pos.y, pos.z];
        if self.online_page_action(game, at, action) || self.online_craft_action(game, at, action) {
            return true;
        }
        match action {
            UiAction::VaultQuery(q) => {
                if let Some((_, f, view)) = self.online_terminal.open.as_mut() {
                    *f = filter(q);
                    self.ui.ui.set_vault_rows(shown(game, view, f));
                }
            }
            UiAction::VaultTake {
                fluid: false,
                key,
                amount,
            } => {
                let items = game.items();
                let Some((stack, item)) = items.resource_stack(*key).zip(items.resource_name(*key))
                else {
                    return true;
                };
                let def = items.get(stack.item);
                let most = u64::from(def.max_stack.min(MAX_MOVE_QTY));
                let qty = (*amount).min(most) as u32;
                if qty > 0 {
                    self.online_terminal
                        .ops
                        .push((at, VaultOp::Take { item, qty }));
                }
            }
            UiAction::VaultTake {
                fluid: true,
                key,
                amount,
            } => {
                let fkey = self
                    .online_terminal
                    .open
                    .as_ref()
                    .and_then(|o| super::super::fluid::remote_fluid_key(&o.2, *key));
                if let Some(op) = self.plan_online_fluid_take(fkey.as_deref(), *amount) {
                    self.online_terminal.ops.push((at, op));
                }
            }
            UiAction::VaultPut { slot } => {
                let stack = self.ui.with_survival(|s| s.inv.inv.get(*slot));
                self.store_online(game, at, *slot as u16, stack, u32::MAX);
            }
            UiAction::VaultPutCursor { one } => {
                let held = self.ui.with_survival(|s| s.inv.cursor.0);
                let most = if *one { 1 } else { u32::MAX };
                self.store_online(game, at, VAULT_CURSOR, held, most);
            }
            _ => self.online_order_action(game, at, action),
        }
        true
    }
}
