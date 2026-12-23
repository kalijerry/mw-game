//! 机柜窗口和游戏之间的接线：右键机柜打开；点插槽时手持部件就装入，否则拆下放进背包。

use crate::voxel_ui::VoxelUi;
use mw_play::{CabinetPanel, Mode, VoxelGame};
use mw_ui::{CabinetData, CabinetPart, UiAction};
use mw_world::BlockPos;

fn data(panel: CabinetPanel) -> CabinetData {
    CabinetData {
        slots: panel
            .slots
            .into_iter()
            .map(|s| {
                let part =
                    |p: Option<(u32, String)>| p.map(|(item, name)| CabinetPart { item, name });
                s.parts.into_iter().map(part).collect()
            })
            .collect(),
        units: panel.units,
        order_slots: panel.order_slots,
        power: panel.power,
    }
}

impl VoxelUi {
    /// 位置是机柜就打开机柜窗口，返回是否打开了。
    pub(crate) fn open_cabinet(&mut self, game: &mut VoxelGame, pos: BlockPos) -> bool {
        let Some(panel) = game.cabinet_panel(pos) else {
            return false;
        };
        self.ui.ui.open_cabinet(data(panel));
        self.cabinet = Some(pos);
        self.ui.notify(UiAction::Opened);
        true
    }

    /// 机柜窗口的点击。
    pub(crate) fn cabinet_action(&mut self, game: &mut VoxelGame, action: &UiAction) {
        let (Some(pos), UiAction::CabinetClick { slot }) = (self.cabinet, action) else {
            return;
        };
        let held = self.ui.with_survival(|s| s.inv.held());
        if held.is_some_and(|h| game.cabinet_put(pos, *slot, h)) {
            self.ui.with_survival(|s| {
                if s.mode == Mode::Survival {
                    let at = s.inv.selected;
                    s.inv.inv.take_from(at, 1);
                }
            });
        } else {
            let parts = game.cabinet_take(pos, *slot);
            let rest = self.ui.with_survival(|s| s.give_all(parts));
            game.cabinet_park(rest);
        }
        match game.cabinet_panel(pos) {
            Some(panel) => self.ui.ui.set_cabinet(data(panel)),
            None => {
                // 机柜在窗口开着时被拆了。
                self.cabinet = None;
                self.ui.ui.close();
                self.ui.notify(UiAction::Closed);
            }
        }
    }
}
