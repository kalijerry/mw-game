//! 被打飞、摔下去之类离开了方块，窗口跟着关掉。
use super::VoxelUi;
use mw_play::VoxelGame;
use mw_world::BlockPos;

/// 开窗之后挪动超过这么远才可能关窗：有些窗口本来就是从远处打开的。
const MOVED: f64 = 2.0;

impl VoxelUi {
    /// 正在显示的方块窗口所指的那一格。
    fn window_block(&self) -> Option<BlockPos> {
        let pos = self.open_box_pos().or_else(|| self.open_furnace_pos());
        #[cfg(feature = "factory")]
        let pos = pos.or_else(|| self.open_machine_pos());
        pos
    }

    /// 每帧调用：离开了开窗的地方、又够不着那个方块，就按 Esc 同一条路关窗（光标上的东西回背包）。
    pub(crate) fn close_if_left_behind(&mut self, game: &VoxelGame) {
        let Some(pos) = self.window_block() else {
            self.opened_from = None;
            return;
        };
        let eye = game.player().body.eye();
        match self.opened_from {
            Some((at, from)) if at == pos => {
                if eye.distance(from) > MOVED && game.out_of_reach(pos) {
                    self.opened_from = None;
                    self.ui.close_windows();
                }
            }
            _ => self.opened_from = Some((pos, eye)),
        }
    }
}

#[cfg(all(test, feature = "factory"))]
mod tests;
