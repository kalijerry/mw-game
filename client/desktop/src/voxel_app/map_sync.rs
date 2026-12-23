//! 每帧把窗口手里的东西交给地图：别的玩家、标记开关、小地图设置。

impl super::Play {
    pub(super) fn sync_map(&mut self) {
        self.overlay.dots.players = self.peers.dots();
        let settings = &mut self.vui.ui.ui.settings;
        self.overlay.dots.show = settings.map_marks;
        if self.overlay.mini.sync(&mut settings.minimap) {
            self.save_settings_now();
        }
    }
}
