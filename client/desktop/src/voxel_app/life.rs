//! 体素局里的生死：死亡记录、重生按键。

use super::Play;
use mw_play::FrameOutput;
use std::time::{Duration, Instant};
use winit::keyboard::KeyCode as Key;

impl Play {
    pub(super) fn push_notice(&mut self, msg: String) {
        self.notices.push(msg, Instant::now());
    }

    pub(super) fn push_notice_for(&mut self, msg: String, duration: Duration) {
        crate::agent::record_event(self.game.global_time_ms(), "notice", msg.clone());
        self.notices.push_for(msg, duration, Instant::now());
    }

    pub(super) fn set_notice(&mut self, msg: String) {
        self.push_notice_for(msg, Duration::from_secs(6));
    }

    /// 每帧：刚死就交给叠加界面记录，并推进音效。
    pub(super) fn on_life(&mut self, out: &FrameOutput, dt: f32) {
        self.vui.close_if_left_behind(&self.game);
        self.overlay.sfx.update(&self.game, out, dt);
        if let Some(msg) = self.overlay.sfx.take_notice() {
            self.push_notice_for(msg, Duration::from_secs(4));
        }
        for (name, at) in self.game.take_archive_marks() {
            self.overlay.on_archive_mark(&name, at);
        }
        if let Some(death) = out.died.as_ref() {
            crate::agent::record_event(self.game.global_time_ms(), "death", format!("{death:?}"));
            self.hurt.reset();
            self.vui.ui.close_windows();
            let pos = [
                death.at.x.floor() as mw_world::Coord,
                death.at.y.floor() as mw_world::Coord,
                death.at.z.floor() as mw_world::Coord,
            ];
            let dim = self.game.active_dimension().as_str().to_owned();
            self.game.set_last_death(dim, pos);
            self.overlay.on_death(death);
            self.sync_cursor();
        }
    }

    /// 播放本帧积累的界面音效并处理界面动作、死亡页按钮、大地图侧栏命令与联机提示按钮。
    pub(super) fn finish_ui_frame(&mut self, events: &winit::event_loop::ActiveEventLoop) {
        self.overlay.sfx.play_ui_sounds(self.vui.ui.take_sounds());
        if self.vui.ui.ui.sound_mute_open() {
            self.vui
                .ui
                .ui
                .set_recent_sounds(self.overlay.sfx.recent_sounds());
        }
        for action in self.vui.take_actions() {
            if self.render_completion.pending.is_some()
                && matches!(&action, mw_ui::UiAction::SettingsChanged(_))
            {
                self.render_completion.settings = Some(action);
            } else {
                crate::probe::timed("ui.action", || self.ui_action(events, action));
            }
        }
        if let Some(action) = self.overlay.take_death_action() {
            self.handle_death_action(action);
        }
        self.overlay.apply_map_sidebar_cmd();
        self.finish_map_menu();
        self.finish_realm_relink();
        if let Some(msg) = self.overlay.apply_web_pairing_cmd() {
            self.push_notice(msg);
        }
        if let Some(action) = self.overlay.take_net_action() {
            self.handle_net_action(action);
        }
        let victory_sounds = self.overlay.take_victory_sounds();
        self.overlay.sfx.play_ui_sounds(victory_sounds);
        if let Some(action) = self.overlay.take_victory_action() {
            let is_expedition = self.overlay.last_victory_track()
                == Some(mw_ui::VictoryTrack::Pack(
                    mw_ui::expedition::EXPEDITION_TRACK_ID,
                ));
            match action {
                mw_ui::VictoryAction::OpenCredits => {}
                mw_ui::VictoryAction::ContinuePlay => {
                    if is_expedition {
                        self.game.mark_expedition_victory_shown();
                    } else {
                        self.game.mark_mainline_victory_shown();
                    }
                    self.sync_cursor();
                }
                mw_ui::VictoryAction::ReturnTitle => {
                    if is_expedition {
                        self.game.mark_expedition_victory_shown();
                    } else {
                        self.game.mark_mainline_victory_shown();
                    }
                    self.save_on_exit();
                    self.leave = true;
                }
            }
        }
        let magic_sounds = self.overlay.take_magic_victory_sounds();
        self.overlay.sfx.play_ui_sounds(magic_sounds);
        if let Some(action) = self.overlay.take_magic_victory_action() {
            match action {
                mw_ui::VictoryAction::OpenCredits => {}
                mw_ui::VictoryAction::ContinuePlay => {
                    self.game.mark_magic_victory_shown();
                    self.sync_cursor();
                }
                mw_ui::VictoryAction::ReturnTitle => {
                    self.game.mark_magic_victory_shown();
                    self.save_on_exit();
                    self.leave = true;
                }
            }
        }
        let bio_sounds = self.overlay.take_bio_victory_sounds();
        self.overlay.sfx.play_ui_sounds(bio_sounds);
        if let Some(action) = self.overlay.take_bio_victory_action() {
            match action {
                mw_ui::VictoryAction::OpenCredits => {}
                mw_ui::VictoryAction::ContinuePlay => {
                    self.game.mark_bio_victory_shown();
                    self.sync_cursor();
                }
                mw_ui::VictoryAction::ReturnTitle => {
                    self.game.mark_bio_victory_shown();
                    self.save_on_exit();
                    self.leave = true;
                }
            }
        }
        let combat_sounds = self.overlay.take_combat_victory_sounds();
        self.overlay.sfx.play_ui_sounds(combat_sounds);
        if let Some(action) = self.overlay.take_combat_victory_action() {
            match action {
                mw_ui::VictoryAction::OpenCredits => {}
                mw_ui::VictoryAction::ContinuePlay => self.sync_cursor(),
                mw_ui::VictoryAction::ReturnTitle => {
                    self.save_on_exit();
                    self.leave = true;
                }
            }
        }
    }

