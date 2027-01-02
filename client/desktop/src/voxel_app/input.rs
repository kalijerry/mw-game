//! 体素局里叠加界面的输入：键盘分流、鼠标拖动和点击、鼠标与输入法的占用切换。

use super::Play;
use crate::overlay::Press;
mod global_keys;
mod map_click;
mod scene;
mod scene_hint;
use winit::{
    dpi::PhysicalPosition,
    event::{ElementState, KeyEvent, MouseButton},
    keyboard::{KeyCode as Key, PhysicalKey},
};
mod press_key;

/// 输入法组字时归输入法处理的编辑键。
fn is_edit_key(k: Key) -> bool {
    matches!(
        k,
        Key::Enter
            | Key::NumpadEnter
            | Key::Escape
            | Key::Backspace
            | Key::Delete
            | Key::ArrowLeft
            | Key::ArrowRight
            | Key::ArrowUp
            | Key::ArrowDown
            | Key::Tab
            | Key::Space
    )
}

impl Play {
    /// 键盘事件：先给叠加界面（聊天、地图、T 和 / 等快捷键），用不上的再交给游戏。
    pub(super) fn keyboard(&mut self, event: KeyEvent, is_synthetic: bool) {
        let PhysicalKey::Code(raw) = event.physical_key else {
            return;
        };
        let down = event.state == ElementState::Pressed;
        self.keyboard_game(raw, event.text.as_deref(), event.repeat, down, is_synthetic);
    }

    /// 键盘事件核心路径（真实按键与代理合成按键共用）。
    pub(crate) fn keyboard_parts(
        &mut self,
        raw: Key,
        text: Option<&str>,
        repeat: bool,
        down: bool,
    ) {
        #[cfg(feature = "factory")]
        if self.demo_key(raw, text, repeat, down) {
            return;
        }
        self.keyboard_game(raw, text, repeat, down, false);
    }

    fn keyboard_game(
        &mut self,
        raw: Key,
        text: Option<&str>,
        repeat: bool,
        down: bool,
        is_synthetic: bool,
    ) {
        self.pad.notify_keyboard_mouse();
        let typing = self.overlay.chat.is_open()
            || self.vui.ui.typing()
            || self.overlay.map_menu_typing()
            || self.overlay.wp_ui_typing()
            || self.vui.ui.ui.keys_typing();
        if !typing {
            crate::probe::bundle_key(&format!("{raw:?}"), down, repeat);
        }
        self.input.track(raw, down);
        let panel = crate::far_options::open();
        if panel || (down && !typing && self.locked && !self.command.active()) {
            let chord = self.input.chord(raw);
            if crate::far_options::key(
                &mut self.overlay,
                &chord,
                !panel,
                down && !repeat && !is_synthetic,
            ) {
                if panel != crate::far_options::open() {
                    self.sync_cursor();
                }
                return;
            }
        }
        // 切场景后先处理原来按住的键，避免连发改写映射或新场景吞掉松开。
        // 输入框仍按原始键处理文字连发。
        if !down || !typing {
            if let Some(k) = self.input.held_event(raw, down, repeat) {
                self.press_key(k, text, repeat, down);
                return;
            }
        }
        if self.command_key(raw, down, repeat) {
            return;
        }
        let chord = self.input.chord(raw);
        let at = self.key_scene();
        // 按键设置页等新键时，这个键只用来改键（Esc 留给界面取消）。
        if self.vui.ui.ui.listening_key() && raw != Key::Escape {
            if let Some(name) = self.input.capture(raw, down).filter(|_| !repeat) {
                self.vui.ui.ui.bind_key(&name);
                self.save_settings_now();
            }
            return;
        }
        let keys = &self.vui.ui.ui.settings.keys;
        // 全屏和调试器任何时候都认，聊天框开着也一样。
        let global = super::binds::translate(keys, raw, &chord, &at);
        if down && global.is_some_and(|k| self.global_key(k, !repeat)) {
            return;
        }
        // 聊天框开着时键盘只属于输入：不经过改键翻译，输入法组字期间的编辑键留给输入法。
        if self.overlay.chat.is_open() {
            if down && chord == "Ctrl+KeyA" {
                self.overlay.chat.select_all();
            } else if !(self.preedit && is_edit_key(raw)) {
                self.press_key(raw, text, repeat, down);
            }
            return;
        }
        // 正在按键页搜索框里打字时，不触发任何快捷键。
        if self.vui.ui.ui.keys_typing() {
            return;
        }
        if self.handle_preset_hotkey(raw, down, repeat) {
            return;
        }
        let keys = &self.vui.ui.ui.settings.keys;
        if let Some(a) = super::binds::pointer_action(keys, &chord, &at) {
            if !repeat {
                self.pointer_button(a, down);
            }
            return;
        }
        if !repeat && self.extension_key(&chord, down) {
            return;
        }
        if down && self.bound_key(&chord, &at, repeat) {
            return;
        }
        let Some(k) = self.translate_key(raw, &chord, &at) else {
            return;
        };
        // 重新获焦时窗口可能补发按下事件，快捷望远应等待下一次真实按下。
        if down && is_synthetic && k == super::binds::QUICK_ZOOM_KEY {
            return;
        }
        if down && !repeat {
            self.input.press(raw, k);
        }
        self.press_key(k, text, repeat, down);
    }

