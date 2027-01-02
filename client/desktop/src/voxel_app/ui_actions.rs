//! 界面动作的执行：窗口开关、存档退出，以及各玩法窗口提交的操作。

use super::{Instant, Play};
use mw_ui::UiAction;
use winit::event_loop::ActiveEventLoop;

impl Play {
    /// 界面打开时释放鼠标，关闭后重新捕获；设置落盘；退出前存档。
    pub(super) fn ui_action(&mut self, events: &ActiveEventLoop, action: UiAction) {
        #[cfg(feature = "vault")]
        {
            self.vui.vault_action(&mut self.game, &action);
            if let Some(notice) = self.vui.take_vault_notice() {
                self.push_notice(notice);
            }
        }
        match action {
            UiAction::Opened => {
                if let mw_ui::Screen::Menu(menu) = &mut self.vui.ui.ui.screen {
                    if let Some(state) = self.gpu.shader_packs(None) {
                        menu.update_shader_packs(state);
                    }
                }
                self.vui
                    .ui
                    .ui
                    .set_recent_sounds(self.overlay.sfx.recent_sounds());
                self.sync_cursor();
            }
            UiAction::Closed => {
                self.last = Instant::now();
                self.sync_cursor();
                self.save_settings_now();
            }
            UiAction::Dispose { recover } => self.vui.apply_disposal(&mut self.game, recover),
            UiAction::Casting(cmd) => self.vui.apply_casting(&mut self.game, cmd),
            UiAction::Cartography(cmd) => {
                let verb = match cmd {
                    mw_ui::CartographyCmd::ScaleUp => "scale",
                    mw_ui::CartographyCmd::Clone => "clone",
                    mw_ui::CartographyCmd::Lock => "lock",
                };
                if let (Some(session), Some(pos)) = (&self.net, self.game.cartography_table_pos()) {
                    session.send(mw_net::SessionCmd::Intent {
                        system: "cartography".into(),
                        verb: verb.into(),
                        arg: format!("{} {} {}", pos[0], pos[1], pos[2]),
                    });
                }
            }
            UiAction::Enchant(cmd) => self.vui.apply_enchant(&mut self.game, cmd),
            UiAction::Fleet(cmd) => self.handle_fleet_cmd(cmd),
            UiAction::RunAction(id) => self.run_action(&id),
            UiAction::WheelChanged(_) => self.save_settings_now(),
            UiAction::BookmarksChanged => {}
            UiAction::CopyClipboard(_) | UiAction::RequestPaste => {
                super::clipboard::handle_clipboard_action(self.gui.egui_ctx(), &action);
            }
            UiAction::FillRecipe {
                recipe_id,
                dim,
                mode,
            } => self.vui.queue_fill_recipe(&self.game, recipe_id, dim, mode),
            UiAction::ChainCraft(spec) => self.vui.queue_chain_craft(&self.game, spec),
            UiAction::SaveGame => self.save_manually(),
            UiAction::Quest(command) => self.send_quest(command),
            UiAction::QuestTracked => self.save_settings_now(),
            UiAction::LanOpen {
                name,
                password,
                cheats,
            } => self.open_lan(name, password, cheats),
            UiAction::LanClose => self.close_lan(),
            UiAction::QuitToTitle => {
                self.save_on_exit();
                self.leave = true;
            }
            // 宿主侧的导入与授权还没接上，页面上这些按钮目前不可用（决策 0021）。
            UiAction::ShaderPack(action) => {
                if let mw_ui::Screen::Menu(menu) = &mut self.vui.ui.ui.screen {
                    if let Some(state) = self.gpu.shader_packs(Some(action)) {
                        menu.update_shader_packs(state);
                    }
                }
            }
            UiAction::OpenPerfTest => {
                self.save_settings_now();
                self.save_on_exit();
                self.leave = true;
                self.perf = true;
            }
            UiAction::ExitGame => {
                self.save_on_exit();
                events.exit();
            }
            UiAction::Restart => {
                self.save_settings_now();
                self.save_on_exit();
                crate::restart::request();
                events.exit();
            }
            #[cfg(feature = "factory")]
            UiAction::ApplyTag(c) => {
                let note = self.vui.apply_tag(&mut self.game, c);
                self.push_notice(note);
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyTag(_) => {}
            #[cfg(feature = "factory")]
            UiAction::ApplyLists(c) => {
                let note = self.vui.apply_lists(&mut self.game, c);
                self.push_notice(note);
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyLists(_) => {}
            #[cfg(feature = "factory")]
            UiAction::ApplyForm(c) => {
                let note = self.vui.apply_form(c);
                self.push_notice(note);
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyForm(_) => {}
            UiAction::SitePress(i) if self.vui.trading() => self.vui.trade(&mut self.game, i),
            #[cfg(feature = "factory")]
            UiAction::SitePress(i) => {
                if let Some(at) = self.vui.site_bottleneck(i) {
                    let player = self.game.player().body.pos;
                    self.vui.ui.ui.close();
                    self.overlay.locate_bottleneck((player.x, player.z), at);
                    self.sync_cursor();
                } else if let Some(note) = self.vui.press_site(&mut self.game, i) {
                    self.push_notice(note);
                }
            }
            #[cfg(not(feature = "factory"))]
            UiAction::SitePress(_) => {}
            #[cfg(feature = "factory")]
            UiAction::CoverHall => {
                if let Some(note) = self.vui.cover_open_hall(&mut self.game) {
                    self.push_notice(note);
                }
            }
            #[cfg(not(feature = "factory"))]
            UiAction::CoverHall => {}
            #[cfg(feature = "factory")]
            UiAction::ApplyRoute(c) => {
                let note = self.vui.apply_route(c);
                self.push_notice(note);
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyRoute(_) => {}
            #[cfg(feature = "factory")]
            UiAction::Frequency { pos, spec } => {
                if !self.vui.apply_frequency(&mut self.game, pos, spec) {
                    self.push_notice(mw_ui::i18n::tr("ui.freq.failed"));
                }
            }
            #[cfg(not(feature = "factory"))]
            UiAction::Frequency { .. } => {}
            // 库网终端的动作在 `VoxelUi::vault_action` 里处理。
            UiAction::VaultQuery(_)
            | UiAction::VaultTake { .. }
            | UiAction::VaultPut { .. }
            | UiAction::VaultPutCursor { .. }
            | UiAction::VaultPattern(_)
            | UiAction::VaultCraft { .. }
            | UiAction::VaultChainCraft { .. }
            | UiAction::VaultOrderDispatchPlan { .. }
            | UiAction::VaultOrderDispatchConfirm { .. }
            | UiAction::PatternEdit(_)
            | UiAction::PatternWrite(_)
            | UiAction::PatternTake { .. }
            | UiAction::PatternPut { .. }
            | UiAction::CardPut { .. }
            | UiAction::OrderOpen { .. }
            | UiAction::OrderJobs
            | UiAction::OrderPlan { .. }
            | UiAction::OrderKeep { .. }
            | UiAction::OrderStart { .. }
            | UiAction::OrderCancel { .. }
            | UiAction::DriveEject { .. }
            | UiAction::DrivePriority { .. }
            | UiAction::DrivePartition { .. }
            | UiAction::DriveInsert { .. }
            | UiAction::CabinetClick { .. } => {}
            UiAction::SettingsChanged(_) => {
                self.apply_settings();
                self.overlay
                    .sfx
                    .preview_slider_change(&self.vui.ui.ui.settings);
            }
            UiAction::PreviewSound { id, channel } => {
                let notice = self.overlay.sfx.preview_sound(&id, channel);
                self.vui.ui.ui.set_sound_mute_notice(notice);
            }
            #[cfg(feature = "lab")]
            UiAction::ToggleLab(row, on) => {
                if let Some(gpu) = self.gpu.as_wgpu_mut() {
                    crate::lab::toggle(row, on, gpu, &self.game);
                }
                self.vui.ui.ui.set_lab(crate::lab::rows());
                self.apply_quality();
            }
            #[cfg(not(feature = "lab"))]
            UiAction::ToggleLab(..) => {}
            #[cfg(feature = "lab")]
            UiAction::LabBench => {
                let size = self.window.inner_size();
                match crate::lab::bench::launch([size.width, size.height]) {
                    Ok(()) => {
                        self.save_on_exit();
                        events.exit();
                    }
                    Err(e) => self.push_notice(e),
                }
            }
            #[cfg(not(feature = "lab"))]
            UiAction::LabBench => {}
            // 丢出由服务端的 `Throw` 命令完成，本机不生成掉落。
            UiAction::Drop(_) => {}
        }
    }

    /// 实验版每帧要做的事：记正常运行，响应 F3+Y 切换通用超分测试。
    #[cfg(feature = "lab")]
    pub(super) fn serve_lab(&mut self) {
        crate::lab::frame(&mut self.vui.ui.ui);
        if std::mem::take(&mut self.overlay.upscale_next)
            && self
                .gpu
                .as_wgpu_mut()
                .is_some_and(|gpu| crate::lab::toggle_upscale(gpu, &self.game))
        {
            self.vui.ui.ui.set_lab(crate::lab::rows());
            self.apply_quality();
        }
    }
}
