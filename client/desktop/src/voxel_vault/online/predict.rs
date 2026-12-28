//! 存取的本机预测：命令发出时先改背包和终端里的数量，不等服务端来回。
//!
//! 服务端的内容和背包到了以后整份覆盖这里的结果；命令被拒时由转发层装回原背包。

use mw_items::ItemStack;
use mw_net::{RemoteLine, TerminalView, VaultOp, VAULT_CURSOR};
use mw_play::VoxelGame;
use mw_ui::Screen;
use mw_world::Coord;

use crate::voxel_ui::VoxelUi;

/// 终端里这种物品加上或减去 `n` 个；用空且做不出来的行去掉。
fn shift_stock(view: &mut TerminalView, key: &str, n: u64, add: bool) {
    let at = view.lines.iter().position(|l| !l.fluid && l.key == key);
    match at {
        Some(i) => {
            let line = &mut view.lines[i];
            line.count = if add {
                line.count.saturating_add(n)
            } else {
                line.count.saturating_sub(n)
            };
            if line.count == 0 && !line.craftable {
                view.lines.remove(i);
            }
        }
        None if add => view.lines.push(RemoteLine {
            key: key.to_owned(),
            fluid: false,
            count: n,
            craftable: false,
        }),
        None => {}
    }
}

impl VoxelUi {
    /// 取出：只要背包放得下的部分，服务端放不下整笔会拒绝。
    pub(super) fn take_online(
        &mut self,
        game: &VoxelGame,
        at: [Coord; 3],
        mut stack: ItemStack,
        item: String,
        qty: u32,
    ) {
        let items = game.items();
        stack.count = qty;
        let got = self.ui.with_survival(|s| {
            let left = s.inv.give(items, stack);
            qty - left.map_or(0, |l| l.count)
        });
        if got == 0 {
            return;
        }
        if let Some((_, _, view)) = self.online_terminal.open.as_mut() {
            shift_stock(view, &item, u64::from(got), false);
        }
        self.online_terminal
            .ops
            .push((at, VaultOp::Take { item, qty: got }));
        self.redraw_online(game);
    }

    /// 存入：背包那一格或光标上先扣掉，终端里先加上。
    pub(super) fn predict_put(&mut self, game: &VoxelGame, slot: u16, stack: &ItemStack, n: u32) {
        self.ui.with_survival(|s| {
            let held = if slot == VAULT_CURSOR {
                s.inv.cursor.0
            } else {
                s.inv.inv.get(usize::from(slot))
            };
            let rest = held.and_then(|mut h| {
                h.count = h.count.saturating_sub(n);
                (h.count > 0).then_some(h)
            });
            if slot == VAULT_CURSOR {
                s.inv.cursor.0 = rest;
            } else {
                s.inv.inv.set(usize::from(slot), rest);
            }
        });
        let items = game.items();
        let name = items
            .resource_key(*stack)
            .and_then(|k| items.resource_name(k));
        if let Some((name, (_, _, view))) = name.zip(self.online_terminal.open.as_mut()) {
            shift_stock(view, &name, u64::from(n), true);
        }
    }

    /// 按改过的内容重排网格、配方库存和成品预览。
    pub(super) fn redraw_online(&mut self, game: &VoxelGame) {
        let Some((_, filter, view)) = self.online_terminal.open.as_ref() else {
            return;
        };
        if !matches!(self.ui.ui.screen, Screen::Vault(_)) {
            return;
        }
        let rows = super::shown(game, view, filter);
        let (stock, craftables) = super::craft::remote_catalog(game, view);
        self.ui.ui.set_vault_rows(rows);
        self.ui.ui.set_vault_catalog(stock, craftables);
        self.refresh_online_craft_preview(game);
    }
}