    /// 输入法事件：提交的文字进聊天框，并记录是否正在组字。
    pub(crate) fn ime_event(&mut self, ime: winit::event::Ime) {
        use winit::event::Ime;
        match ime {
            Ime::Commit(text) => {
                self.preedit = false;
                self.overlay.commit(&text);
            }
            Ime::Preedit(text, _) => self.preedit = !text.is_empty(),
            Ime::Disabled => self.preedit = false,
            Ime::Enabled => {}
        }
    }

    /// 鼠标按下或松开：界面开着交给界面，否则按绑定当攻击、使用或别的动作。
    pub(crate) fn mouse_button(&mut self, button: MouseButton, down: bool) {
        #[cfg(feature = "factory")]
        if self.demo_mouse(button, down) {
            return;
        }
        self.mouse_button_game(button, down);
    }

    pub(super) fn mouse_button_game(&mut self, button: MouseButton, down: bool) {
        self.pad.notify_keyboard_mouse();
        if crate::far_options::open() {
            return;
        }
        if button == MouseButton::Left {
            self.left_down = down;
        }
        if self.command_mouse(button, down) {
            return;
        }
        let name = super::binds::mouse_name(button);
        let at = self.key_scene();
        // 设置里等新键时，侧键等界面认不出的鼠标键直接拿来绑。
        let plain = matches!(
            button,
            MouseButton::Left | MouseButton::Right | MouseButton::Middle
        );
        if down && !plain && self.vui.ui.ui.listening_key() {
            self.vui.ui.ui.bind_key(&name);
            self.save_settings_now();
            return;
        }
        let focus = self.overlay.focus(self.vui.ui.open());
        if focus.owned_by("ui") {
            // 界面接管鼠标，点击交给界面。
        } else if focus.captured() {
            self.overlay_click(button, down);
        } else if down && !self.locked {
            self.cursor_state.note_focus(true);
            self.sync_cursor();
        } else {
            let keys = &self.vui.ui.ui.settings.keys;
            match super::binds::action_for(keys, &name, &at) {
                Some(
                    a @ (mw_ui::Action::Attack | mw_ui::Action::Use | mw_ui::Action::PickBlock),
                ) => self.pointer_button(a, down),
                Some(a) => {
                    if let Some(k) = super::binds::mapped_key(keys, &name, &at) {
                        self.press_key(k, None, false, down);
                    } else if down {
                        self.run_bound(a);
                    }
                }
                None => {}
            }
        }
    }
}
