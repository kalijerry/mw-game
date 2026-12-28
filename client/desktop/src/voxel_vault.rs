//! 库网终端页和游戏之间的接线：联机终端的打开、查询、取出和存回。
//!
//! 界面只交出意图，这里借联机终端的入口发出命令，再把新条目换给界面。

mod fluid;
mod online;

use crate::voxel_ui::VoxelUi;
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
                if let Some(copy) = game.online_memory_use(pos, held) {
                    let slot = self.ui.with_survival(|s| s.inv.selected);
                    self.online_terminal.memory(pos, slot as u16, copy);
                    return;
                }
                if game.holds_fluid_disk(held) {
                    let slot = self.ui.with_survival(|s| s.inv.selected);
                    let pour = game.player().body.crouching;
                    self.online_terminal.disk_fluid(pos, slot as u16, pour);
                    return;
                }
                if let Some(toggle) = game.online_bulk_look(pos, held) {
                    self.online_terminal.bulk_look(pos, toggle);
                    return;
                }
                if game.online_rack_takes(pos, held) {
                    let slot = self.ui.with_survival(|s| s.inv.selected);
                    self.online_terminal.insert_disk(pos, slot as u16);
                    return;
                }
                match game.online_card_use(pos, held) {
                    Some(Ok(())) => {
                        let slot = self.ui.with_survival(|s| s.inv.selected);
                        self.online_terminal.insert_card(pos, slot as u16);
                        return;
                    }
                    Some(Err(notice)) => {
                        notices.push(notice);
                        return;
                    }
                    None => {}
                }
                match game.online_bulk_lock(pos, held) {
                    Some((item, notice)) => {
                        if item.is_some() {
                            self.online_terminal.bulk_lock(pos, item);
                        }
                        notices.push(notice);
                    }
                    // 接口和接入点：手持功能卡装一张，潜行空手全部取出。
                    None if game.fits_card(pos, held)
                        || (game.takes_port_cards(held)
                            && (game.online_card_port(pos) || game.online_point(pos))) =>
                    {
                        let slot = self.ui.with_survival(|s| s.inv.selected);
                        let add = held.map(|_| slot as u16);
                        self.online_terminal.port_cards(pos, add);
                        // 接入点右键本来是开终端，装卸卡时不开。
                        if game.online_card_port(pos) {
                            self.online_terminal.show_cards(pos);
                        }
                    }
                    // 导入口空手只看现状，拿着东西改名单。
                    None if game.online_import_port(pos) => match game.online_port_item(held) {
                        Some(item) => self.online_terminal.use_port(pos, Some(item)),
                        None => self.online_terminal.show_cards(pos),
                    },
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
            }
        }
    }

    /// 库网终端的动作；联机终端页处理，其余动作没有去处。
    pub(crate) fn vault_action(&mut self, game: &mut VoxelGame, action: &UiAction) {
        self.online_vault_action(game, action);
    }
}
