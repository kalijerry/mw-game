//! 系统事件回调与事件循环等待的入口。

use super::{App, Scene, Shell, TitleScene};
use crate::trace::window as timing;
use std::time::Instant;
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, StartCause, WindowEvent},
    event_loop::ActiveEventLoop,
    window::WindowId,
};

impl ApplicationHandler for App {
    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        let started = match cause {
            StartCause::ResumeTimeReached { start, .. }
            | StartCause::WaitCancelled { start, .. } => Some(start),
            _ => None,
        };
        let now = Instant::now();
        self.finish_pace_wait(started, now);
        timing::wake(cause, now);
    }

    fn resumed(&mut self, events: &ActiveEventLoop) {
        let _span = timing::Slow::new("window.event.resumed");
        if self.scene.is_none() {
            match Shell::open_sized_with_backend(events, self.compat, [1280., 800.], self.backend)
                .and_then(|(shell, notice)| TitleScene::new_with_notice(shell, notice))
            {
                Ok(t) => self.scene = Some(Scene::Title(Box::new(t))),
                Err(e) => self.fail(events, e),
            }
        } else if let Err(e) = self.wake() {
            self.fail(events, e);
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        timing::timed("window.event.suspended", || self.sleep());
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        self.idle(events);
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let (name, state_change) = match &event {
            WindowEvent::RedrawRequested => return self.deliver(events, event),
            WindowEvent::Focused(true) => ("window.event.focus_gained", true),
            WindowEvent::Focused(false) => ("window.event.focus_lost", true),
            WindowEvent::Occluded(true) => ("window.event.occluded", true),
            WindowEvent::Occluded(false) => ("window.event.unoccluded", true),
            WindowEvent::Moved(_) => ("window.event.move", false),
            WindowEvent::Resized(_) => ("window.event.resize", false),
            WindowEvent::ScaleFactorChanged { .. } => ("window.event.scale", false),
            _ => ("window.event.callback", false),
        };
        if state_change {
            let _span = mw_telemetry::trace::Span::named(name);
            self.deliver(events, event);
        } else {
            timing::timed(name, || self.deliver(events, event));
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        let _span = timing::Slow::new("window.event.device");
        if let (Some(Scene::Play(play)), DeviceEvent::MouseMotion { delta: (x, y) }) =
            (&mut self.scene, event)
        {
            if play.locked && !play.cursor_state.take_drop_first_motion() {
                let delta = glam::Vec2::new(x as f32, y as f32);
                #[cfg(feature = "factory")]
                if play.demo_orbit(delta) {
                    return;
                }
                play.mouse += delta;
            }
        }
    }
}
