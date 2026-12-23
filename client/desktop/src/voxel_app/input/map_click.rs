//! 全屏地图上的鼠标点击：左键点停靠点传送，右键加路标。

use super::super::{status, Play};
use mw_ui::i18n::{tr, tr_args};
use winit::event::MouseButton;

impl Play {
    /// 聊天或地图打开时的鼠标点击；未锁鼠标且在载具中时也可点击右下角五大中心切换芯片。
    pub(in crate::voxel_app) fn overlay_click(&mut self, button: MouseButton, down: bool) {
        if down
            && !self.overlay.map.open
            && self.game.vehicle_dash().is_some()
            && button == MouseButton::Left
        {
            let size = self.window.inner_size();
            let k = self.window.scale_factor() as f32;
            let screen = (size.width as f32 / k, size.height as f32 / k);
            let hotbar_top = self
                .vui
                .ui
                .hotbar_bounds()
                .map_or(screen.1 - 56.0, |r| r.min.y);
            if self
                .overlay
                .toggle_centers_at(self.cursor, screen, hotbar_top)
            {
                return;
            }
        }
        if !(down && self.overlay.map.open) {
            return;
        }
        let size = self.window.inner_size();
        let k = self.window.scale_factor() as f32;
        let screen = (size.width as f32 / k, size.height as f32 / k);
        if self.overlay.point_in_map_ui(self.cursor, screen) {
            return;
        }
        let info = status::hud_info(&self.game, &self.vui.ui, None, ("", 0., None));
        match button {
            MouseButton::Left => {
                if self.overlay.map.claim_edit {
                    if let Some(note) = self.overlay.toggle_claim_at_hover(screen, &info) {
                        self.forward_remote_claims();
                        self.push_notice(note);
                    }
                    return;
                }
                let Some(dock) = self.overlay.dock_at_hover(screen, info.pos.as_vec3()) else {
                    return;
                };
                // 联机：传送由服务端做，结果从聊天栏回来。
                if let Some(session) = self.net.as_ref() {
                    session.send_server_command(format!("/dock {}", dock.number));
                    self.overlay.map.open = false;
                    self.left_down = false;
                    return;
                }
                let name = tr(dock.name_key);
                let key = if self.game.visit_dock(&dock, info.creative) {
                    self.overlay.map.open = false;
                    self.left_down = false;
                    "desk.map.dock_arrived"
                } else {
                    "desk.map.dock_refused"
                };
                self.push_notice(tr_args(key, &[("name", &name)]));
            }
            MouseButton::Right => {
                if let Some(note) = self.overlay.waypoint_at_hover(screen, &info) {
                    self.push_notice(note);
                }
            }
            _ => {}
        }
    }

    /// 地图开着时取一遍停靠点，并同步触屏载具驾驶模式。每帧调用。
    pub(in crate::voxel_app) fn refresh_docks(&mut self) {
        self.touch
            .set_vehicle(self.game.vehicle_dash().map(|d| d.craft));
        self.overlay.docks = if self.overlay.map.open {
            self.game.docks()
        } else {
            Vec::new()
        };
    }
}
