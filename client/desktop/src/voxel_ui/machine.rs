//! 工厂机器窗口接线：仅在启用 `factory` 特性时依赖 `mw-machine-ui`。

mod adapter;
mod generator;
mod meter;
mod remote;

pub use remote::MachineCmd;
pub(super) use remote::RemoteMachine;
pub(super) use remote::{KIND_CONFIGURE, KIND_INSERT, KIND_TAKE, KIND_WITHDRAW};

use super::VoxelUi;
use mw_play::VoxelGame;
use mw_ui::UiAction;
use mw_world::BlockPos;

impl VoxelUi {
    /// 快捷栏当前格是空的。
    pub fn hand_is_empty(&mut self) -> bool {
        self.ui
            .with_survival(|s| s.inv.inv.get(s.inv.selected).is_none())
    }

    pub(super) fn open_machine(&mut self, game: &mut VoxelGame, pos: BlockPos) {
        self.open_meter(game, pos);
    }

    pub(super) fn run_machine(
        &mut self,
        game: &mut VoxelGame,
        ctx: &egui::Context,
        raw: &mut Option<egui::RawInput>,
        extra: &dyn Fn(&egui::Context),
    ) -> Option<egui::FullOutput> {
        let pos = self.machine.filter(|_| self.ui.machine_open())?;
        if game.readout_window(pos).is_some() {
            return self.run_meter(game, ctx, raw, extra, pos);
        }
        // 单机的机器窗口已删：这里没有可画的机器，关窗。
        self.machine = None;
        self.ui.ui.close();
        self.ui.notify(UiAction::Closed);
        None
    }

    /// 已成形设备窗口里点“补盖厂房”：走与搭建清单相同的权限与运料路径。
    pub fn cover_open_hall(&mut self, game: &mut VoxelGame) -> Option<String> {
        let pos = self
            .remote_machine
            .as_ref()
            .filter(|_| self.ui.machine_open())
            .map(|m| m.pos)
            .or_else(|| self.machine.filter(|_| self.ui.machine_open()))?;
        if !game.has_hall(pos) {
            return None;
        }
        self.press_build(game, pos, true)
    }
}
