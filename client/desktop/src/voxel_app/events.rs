//! 窗口事件分派：缩放、焦点、键鼠和输入法事件交给对应模块。

use super::{command, Play};
use crate::trace::window as timing;
use winit::{
    event::{ElementState, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{Key, NamedKey},
};

impl Play {
    pub(super) fn event(
        &mut self,
        events: &ActiveEventLoop,
        event: WindowEvent,
    ) -> Result<(), String> {
        #[cfg(feature = "factory")]
        if self.demo_window_event(&event) {
            return Ok(());
        }
        if matches!(&event, WindowEvent::RedrawRequested) {
            timing::timed("window.redraw.gui", || {
                let _ = self.gui.on_window_event(&self.window, &event);
            });
            if let Some(notice) = timing::timed(
                "window.redraw.settings_notice",
                crate::storage::take_settings_notice,
            ) {
                self.push_notice(notice);
            }
        } else {
            let _ = self.gui.on_window_event(&self.window, &event);
        }
        // 持续移动且目标不变时可延迟展示。转头和交互边沿需要当帧呈现。
        match event {
            WindowEvent::CloseRequested => {
                self.save_on_exit();
                events.exit()
            }
            WindowEvent::Focused(focused) => self.on_focus(focused),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                if self.poll_render(events)? {
                    self.resize_view(size.into());
                } else {
                    self.render_completion.resize_pending = true;
                }
            }
            WindowEvent::RedrawRequested => self.redraw(events)?,
            // 安卓的返回键没有物理键码，由界面当 Esc 处理；这里只放开按着的手指。
            WindowEvent::KeyboardInput { event, .. }
                if event.logical_key == Key::Named(NamedKey::BrowserBack) =>
            {
                self.touch.clear();
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => self.keyboard(event, is_synthetic),
            WindowEvent::Touch(touch) => self.touch_event(touch),
            WindowEvent::Ime(ime) => self.ime_event(ime),
            WindowEvent::CursorMoved { position, .. } => self.cursor_moved(position),
            WindowEvent::MouseInput { button, state, .. } => {
                self.mouse_button_game(button, state == ElementState::Pressed)
            }
            WindowEvent::MouseWheel { delta, .. } => self.mouse_wheel(delta),
            _ => {}
        }
        Ok(())
    }

    fn redraw(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        if !timing::timed("window.redraw.poll_render", || self.poll_render(events))? {
            mw_telemetry::trace::zone!("window.redraw.render_pending");
            return Ok(());
        }
        timing::timed("window.redraw.shots", || self.report_shots());
        if self.render_completion.resize_pending {
            timing::timed("window.redraw.resize_pending", || {
                let size = self.window.inner_size();
                if size.width > 0 && size.height > 0 {
                    self.resize_view(size.into());
                }
            });
        }
        self.draw(events)
    }

    fn resize_view(&mut self, size: [u32; 2]) {
        self.render_completion.resize_pending = false;
        self.gpu.resize(size);
        self.recheck_room();
        self.apply_quality();
    }

    pub(crate) fn mouse_wheel(&mut self, delta: winit::event::MouseScrollDelta) {
        if self.overlay.wp_ui.is_open() || self.overlay.realm_relink.is_open() {
            return;
        }
        if self.overlay.map.open {
            // 指着菜单或工具条时滚轮归它们；缩放会让标记挪开，顺手关菜单。
            let size = self.window.inner_size().into();
            if self
                .overlay
                .map_ui_at(self.cursor, size, self.window.scale_factor())
            {
                return;
            }
            self.overlay.close_map_menu();
            let y = command::wheel_up(delta);
            self.overlay.map.zoom(y.signum() as i32);
        } else if self.command.active() {
            self.command_wheel(delta);
        } else if self.locked {
            let y = command::wheel_up(delta);
            self.scroll -= y.signum() as i32;
        }
    }
}
