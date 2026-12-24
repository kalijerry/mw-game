//! 把当前场景告诉按键提示条。

use super::super::Play;
use mw_keymap::{Ride, Scene};

impl Play {
    /// 场景的判断和认键的分发同属一处；分发接上场景之前先在这里按玩家状态认一下。
    fn hint_scene(&self) -> (Scene, bool) {
        let flying = self.game.player().body.flying;
        let scene = if self.overlay.map.open {
            Scene::Map
        } else if self.overlay.window_open {
            Scene::Window
        } else if self.command.active() {
            Scene::Console
        } else if self.game.riding().is_some() {
            Scene::Vehicle(Ride::Ground)
        } else if flying {
            Scene::Flight
        } else {
            Scene::Play
        };
        (scene, flying)
    }

    /// 每帧推进提示条。
    pub(in crate::voxel_app) fn update_scene_hint(&mut self) {
        let (scene, flying) = self.hint_scene();
        let paused =
            self.vui.ui.paused() || self.overlay.chat.is_open() || self.game.vitals_view().dead;
        let prompt = self.pad.prompt_mode();
        let settings = &self.vui.ui.ui.settings;
        self.overlay
            .update_scene_hint(&scene, flying, paused, settings, prompt);
    }
}
