//! macOS 原生 Metal 后端交互预览窗口（`mw-game --backend=metal`）。

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use glam::Vec3;
use mw_metal::{FrameStats, Renderer, UpscaleMode};
use mw_scene::scene::Cube;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use super::scene::{demo_cubes, demo_frame, upload_demo_voxels};
mod draw_frame;

/// 启动原生 Metal 交互预览窗口（`mw-game --backend=metal`）。
pub(super) fn run_window(time: f32) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    let mut app = PreviewApp::new(time);
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    if let Some(err) = app.error {
        return Err(err);
    }
    Ok(())
}

struct LivePreview {
    window: Arc<Window>,
    gui: egui_winit::State,
    gpu: Renderer,
    cubes: Vec<Cube>,
    eye: Vec3,
    yaw: f32,
    pitch: f32,
    keys: HashSet<KeyCode>,
    dragging: bool,
    last_cursor: Option<(f64, f64)>,
    scale: f32,
    mode: UpscaleMode,
    interp: bool,
    interp_err: Option<String>,
    last_stats: FrameStats,
    last_frame_ms: f32,
    start: Instant,
    last_tick: Instant,
}

struct PreviewApp {
    time: f32,
    live: Option<LivePreview>,
    error: Option<String>,
}

impl PreviewApp {
    fn new(time: f32) -> Self {
        Self {
            time,
            live: None,
            error: None,
        }
    }
}

impl ApplicationHandler for PreviewApp {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.live.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(format!("mw-game {} [Metal]", crate::build_tag()))
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(800.0, 500.0));
        let window = match events.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.error = Some(e.to_string());
                events.exit();
                return;
            }
        };
        let sz = window.inner_size();
        let mut gpu = match Renderer::window(&*window, [sz.width.max(1), sz.height.max(1)], true) {
            Ok(r) => r,
            Err(e) => {
                self.error = Some(e);
                events.exit();
                return;
            }
        };
        gpu.set_time_of_day(self.time);
        let mode = super::preferred_upscale(gpu.report());
        let scale = 0.67;
        gpu.set_upscale(scale, mode);
        upload_demo_voxels(&mut gpu);
        let ctx = egui::Context::default();
        crate::storage::fonts(&ctx);
        let gui = egui_winit::State::new(
            ctx,
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        window.request_redraw();
        let now = Instant::now();
        self.live = Some(LivePreview {
            window,
            gui,
            gpu,
            cubes: demo_cubes(),
            eye: Vec3::new(0.0, 4.0, 11.5),
            yaw: -std::f32::consts::FRAC_PI_2,
            pitch: -0.22,
            keys: HashSet::new(),
            dragging: false,
            last_cursor: None,
            scale,
            mode,
            interp: false,
            interp_err: None,
            last_stats: FrameStats::default(),
            last_frame_ms: 0.0,
            start: now,
            last_tick: now,
        });
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let resp = live.gui.on_window_event(&live.window, &event);
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(sz) if sz.width > 0 && sz.height > 0 => {
                live.gpu.resize([sz.width, sz.height]);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if code == KeyCode::Escape && event.state == ElementState::Pressed {
                        events.exit();
                        return;
                    }
                    if event.state == ElementState::Pressed {
                        live.keys.insert(code);
                    } else {
                        live.keys.remove(&code);
                    }
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left | MouseButton::Right,
                ..
            } => {
                live.dragging = state == ElementState::Pressed && !resp.consumed;
                if !live.dragging {
                    live.last_cursor = None;
                }
            }
            WindowEvent::CursorMoved { position, .. } if live.dragging => {
                if let Some((lx, ly)) = live.last_cursor {
                    live.yaw += (position.x - lx) as f32 * 0.005;
                    live.pitch = (live.pitch - (position.y - ly) as f32 * 0.005).clamp(-1.45, 1.45);
                }
                live.last_cursor = Some((position.x, position.y));
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = live.draw_frame() {
                    self.error = Some(e);
                    events.exit();
                } else {
                    live.window.request_redraw();
                }
            }
            _ => {}
        }
    }
}
