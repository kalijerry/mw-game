//! 体素局的窗口循环。与旧工场会话各自独立：用 `--voxel` 启动时进入这里。

use crate::{probe::{timed, Dev}, voxel_ui::VoxelUi, voxel_view as view};
use glam::Vec2;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
use std::{
    collections::HashSet,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode as Key, PhysicalKey},
    window::{Window, WindowId},
};

/// 一天的长度，秒。
const DAY_SECONDS: f32 = 600.;

mod config;
mod flow;
use config::{far_view, seed};

struct Play {
    dev: Option<crate::probe::Dev>,
    window: Arc<Window>,
    gui: egui_winit::State,
    gpu: Renderer,
    game: VoxelGame,
    vui: VoxelUi,
    notice: (String, Instant),
    keys: HashSet<Key>,
    last: Instant,
    start: Instant,
    locked: bool,
    mouse: Vec2,
    scroll: i32,
    slot: Option<usize>,
    attack: bool,
    using: bool,
    use_pressed: bool,
    holding: String,
}

impl Play {
    fn open(events: &ActiveEventLoop, compat: bool, high: bool, dev: Option<Dev>) -> Result<Self, String> {
        let attrs = Window::default_attributes()
            .with_title(format!("MW · 体素世界 {}", crate::build_tag()))
            .with_inner_size(LogicalSize::new(1280., 800.))
            .with_min_inner_size(LogicalSize::new(960., 600.));
        let window = Arc::new(events.create_window(attrs).map_err(|e| e.to_string())?);
        let mut gpu = Renderer::window(window.clone(), window.inner_size().into(), compat)?;
        if let Some(d) = &dev {
            d.attach_gpu(&gpu);
        }
        let (models, problems) = crate::voxel_pack::models();
        problems.iter().for_each(|p| eprintln!("{p}"));
        let game = VoxelGame::open_with(
            &models,
            crate::storage::voxel_world_dir(),
            seed(),
            far_view(),
        )?;
        let vui = VoxelUi::new(&game)?;
        for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), high)? {
            eprintln!("{line}");
        }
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
        Ok(Self {
            dev,
            window,
            gui,
            gpu,
            game,
            vui,
            notice: (String::new(), Instant::now()),
            keys: HashSet::new(),
            last: Instant::now(),
            start: Instant::now(),
            locked: false,
            mouse: Vec2::ZERO,
            scroll: 0,
            slot: None,
            attack: false,
            using: false,
            use_pressed: false,
            holding: String::new(),
        })
    }

    fn draw(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        if let Some(d) = &self.dev {
            d.hub.frame();
        }
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        let input = self.sample();
        let mut out = timed(&self.dev, "update", || self.vui.frame(&mut self.game, &input, dt));
        view::upload(&mut self.gpu, &mut out);
        self.holding = out.holding.clone();
        if let Some(n) = out.notices.pop() {
            self.notice = (n, now + Duration::from_secs(3));
        }
        let seconds = (now - self.start).as_secs_f32();
        self.gpu.time_of_day = 0.3 + seconds / DAY_SECONDS;
        let stats = self.game.stats();
        let mut info = format!("区块 {}  网格 {}", stats.loaded, stats.live_meshes);
        if now < self.notice.1 {
            info = format!("{}    {info}", self.notice.0);
        }
        let marks = view::marks(&out);
        let ctx = self.gui.egui_ctx().clone();
        let raw = self.gui.take_egui_input(&self.window);
        let holding = self.holding.clone();
        let full = timed(&self.dev, "ui", || {
            self.vui.run(&mut self.game, &ctx, raw, &|c| view::hud(c, &holding, &info))
        });
        let frame = Frame {
            eye: out.camera.eye,
            forward: self.game.player().look.direction(),
            seconds,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &marks,
        };
        timed(&self.dev, "render", || self.gpu.draw(&frame, &ctx, full, None))?;
        if let Some(d) = &self.dev {
            d.gauges(stats.loaded, stats.live_meshes, self.gpu.gpu_ms());
        }
        for action in self.vui.take_actions() {
            self.ui_action(events, action);
        }
        self.window.request_redraw();
        Ok(())
    }

    fn event(&mut self, events: &ActiveEventLoop, event: WindowEvent) -> Result<(), String> {
        let _ = self.gui.on_window_event(&self.window, &event);
        match event {
            WindowEvent::CloseRequested => {
                self.save();
                events.exit()
            }
            WindowEvent::Focused(false) => self.grab(false),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                self.gpu.resize(size.into());
            }
            WindowEvent::RedrawRequested => self.draw(events)?,
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    if event.state.is_pressed() && !event.repeat {
                        self.key_down(k);
                    } else if !event.state.is_pressed() {
                        self.keys.remove(&k);
                    }
                }
            }
            WindowEvent::MouseInput { button, state, .. } => {
                let down = state == ElementState::Pressed;
                if self.vui.ui.open() {
                    // 界面接管鼠标，点击交给界面。
                } else if down && !self.locked {
                    self.grab(true);
                } else if button == MouseButton::Left {
                    self.attack = down;
                } else if button == MouseButton::Right {
                    self.using = down;
                    self.use_pressed |= down;
                }
            }
            WindowEvent::MouseWheel { delta, .. } if self.locked => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(v) => v.y as f32,
                };
                self.scroll -= y.signum() as i32;
            }
            _ => {}
        }
        Ok(())
    }

    fn key_down(&mut self, key: Key) {
        const DIGITS: [Key; 9] = [
            Key::Digit1,
            Key::Digit2,
            Key::Digit3,
            Key::Digit4,
            Key::Digit5,
            Key::Digit6,
            Key::Digit7,
            Key::Digit8,
            Key::Digit9,
        ];
        match key {
            // Esc 交给界面：打开暂停菜单或关闭当前界面。
            Key::Escape => {}
            Key::KeyC => match self.vui.ui.toggle_mode() {
                Ok(mode) => {
                    self.notice = (
                        format!("{}模式", mode.label()),
                        Instant::now() + Duration::from_secs(3),
                    )
                }
                Err(e) => self.notice = (e, Instant::now() + Duration::from_secs(3)),
            },
            k => {
                self.keys.insert(k);
                self.slot = DIGITS.iter().position(|d| *d == k).or(self.slot);
            }
        }
    }
}

struct App {
    play: Option<Play>,
    error: Option<String>,
    compat: bool,
    high: bool,
    dev: Option<Dev>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.play.is_none() {
            match Play::open(events, self.compat, self.high, self.dev.take()) {
                Ok(play) => self.play = Some(play),
                Err(e) => {
                    self.error = Some(e);
                    events.exit();
                }
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(play) = &mut self.play {
            if let Err(e) = play.event(events, event) {
                self.error = Some(e);
                events.exit();
            }
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let (Some(play), DeviceEvent::MouseMotion { delta: (x, y) }) = (&mut self.play, event) {
            if play.locked {
                play.mouse += Vec2::new(x as f32, y as f32);
            }
        }
    }
}

pub fn run(compat: bool, high: bool, probe: bool) -> Result<(), String> {
    let mut app = App {
        play: None,
        error: None,
        compat,
        high,
        dev: probe.then(Dev::start),
    };
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    if let Some(path) = app.play.as_ref().and_then(|p| p.dev.as_ref()?.finish()) {
        eprintln!("诊断报告：{}", path.display());
    }
    app.error.map_or(Ok(()), Err)
}
