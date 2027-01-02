//! 从 `input` 拆出：`press_key`、`serve_info_settings`、`throw_key` 等。

use super::*;

impl Play {
    /// 一个已翻成功能原键的按下或松开。
    pub(in super::super) fn press_key(
        &mut self,
        k: winit::keyboard::KeyCode,
        text: Option<&str>,
        repeat: bool,
        down: bool,
    ) {
        if !down {
            if k == winit::keyboard::KeyCode::KeyV {
                self.vui.ui.release_wheel();
            }
            self.keys.remove(&k);
            self.overlay.key_up(k);
            return;
        }
        if self.respawn_key(k, repeat) {
            return;
        }
        let in_play = self.locked && !self.vui.ui.open();
        if k == crate::voxel_app::binds::QUICK_ZOOM_KEY {
            if !repeat && in_play && !self.overlay.captures() && !self.command.active() {
                self.keys.insert(k);
            }
            return;
        }
        let chat_was_open = self.overlay.chat.is_open();
        // 玩家把视角本身绑成带 Shift 的组合时，优先保留切换视角。
        let mut shift = self.input.shift();
        if k == Key::F5 && shift {
            let binding = self.vui.ui.ui.settings.keys.key(mw_ui::Action::CameraView);
            let (_, _, bound_shift, main) = mw_keymap::split_chord(binding);
            shift = !bound_shift && !matches!(main, "ShiftLeft" | "ShiftRight");
        }
        let view = self.overlay.view;
        let press = self.overlay.key_with_shift(k, text, repeat, in_play, shift);
        if view != self.overlay.view && self.overlay.view == mw_player::ViewMode::Back {
            let binding = self.vui.ui.ui.settings.keys.key(mw_ui::Action::CameraView);
            let (ctrl, alt, shift, main) = mw_keymap::split_chord(binding);
            if !(ctrl || alt || shift || matches!(main, "ShiftLeft" | "ShiftRight")) {
                let key = mw_ui::keybinds::key_label(binding);
                self.push_notice(mw_ui::i18n::tr_args("desk.outfit.hint", &[("key", &key)]));
            }
        }
        if !chat_was_open && self.overlay.chat.is_open() {
            self.keys.remove(&crate::voxel_app::binds::QUICK_ZOOM_KEY);
            self.load_chat_names();
        }
        match press {
            Press::CycleOutfit => self.cycle_outfit(),
            Press::Used(Some(sent)) => {
                if self.try_build_qol_chat(&sent) || self.try_outfit_chat(&sent) {
                    return;
                }
                if self.net.is_some() {
                    self.submit_remote(sent);
                } else {
                    self.overlay.submit(sent, &mut self.game, &mut self.vui.ui);
                }
            }
            Press::Used(None) => {
                self.forward_remote_claims();
                self.serve_info_settings();
            }
            Press::Pass if !repeat => self.key_down(k),
            Press::Pass => {}
        }
    }

    /// 任务书键：游玩中打开，开着时再按一次关上。
    fn toggle_quests(&mut self) {
        if self.vui.ui.quests_open() {
            if !self.vui.ui.typing() {
                self.vui.ui.close_quests();
            }
        } else if self.locked && !self.vui.ui.open() {
            self.vui.ui.open_quests();
        }
    }

    fn cycle_outfit(&mut self) {
        let (id, name) = self.moving.cycle_outfit(&self.game);
        if self.peers.share_enabled() {
            self.peers
                .set_share_outfit(true, &self.game, &id, self.net.as_ref());
        }
        let binding = self.vui.ui.ui.settings.keys.key(mw_ui::Action::CameraView);
        let key = mw_ui::keybinds::key_label(binding);
        let message = match crate::storage::save_outfit(&id) {
            Ok(()) => {
                mw_ui::i18n::tr_args("desk.outfit.changed", &[("key", &key), ("name", &name)])
            }
            Err(reason) => mw_ui::i18n::tr_args(
                "desk.outfit.unsaved",
                &[("reason", &reason), ("name", &name)],
            ),
        };
        self.push_notice(message);
    }

    /// 按过信息栏设置键：打开设置的“界面”页，放开鼠标。
    pub(super) fn serve_info_settings(&mut self) {
        if std::mem::take(&mut self.overlay.info.wants_settings) {
            self.vui.ui.ui.open_interface_settings();
            self.sync_cursor();
        }
    }

