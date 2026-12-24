//! 从 `voxel_ui` 拆出：`run`、`take_actions`。

use super::*;

impl VoxelUi {
    /// 画一帧界面。箱子或机器窗口打开时借出对应容器，帧末把变化写回。
    pub fn run(
        &mut self,
        game: &mut VoxelGame,
        ctx: &egui::Context,
        raw: egui::RawInput,
        extra: &dyn Fn(&egui::Context),
    ) -> egui::FullOutput {
        let mut raw = Some(raw);
        self.sync_diet_view(game);
        self.refresh_casting(game);
        self.refresh_enchant(game);
        self.refresh_trade(game);
        self.snapshot_window(game);
        if let Some(full) = self.run_furnace(game, ctx, &mut raw, extra) {
            return full;
        }
        if let Some(full) = self.run_chest(game, ctx, &mut raw, extra) {
            return full;
        }
        #[cfg(feature = "farm")]
        if let Some(full) = self.run_basket(ctx, &mut raw, extra) {
            return full;
        }
        #[cfg(feature = "factory")]
        if let Some(full) = self.run_remote_machine(game, ctx, &mut raw, extra) {
            return full;
        }
        #[cfg(feature = "factory")]
        if let Some(full) = self.run_machine(game, ctx, &mut raw, extra) {
            return full;
        }
        let ui = &mut self.ui;
        let full = ctx.run_ui(raw.take().unwrap_or_default(), |root| {
            let c = root.ctx();
            ui.run(c);
            self.lock.draw(c, game, ui, self.local.online, true);
            #[cfg(feature = "factory")]
            self.controller.draw(c, ui);
            #[cfg(feature = "factory")]
            self.script.draw(c, ui);
            extra(c);
        });
        #[cfg(feature = "factory")]
        self.apply_controller(game);
        #[cfg(feature = "factory")]
        self.apply_script(game);
        full
    }

    /// 取走界面产生的动作。窗口关闭后忘掉目标位置，丢出的物品由调用方扔进世界。
    pub fn take_actions(&mut self) -> Vec<UiAction> {
        let actions = self.ui.take_actions();
        if actions.contains(&UiAction::Closed) {
            #[cfg(feature = "factory")]
            {
                self.machine = None;
                self.forget_remote_machine();
            }
            self.lock = Default::default();
            #[cfg(feature = "factory")]
            {
                self.controller = Default::default();
                self.script = Default::default();
            }
            self.casting = None;
            self.enchant = None;
            self.trading = None;
            self.chest = None;
            #[cfg(feature = "farm")]
            {
                self.basket = None;
            }
            self.furnace = None;
            #[cfg(feature = "vault")]
            {
                self.terminal = None;
                self.drive = None;
                self.cabinet = None;
                self.cards = None;
            }
        }
        actions
    }
}
