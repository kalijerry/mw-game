//! 联机终端的合成区：成品预览在本机按服务端发来的现货算，动手由服务端做。

use crate::voxel_ui::VoxelUi;
use mw_play::VoxelGame;
use mw_ui::Screen;
use std::collections::HashMap;

impl VoxelUi {
    pub(super) fn preview_remote_craft(&mut self, game: &VoxelGame) {
        let Some((_, _, view)) = self.online_terminal.open.as_ref() else {
            return;
        };
        let Screen::Vault(screen) = &self.ui.ui.screen else {
            return;
        };
        let have: HashMap<u32, u64> = view
            .lines
            .iter()
            .filter(|l| !l.fluid)
            .filter_map(|l| Some((game.items().id(&l.key)?.0, l.count)))
            .collect();
        let preview = game.craft_preview_from(&screen.pattern(), &have);
        self.ui
            .ui
            .set_vault_preview(preview.map(|p| mw_ui::VaultPreview {
                item: p.item,
                count: p.count,
                ready: p.ready,
            }));
    }
}