    /// Q 丢出手里一件，Ctrl+Q 丢出整组。界面打开或鼠标没抓住时不丢。
    pub(in super::super) fn throw_key(&mut self) {
        if !self.locked || self.vui.ui.open() {
            return;
        }
        let whole = self.input.ctrl();
        let game = &mut self.game;
        if self.net.is_some() {
            self.vui.ui.with_survival(|s| game.throw_held(s, whole));
        }
    }

    pub(crate) fn cursor_moved(&mut self, pos: PhysicalPosition<f64>) {
        let k = self.window.scale_factor() as f32;
        let now = (pos.x as f32 / k, pos.y as f32 / k);
        let (dx, dy) = (now.0 - self.cursor.0, now.1 - self.cursor.1);
        self.cursor = now;
        #[cfg(feature = "factory")]
        if !self.locked && self.demo_orbit(glam::Vec2::new(dx, dy)) {
            return;
        }
        self.map_pointer(now, dx, dy);
    }

    /// 聊天或地图开着就释放鼠标；聊天开着才启用输入法。每帧调用。
    pub(in super::super) fn sync_overlay(&mut self) {
        self.refresh_docks();
        self.sync_cursor();
        if let Some(text) = self.overlay.clipboard.take() {
            self.gui.egui_ctx().copy_text(text);
        }
        // F1 同时隐藏物品栏、准星和手持名等界面元素。
        self.vui.ui.hud = self.overlay.shown && !self.command.active();
        self.vui.ui.ui.dead = self.overlay.death_cause.is_some();
        let typing =
            self.vui.ui.typing() || self.overlay.map_menu_typing() || self.overlay.wp_ui_typing();
        let ime = self.overlay.chat.is_open() || typing;
        if ime != self.ime {
            self.ime = ime;
            self.window.set_ime_allowed(ime);
        }
        self.update_scene_hint();
    }

    pub(in super::super) fn key_down(&mut self, key: Key) {
        const DIGITS: [Key; 9] = [
            Key::Digit1,
            Key::Digit2,
            Key::Digit3,
            Key::Digit4,
            Key::Digit5,
            Key::Digit6,
            Key::Digit7,
            Key::Digit8,
            Key::Digit9,
        ];
        match key {
            Key::Escape => {} // Esc 交给界面：打开暂停菜单或关闭当前界面。
            Key::ControlLeft => {
                self.sprint_tap = true;
                self.keys.insert(key);
            }
            Key::KeyQ => self.throw_key(),
            Key::KeyR => self.open_interact(),
            Key::F4 => self.toggle_quests(),
            Key::KeyV => self.open_wheel(),
            Key::KeyP => self.open_palette(),
            Key::KeyN | Key::KeyG | Key::KeyH | Key::KeyJ => self.build_key(key),
            Key::F2 => self.shot = true,
            // 开着窗口时（比如在工作台搜索框里打字）L 只是一个字母。
            Key::F13 if !self.vui.ui.open() => self.game.toggle_crawl(),
            Key::F9 => self.open_debugger(),
            Key::F7 => self.toggle_look_panel(),
            Key::F8 if self.locked && !self.vui.ui.open() && self.overlay.victory_shown => {
                let state = self.game.mainline_hud();
                if self.game.is_pure_base_mainline() && state.victory {
                    let screen = self.gui.egui_ctx().content_rect();
                    let size = (screen.width(), screen.height());
                    if let Some(summary) = state.summary {
                        self.overlay.open_mainline_victory(size, summary);
                    } else {
                        self.overlay.open_mainline_credits(size);
                    }
                    self.sync_cursor();
                }
            }
            // 在搜索框里打字时 C 只是一个字母。
            Key::KeyC if !self.vui.ui.typing() => self.toggle_mode_key(),
            k => {
                self.keys.insert(k);
                if !self.vui.ui.open() {
                    if let Some(idx) = DIGITS.iter().position(|d| *d == k) {
                        if self.vui.ui.mode() == crate::survival::Mode::Spectator {
                            self.spectator_teleport_slot(idx);
                        } else {
                            self.slot = Some(idx);
                        }
                    }
                }
            }
        }
    }

    /// 旁观快捷栏数字键 `1-9` 一键传送到第 `idx` 名其他在线玩家。
    fn spectator_teleport_slot(&mut self, idx: usize) {
        let Some(net) = &self.net else {
            return;
        };
        let self_id = self.game.self_player_id();
        let target = self
            .overlay
            .net
            .as_ref()
            .and_then(|n| {
                n.players
                    .iter()
                    .filter(|(id, _)| Some(*id) != self_id)
                    .nth(idx)
            })
            .map(|(id, _)| *id);
        if let Some(id) = target {
            net.send_server_command(format!("/spectatetp #{id}"));
        }
    }
}
