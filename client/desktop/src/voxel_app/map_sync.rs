//! 每帧把窗口手里的东西交给地图：别的玩家、标记开关、小地图设置。

use crate::overlay::MapLimits;

impl super::Play {
    pub(super) fn sync_map(&mut self) {
        self.overlay.dots.players = self.peers.dots();
        if self.overlay.take_privacy_toggle() {
            let s = &mut self.vui.ui.ui.settings;
            s.privacy_mode = !s.privacy_mode;
            self.save_settings_now();
        }
        if self.overlay.take_death_history_toggle() {
            let s = &mut self.vui.ui.ui.settings;
            s.keep_death_history = !s.keep_death_history;
            self.save_settings_now();
        }
        let settings = &mut self.vui.ui.ui.settings;
        self.overlay.apply_settings(settings);
        self.overlay
            .waypoints
            .queue_death_history(self.overlay.keep_death_history);
        self.overlay.render_distance_chunks = self.game.view_distance().max(2) as u32;
        if self.overlay.mini.sync(&mut settings.minimap) {
            self.save_settings_now();
        }
        let (loc_enabled, loc_samples) = self.peers.locator_samples();
        let show_loc = self.vui.ui.ui.settings.show_locator_bar;
        self.overlay.set_locator(loc_enabled, show_loc, loc_samples);
        self.sync_social();
        let rules = self.net.as_ref().map(|n| n.map_rules()).unwrap_or_default();
        let ui = &self.vui.ui;
        let limits = MapLimits::of(&rules, ui.player(), ui.items());
        self.overlay.dots.blocked = limits.no_radar;
        self.overlay.limits = limits;
    }
}