    /// 同步权威四模式、极限硬核、旁观 HUD 与飞行/穿墙权限。
    pub(super) fn sync_mode_and_permissions(&mut self) {
        if self.net.is_some() {
            if let Some(mode) = self.game.remote_mode() {
                self.vui.ui.sync_mode(mode);
            }
        }
        let mode = self.vui.ui.mode();
        self.overlay.sync_mode_hud(
            mode,
            self.game.is_hardcore(),
            self.game.spectator_speed_pct(),
            self.game.spectate_target_name(),
        );
        self.overlay
            .sync_permissions(&mut self.game, mode == crate::survival::Mode::Creative);
    }

    /// 执行死亡界面「立即重生」「旁观世界」或「返回标题」。
    pub(super) fn handle_death_action(&mut self, action: crate::overlay::DeathAction) {
        match action {
            crate::overlay::DeathAction::Respawn => {
                if self.game.is_hardcore() {
                    return;
                }
                if self.net.is_some() {
                    self.game.request_remote_respawn();
                } else if self.game.respawn() {
                    self.hurt.reset();
                    self.overlay.on_respawn();
                    self.sync_cursor();
                }
            }
            crate::overlay::DeathAction::Spectate => {
                if self.net.is_some() {
                    self.game.request_remote_respawn();
                } else {
                    self.vui.ui.sync_mode(crate::survival::Mode::Spectator);
                    if self.game.respawn() {
                        self.hurt.reset();
                        self.overlay.on_respawn();
                        self.sync_cursor();
                    }
                }
            }
            crate::overlay::DeathAction::ReturnToTitle => {
                self.save_on_exit();
                self.leave = true;
            }
        }
    }

    /// 死着时左右/Tab 切焦点，Enter 或空格确认当前聚焦按钮。返回是否用掉了这次按键。
    pub(super) fn respawn_key(&mut self, k: Key, repeat: bool) -> bool {
        if !self.game.vitals_view().dead || self.overlay.captures() {
            return false;
        }
        if matches!(k, Key::ArrowLeft | Key::ArrowRight | Key::Tab) {
            if !repeat {
                self.overlay.toggle_death_focus();
            }
            return true;
        }
        if !matches!(k, Key::Enter | Key::NumpadEnter | Key::Space) {
            return false;
        }
        if !repeat {
            let action = self.overlay.confirm_death_focus();
            self.handle_death_action(action);
        }
        true
    }
}
