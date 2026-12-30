//! 把当前场景告诉按键提示条。

use super::super::Play;

impl Play {
    /// 每帧推进提示条。
    pub(in crate::voxel_app) fn update_scene_hint(&mut self) {
        let (scene, flying) = self.key_scene();
        // 轮盘、动作搜索这类弹层认键时算窗口，但不为它们出提示。
        let popup = self.vui.ui.open() && !self.overlay.window_open;
        let paused = popup
            || self.vui.ui.paused()
            || self.overlay.chat.is_open()
            || self.game.vitals_view().dead;
        let prompt = self.pad.prompt_mode();
        let ui = &self.vui.ui.ui;
        let scale = self.vui.ui.scale();
        let left = ui.rail_rect().map(|r| (r.x + r.w) * scale);
        let right = ui.dock_rect().map(|r| r.x * scale);
        self.overlay.set_hint_sides(left, right);
        let settings = &self.vui.ui.ui.settings;
        self.overlay
            .update_scene_hint(&scene, flying, paused, settings, prompt);
    }
}
