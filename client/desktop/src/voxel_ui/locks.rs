//! 箱罐放置者的授权侧栏面板状态与命令桥接（绘制实现见 `locks_draw`）。

use super::locks_draw::controls;
use super::VoxelUi;
use mw_play::{ContainerOp, LockWindow, VoxelGame};
use mw_world::{BlockPos, Coord};

#[derive(Default)]
pub(super) struct LockPanel {
    pos: Option<BlockPos>,
    tank: bool,
    remote: Option<LockWindow>,
    input: String,
    pending: Option<(BlockPos, ContainerOp)>,
}

impl LockPanel {
    pub(super) fn open(&mut self, pos: BlockPos, tank: bool, access: Option<LockWindow>) {
        if self.pos != Some(pos) {
            self.input.clear();
        }
        self.pos = Some(pos);
        self.tank = tank;
        self.remote = access;
    }

    /// 合成器窗口的指令走同一个容器命令队列。
    pub(super) fn queue(&mut self, pos: BlockPos, op: ContainerOp) {
        self.pending = Some((pos, op));
    }

    #[cfg(feature = "factory")]
    pub(super) fn tank_pos(&self) -> Option<BlockPos> {
        self.pos.filter(|_| self.tank)
    }

    pub(super) fn draw(
        &mut self,
        ctx: &egui::Context,
        game: &VoxelGame,
        ui: &mut crate::gameui::GameUi,
        online: bool,
        tank: bool,
    ) {
        let Some(pos) = self.pos.filter(|_| self.tank == tank) else {
            return;
        };
        let Some(access) = (if online {
            self.remote.as_ref()
        } else {
            game.lock_window(pos)
        }) else {
            return;
        };
        let look = ui.ui.settings.look();
        let mut sounds = Vec::new();
        if let Some(op) = controls(ctx, access, look, &mut self.input, &mut sounds) {
            self.pending = Some((pos, op));
        }
        ui.push_sounds(sounds);
    }
}

impl VoxelUi {
    /// 取出授权面板这一帧发出的动作，走背包和容器共用的命令队列。
    pub(crate) fn take_lock_cmd(&mut self) -> Option<(BlockPos, ContainerOp)> {
        self.lock.pending.take()
    }

    /// 刷新被拒（例如授权被撤回）时关闭同一坐标的窗口。
    pub(crate) fn close_lock_target(&mut self, [x, y, z]: [Coord; 3]) {
        if self.lock.pos == Some(BlockPos::new(x, y, z)) {
            self.lock = LockPanel::default();
            self.ui.ui.close();
            self.ui.notify(mw_ui::UiAction::Closed);
        }
    }
}

#[test]
fn owner_panel_draws_grants_and_refresh_does_not_erase_edited_number() {
    use mw_ui::skin::Look;
    let mut access = LockWindow::placed(1);
    assert!(access.install(1, true));
    assert!(access.edit(1, false, 23, true));
    assert!(access.edit(1, true, 4, true));
    let mut panel = LockPanel::default();
    let pos = BlockPos::new(3, 64, 2);
    panel.open(pos, true, Some(access.clone()));
    panel.input = "24".to_owned();
    let (data, _) = LockWindow::window(&access.owner_window(vec![3], 1)).unwrap();
    panel.open(pos, true, data);
    assert_eq!(panel.input, "24");
    for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
        let ctx = egui::Context::default();
        let mut sounds = Vec::new();
        let _ = ctx.run_ui(Default::default(), |_| {
            assert!(controls(
                &ctx,
                panel.remote.as_ref().unwrap(),
                look,
                &mut panel.input,
                &mut sounds
            )
            .is_none());
        });
        assert!(sounds.is_empty());
    }
    assert_eq!(panel.remote, Some(access));
}
