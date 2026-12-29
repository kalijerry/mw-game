//! 全屏地图上的鼠标点击：左键点停靠点传送，右键出菜单。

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
        if !(down && self.overlay.map.open)
            || self.overlay.wp_ui.is_open()
            || self.overlay.realm_relink.is_open()
        {
            return;
        }
        let size = self.window.inner_size();
        let k = self.window.scale_factor() as f32;
        let screen = (size.width as f32 / k, size.height as f32 / k);
        if self.overlay.point_in_map_ui(self.cursor, screen) {
            return;
        }
        let info = status::hud_info(&self.game, &self.vui.ui, None, ("", 0., None), false);
        // 菜单和工具条上的点击归它们自己。
        if self.overlay.map_covered(self.cursor) {
            self.left_down = false;
            return;
        }
        match button {
            MouseButton::Left => {
                // 点菜单外面只是关菜单。
                if self.overlay.close_map_menu() {
                    self.left_down = false;
                    return;
                }
                if self.overlay.map.claim_edit {
                    if let Some(note) = self.overlay.toggle_claim_at_hover(screen, &info) {
                        self.forward_remote_claims();
                        self.push_notice(note);
                    }
                    return;
                }
                let Some(dock) = self.overlay.dock_at_hover(screen, info.pos) else {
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
            MouseButton::Right => self.overlay.open_map_menu(screen, &info),
            _ => {}
        }
    }

    /// 地图开着时记下指针；按着左键拖动平移，菜单和工具条上拖不动。
    pub(in crate::voxel_app) fn map_pointer(&mut self, now: (f32, f32), dx: f32, dy: f32) {
        if !self.overlay.map.open {
            return;
        }
        self.overlay.map.hover = Some(now);
        let size = self.window.inner_size().into();
        let covered = self
            .overlay
            .map_ui_at(now, size, self.window.scale_factor());
        if self.left_down && !covered {
            self.overlay.map.drag(dx, dy);
        }
    }

    /// 执行地图右键菜单里按下的项。每帧调用。
    pub(in crate::voxel_app) fn finish_map_menu(&mut self) {
        if self.overlay.map.open {
            // 联机进别人的服时能不能传由服务端说了算，这里不拦。
            let creative = self.vui.ui.mode() == crate::survival::Mode::Creative;
            let mut may = self.overlay.may_cheat(creative);
            if let Some(host) = &self.host {
                may |= mw_local_host::load_cheats(host.dir()) || self.lan.cheats_open();
            } else {
                may |= self.net.is_some();
            }
            self.overlay.map_menu.may_teleport = may;
        }
        let out = self.overlay.apply_map_menu();
        if let Some(note) = out.note {
            self.push_notice(note);
        }
        if let Some([x, y, z]) = out.teleport {
            self.left_down = false;
            match self.net.as_ref() {
                // 走服务端命令通道，权限和落点由服务端核对。
                Some(session) => session.send_server_command(format!("/tp {x} {y} {z}")),
                None => self.game.teleport(glam::DVec3::new(x, y, z)),
            }
        }
        let size = self.window.inner_size();
        let k = self.window.scale_factor() as f32;
        let screen = (size.width as f32 / k, size.height as f32 / k);
        let info = status::hud_info(&self.game, &self.vui.ui, None, ("", 0., None), false);
        let wp_out = self.overlay.apply_wp_ui(screen, &info);
        if let Some(note) = wp_out.note {
            self.push_notice(note);
        }
        self.forward_remote_claims();
    }

    /// 执行门路重连器窗口里的传送/返回/关闭操作。每帧调用。
    pub(in crate::voxel_app) fn finish_realm_relink(&mut self) {
        let acts = self.overlay.realm_relink.take_acts();
        if acts.is_empty() {
            return;
        }
        self.overlay.close_realm_relink();
        self.sync_cursor();
        let Some(session) = &self.net else {
            return;
        };
        for act in acts {
            let (verb, arg) = match act {
                crate::overlay::realm_relink::Act::Go(n) => ("go", n.to_string()),
                crate::overlay::realm_relink::Act::Return => ("return", String::new()),
                crate::overlay::realm_relink::Act::Close => continue,
            };
            session.send(mw_net::SessionCmd::Intent {
                system: "realm_relink".into(),
                verb: verb.into(),
                arg,
            });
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
