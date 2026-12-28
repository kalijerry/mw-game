//! 联机库网终端的转发：右键终端先问服务端，页面上的存取发成库网命令，命令落定后重新问，
//! 页面开着时也按固定间隔刷新。

use super::RemoteInv;
use crate::voxel_app::wire::Wire;
use crate::voxel_ui::VoxelUi;
use mw_net::{
    NetSession, RemotePage, SessionCmd, SessionEvent, TerminalView, VaultOp, VAULT_CURSOR,
};
use mw_ui::i18n::{tr, tr_args};
use mw_world::{BlockPos, Coord};

/// 页面开着时的刷新间隔，毫秒。
const REFRESH_MS: f32 = 1000.0;

#[derive(Default)]
pub(super) struct VaultSync {
    /// 问过服务端、等着开窗的终端。
    awaiting: Option<BlockPos>,
    /// 发过命令，落定后重新问一次。
    dirty: bool,
    since_ms: f32,
}

/// 每帧在背包操作发完之后调用。
pub(super) fn forward(session: &NetSession, vui: &mut VoxelUi, inv: &mut RemoteInv, dt: f32) {
    if let Some(pos) = vui.take_vault_request() {
        session.query_vault([pos.x, pos.y, pos.z], None);
        inv.vault.awaiting = Some(pos);
    }
    let ops = vui.take_vault_ops();
    // 按背包格取东西时，光标上拿着的那堆服务端还算在光标里，先收回背包。
    // 直接存光标上那堆的命令除外。
    if ops.iter().any(|(_, op)| match op {
        VaultOp::Put { slot, .. } => *slot != VAULT_CURSOR,
        VaultOp::TakeFluid { .. }
        | VaultOp::Gear(_)
        | VaultOp::Craft { .. }
        | VaultOp::CraftRecipe { .. }
        | VaultOp::ChainCraft { .. } => true,
        _ => false,
    }) {
        if let Some(key) = session.send(SessionCmd::GridClear) {
            inv.pending.insert(key);
        }
    }
    for (pos, op) in ops {
        let moves = matches!(op, VaultOp::Take { .. } | VaultOp::Put { .. });
        if let Some(key) = session.send(SessionCmd::Vault { pos, op }) {
            inv.pending.insert(key);
            if moves {
                inv.predicted.insert(key);
            }
            inv.vault.dirty = true;
        }
    }
    if !inv.settled() {
        return;
    }
    if let Some(pos) = vui.take_port_query() {
        session.query_vault([pos.x, pos.y, pos.z], None);
    }
    let Some(pos) = vui.online_vault_pos() else {
        inv.vault.dirty = false;
        inv.vault.since_ms = 0.0;
        return;
    };
    inv.vault.since_ms += dt * 1000.0;
    inv.vault.dirty |= vui.take_vault_refresh();
    if inv.vault.dirty || inv.vault.since_ms >= REFRESH_MS {
        inv.vault.dirty = false;
        inv.vault.since_ms = 0.0;
        session.query_vault([pos.x, pos.y, pos.z], vui.online_plan_ask());
    }
}

impl Wire<'_> {
    /// 库网终端的联机事件。
    pub(in crate::voxel_app) fn on_vault_event(&mut self, ev: SessionEvent) {
        match ev {
            SessionEvent::VaultContents { pos, view } => self.on_vault_contents(pos, view),
            SessionEvent::VaultQueryFailed { pos, error } => self.on_vault_failed(pos, &error),
            _ => {}
        }
    }

    /// 服务端终端内容到了。
    fn on_vault_contents(&mut self, pos: [Coord; 3], view: Option<TerminalView>) {
        let pos = BlockPos::new(pos[0], pos[1], pos[2]);
        if let Some(RemotePage::Port {
            import,
            cards,
            slots,
            invert,
            fluid,
            items,
        }) = view.as_ref().and_then(|v| v.page.as_ref())
        {
            let only_cards = *import || self.vui.port_cards_asked();
            // 导出口只有一格时沿用单样的说法，名单多于一格时列出来。
            let listed = *import || *slots > 1;
            if listed && (!self.vui.port_cards_asked() || !items.is_empty()) {
                let notice = self.game.port_list_notice(*import, *slots, *invert, items);
                self.notices.push(notice);
            } else if !only_cards {
                let asked = self.vui.port_asked();
                let item = items.first().map_or("", String::as_str);
                let notice = self.game.port_notice(pos, fluid, item, asked);
                self.notices.push(notice);
            }
            if only_cards || *cards > 0 {
                let notice = self.game.port_speed_notice(*import, *cards);
                self.notices.push(notice);
            }
            return;
        }
        if let Some(RemotePage::Bulk {
            layers,
            item,
            used,
            cap,
            void_overflow,
        }) = view.as_ref().and_then(|v| v.page.as_ref())
        {
            self.inv.vault.awaiting = None;
            let notice = self
                .game
                .bulk_notice(*layers, item, *used, *cap, *void_overflow);
            self.notices.push(notice);
            return;
        }
        if let Some(RemotePage::Signal {
            item,
            target,
            level,
        }) = view.as_ref().and_then(|v| v.page.as_ref())
        {
            self.inv.vault.awaiting = None;
            let notice = self.game.signal_port_notice(item, *target, *level);
            self.notices.push(notice);
            return;
        }
        if let Some(RemotePage::Provider { group, .. }) =
            view.as_ref().and_then(|v| v.page.as_ref())
        {
            if let Some(slot) = self.vui.take_card_insert(pos) {
                let (card, notice) = self.game.online_card_slot(&group.cards);
                if let Some(card) = card {
                    self.vui.push_card_insert(pos, slot, card);
                }
                self.notices.push(notice);
                return;
            }
        }
        if let Some(RemotePage::Notice(lines)) = view.as_ref().and_then(|v| v.page.as_ref()) {
            // 刷新时重复的同一句不再弹；开着的窗口关掉。
            let asked = self.inv.vault.awaiting == Some(pos);
            if asked || self.vui.online_vault_pos() == Some(pos) {
                self.notices.push(lines.join("；"));
            }
            self.inv.vault.awaiting = None;
            self.vui.adopt_remote_vault(self.game, pos, None, false);
            return;
        }
        if let Some(RemotePage::Drive(bays)) = view.as_ref().and_then(|v| v.page.as_ref()) {
            if let Some(slot) = self.vui.take_disk_insert(pos) {
                let (bay, notice) = self.game.online_disk_bay(bays);
                if let Some(bay) = bay {
                    self.vui.push_disk_insert(pos, slot, bay);
                }
                self.notices.push(notice);
                return;
            }
        }
        let open = self.inv.vault.awaiting == Some(pos);
        if open {
            self.inv.vault.awaiting = None;
            if view.is_none() {
                self.notices.push(tr("desk.net.vault_offline"));
            }
        } else if !self.inv.settled() {
            // 还有命令在途时这份是旧快照，落定后会再取一次。
            return;
        }
        self.vui.adopt_remote_vault(self.game, pos, view, open);
    }

    /// 终端查询失败。
    fn on_vault_failed(&mut self, pos: [Coord; 3], error: &str) {
        if self.inv.vault.awaiting == Some(BlockPos::new(pos[0], pos[1], pos[2])) {
            self.inv.vault.awaiting = None;
            self.notices
                .push(tr_args("desk.net.vault_failed", &[("error", error)]));
        }
    }
}
