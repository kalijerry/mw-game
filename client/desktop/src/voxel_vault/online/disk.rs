//! 手持盘右键盘架、手持卡右键装配台或供料口：先问哪格空着，内容到了再放。

use super::OnlineTerminal;
use crate::voxel_ui::VoxelUi;
use mw_net::VaultOp;
use mw_world::BlockPos;

impl OnlineTerminal {
    /// 先问一次盘架哪格空着。
    pub(in crate::voxel_vault) fn insert_disk(&mut self, pos: BlockPos, slot: u16) {
        self.disk = Some((pos, slot));
        self.port = Some(pos);
    }

    /// 先问一次哪个卡位空着。
    pub(in crate::voxel_vault) fn insert_card(&mut self, pos: BlockPos, slot: u16) {
        self.card = Some((pos, slot));
        self.port = Some(pos);
    }
}

impl VoxelUi {
    /// 盘架内容到了：正等着插这台时，返回要插的背包格。
    pub(crate) fn take_disk_insert(&mut self, pos: BlockPos) -> Option<u16> {
        let waiting = self.online_terminal.disk.filter(|d| d.0 == pos);
        if waiting.is_some() {
            self.online_terminal.disk = None;
        }
        waiting.map(|d| d.1)
    }

    /// 卡位内容到了：正等着往这台放卡时，返回要放的背包格。
    pub(crate) fn take_card_insert(&mut self, pos: BlockPos) -> Option<u16> {
        let waiting = self.online_terminal.card.filter(|d| d.0 == pos);
        if waiting.is_some() {
            self.online_terminal.card = None;
        }
        waiting.map(|d| d.1)
    }

    pub(crate) fn push_card_insert(&mut self, pos: BlockPos, slot: u16, card: u8) {
        let at = [pos.x, pos.y, pos.z];
        let op = VaultOp::Gear(mw_net::GearOp::CardInsert {
            provider: at,
            card,
            slot,
            stack: mw_net::Carried::default(),
        });
        self.online_terminal.ops.push((at, op));
    }

    pub(crate) fn push_disk_insert(&mut self, pos: BlockPos, slot: u16, bay: u8) {
        let op = VaultOp::Gear(mw_net::GearOp::RackInsert {
            slot,
            bay,
            disk: mw_net::Carried::default(),
        });
        self.online_terminal.ops.push(([pos.x, pos.y, pos.z], op));
    }
}
