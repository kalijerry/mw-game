//! 磁盘驱动器窗口和游戏之间的接线：右键盘架打开，点盘位取出或把手持的盘插进空位。
//!
//! 界面只交出意图（`DriveEject`、`DriveInsert`），这里借游戏的盘架入口执行，再把新盘位换给界面。

use crate::voxel_ui::VoxelUi;
use mw_play::{DriveSlot, Mode, VoxelGame};
use mw_ui::{DriveDisk, UiAction};
use mw_world::BlockPos;

fn disks(slots: Vec<Option<DriveSlot>>) -> Vec<Option<DriveDisk>> {
    slots
        .into_iter()
        .map(|d| {
            d.map(|d| DriveDisk {
                item: d.item,
                name: d.name,
                used: d.used,
                cap: d.cap,
                fluid: d.fluid,
            })
        })
        .collect()
}

impl VoxelUi {
    /// 位置是盘架就打开驱动器窗口，返回是否打开了。
    pub(crate) fn open_drive(&mut self, game: &mut VoxelGame, pos: BlockPos) -> bool {
        let Some(slots) = game.drive_slots(pos) else {
            return false;
        };
        self.ui.ui.open_drive(disks(slots));
        self.drive = Some(pos);
        self.ui.notify(UiAction::Opened);
        true
    }

    fn refresh_drive(&mut self, game: &mut VoxelGame) {
        let Some(pos) = self.drive else { return };
        match game.drive_slots(pos) {
            Some(slots) => self.ui.ui.set_drive_disks(disks(slots)),
            None => {
                // 盘架在窗口开着时被拆了。
                self.drive = None;
                self.ui.ui.close();
                self.ui.notify(UiAction::Closed);
            }
        }
    }

    /// 驱动器窗口的动作：取出盘放进背包（放不下就插回原位），或把手持的盘插进空位。
    pub(crate) fn drive_action(&mut self, game: &mut VoxelGame, action: &UiAction) {
        let Some(pos) = self.drive else { return };
        match action {
            UiAction::DriveEject { slot } => {
                if let Some(stack) = game.drive_eject(pos, *slot) {
                    let rest = self.ui.with_survival(|s| s.give_all([stack]));
                    if !rest.is_empty() {
                        game.drive_insert(pos, *slot, stack);
                    }
                }
            }
            UiAction::DriveInsert { slot } => {
                let held = self.ui.with_survival(|s| s.inv.held());
                if held.is_some_and(|h| game.drive_insert(pos, *slot, h)) {
                    self.ui.with_survival(|s| {
                        if s.mode == Mode::Survival {
                            let at = s.inv.selected;
                            s.inv.inv.take_from(at, 1);
                        }
                    });
                }
            }
            _ => return,
        }
        self.refresh_drive(game);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_net::{Carried, GearOp, VaultOp};
    use mw_net_glue::Stepper;
    use mw_stream::StreamConfig;
    use mw_ui::Screen;

    const DISK: &str = "vault_disk_1";

    /// 进程内服务开一个新世界。
    fn bench(dir: &std::path::Path) -> Stepper {
        mw_network::authority::create_world(dir, 2026).unwrap();
        let view = StreamConfig {
            radius_h: 2,
            radius_v: 2,
            threads: 2,
            ..StreamConfig::default()
        };
        Stepper::open(dir, view).unwrap()
    }

    /// 背包里那张盘在第几格。
    fn disk_slot(b: &Stepper) -> usize {
        let item = b.items.id(DISK).unwrap();
        let mut slots = b.inv.inv.slots().iter();
        slots
            .position(|s| s.is_some_and(|s| s.item == item))
            .unwrap()
    }

    /// 界面背包照服务端的抄一份，手持选在 `selected`。
    fn mirror(vui: &mut VoxelUi, b: &Stepper, selected: usize) {
        vui.ui.with_survival(|s| {
            *s.inv = b.inv.clone();
            s.inv.selected = selected;
        });
    }

    /// 窗口动作翻成命令发给服务端，再把新内容交回界面。
    fn act(vui: &mut VoxelUi, b: &mut Stepper, rack: BlockPos, action: UiAction) {
        vui.vault_action(&mut b.game, &action);
        let ops = vui.take_vault_ops();
        assert_eq!(ops.len(), 1, "{action:?}");
        for (_, op) in ops {
            b.vault_op(rack, op).unwrap();
        }
        let view = b.vault(rack, None).unwrap();
        vui.adopt_remote_vault(&b.game, rack, view, false);
    }

    #[test]
    fn drive_window_ejects_a_disk_to_the_bag_and_inserts_the_held_one_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut b = bench(dir.path());
        let rack = b.at(2, 0, 0);
        b.set([2, 0, 0], "base:vault_rack").unwrap();
        b.beats(20).unwrap();
        b.hold(DISK, 1).unwrap();
        let op = GearOp::RackInsert {
            slot: disk_slot(&b) as u16,
            bay: 2,
            disk: Carried::default(),
        };
        b.vault_op(rack, VaultOp::Gear(op)).unwrap();
        b.until("盘离手", |b| b.count(DISK) == 0).unwrap();

        let mut vui = VoxelUi::new(&b.game).unwrap();
        vui.set_online(true);
        vui.open_requested_terminal(&mut b.game, Some(rack), &mut Vec::new());
        assert_eq!(vui.take_vault_request(), Some(rack));
        let view = b.vault(rack, None).unwrap();
        vui.adopt_remote_vault(&b.game, rack, view, true);
        let Screen::Drive(s) = &vui.ui.ui.screen else {
            panic!("盘架应当开驱动器窗口")
        };
        assert!(s.disks()[2].is_some() && s.disks()[0].is_none());
        assert_eq!(s.totals().1, 6_000, "一级物品盘容量 6,000");

        mirror(&mut vui, &b, 0);
        act(&mut vui, &mut b, rack, UiAction::DriveEject { slot: 2 });
        b.until("盘进了背包", |b| b.count(DISK) == 1).unwrap();
        let Screen::Drive(s) = &vui.ui.ui.screen else {
            panic!()
        };
        assert!(s.disks()[2].is_none(), "窗口显示取后的盘位");

        let held = disk_slot(&b);
        mirror(&mut vui, &b, held);
        act(&mut vui, &mut b, rack, UiAction::DriveInsert { slot: 5 });
        b.until("盘离手", |b| b.count(DISK) == 0).unwrap();
        let Screen::Drive(s) = &vui.ui.ui.screen else {
            panic!()
        };
        assert!(s.disks()[5].is_some(), "手持的盘插进了空位");
    }
}
