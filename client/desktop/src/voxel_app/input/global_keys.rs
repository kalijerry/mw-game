//! 任何时候都认的键：全屏和打开调试器。开着窗口、聊天框时也一样。

use super::Play;
use crate::debugger::{self, Fail};
use winit::keyboard::KeyCode as Key;

impl Play {
    /// 翻译后的键是全局键就处理掉并返回真。
    pub(in crate::voxel_app) fn global_key(&mut self, key: Key, first: bool) -> bool {
        match key {
            Key::F11 if first => self.toggle_fullscreen(),
            Key::F9 if first => self.open_debugger(),
            Key::F10 if first => {
                let typing = self.overlay.chat.is_open()
                    || self.vui.ui.typing()
                    || self.overlay.map_menu_typing()
                    || self.overlay.wp_ui_typing()
                    || self.vui.ui.ui.keys_typing();
                if typing {
                    return false;
                }
                self.pack_snapshot_bundle();
            }
            Key::F11 | Key::F9 | Key::F10 => {}
            _ => return false,
        }
        true
    }

    /// F10：将最近 60 秒现场打包成脱敏 `.mwbundle` 文件（默认不含存档切片与内存转储）。
    pub(in crate::voxel_app) fn pack_snapshot_bundle(&mut self) {
        let msg = match crate::probe::save_bundle(false, false) {
            Ok(path) => {
                let shown = mw_telemetry::crash::redact_user_paths(&path.display().to_string());
                mw_ui::i18n::tr_args("desk.bundle.saved", &[("path", &shown)])
            }
            Err(error) => mw_ui::i18n::tr_args("desk.bundle.failed", &[("error", &error)]),
        };
        self.push_notice(msg);
    }

    /// F11：窗口与无边框全屏互换。
    pub(in crate::voxel_app) fn toggle_fullscreen(&mut self) {
        let full = self.window.fullscreen().is_some();
        self.window
            .set_fullscreen((!full).then_some(winit::window::Fullscreen::Borderless(None)));
    }

    pub(in crate::voxel_app) fn open_debugger(&mut self) {
        let enabled = self.vui.ui.ui.settings.dev_tools || crate::agent::HUB.get().is_some();
        let Err(fail) = debugger::open(enabled) else {
            return;
        };
        let text = match fail {
            Fail::Off if enabled => mw_ui::i18n::tr("desk.debugger.no_probe"),
            Fail::Off => mw_ui::i18n::tr("desk.probe.off"),
            Fail::Missing(path) => mw_ui::i18n::tr_args(
                "desk.debugger.missing",
                &[("path", &path.display().to_string())],
            ),
            Fail::Spawn(e) => {
                mw_ui::i18n::tr_args("desk.debugger.failed", &[("error", &e.to_string())])
            }
        };
        self.push_notice(text);
    }
}
