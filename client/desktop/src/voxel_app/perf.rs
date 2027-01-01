//! 性能测试页的窗口部分：画 `mw-ui` 的页面，起停测试子进程。
//!
//! 测试在子进程里离屏画，本窗口测试期间只画天空和进度，帧率压得很低，免得和它抢显卡。

mod report;
mod run;

use super::shell::Shell;
use crate::storage;
use glam::Vec3;
use mw_scene::scene::Frame;
use mw_ui::perf_screen::{PerfAction, PerfScreen, PerfView};
use mw_ui::{DrawList, Settings};
use mw_uipaint::{paint_with_skin, FlatIcons, Translator};
use run::{Current, Depth, Run, State};
use std::time::Instant;
use winit::{event::WindowEvent, event_loop::ActiveEventLoop};

/// 页面停着时和测试跑着时的画面帧率。
const IDLE_FPS: u32 = 30;
const RUNNING_FPS: u32 = 4;

pub struct PerfScene {
    shell: Shell,
    screen: PerfScreen,
    settings: Settings,
    translator: Translator,
    points: (f32, f32),
    scale: f32,
    run: Option<Run>,
    sfx_last: Instant,
    compat: bool,
}

impl PerfScene {
    pub fn new(mut shell: Shell, compat: bool) -> Self {
        shell.gpu.clear_world_residuals();
        let (settings, _) = storage::load_settings();
        storage::apply_locale(&settings.locale);
        shell.sfx.apply_settings(&settings);
        shell.sfx.set_focused(shell.window.has_focus());
        let scale = crate::gameui::start_scale(settings.gui_scale);
        shell.window.set_cursor_visible(true);
        let _ = shell
            .window
            .set_cursor_grab(winit::window::CursorGrabMode::None);
        shell.window.request_redraw();
        Self {
            shell,
            screen: PerfScreen::default(),
            settings,
            translator: Translator::new(scale),
            points: (0., 0.),
            scale,
            run: None,
            sfx_last: Instant::now(),
            compat,
        }
    }

    pub(super) fn pacer(&mut self) -> (&mut super::pacer::Pacer, &winit::window::Window) {
        (&mut self.shell.pacer, &self.shell.window)
    }

    pub(super) fn shell_mut(&mut self) -> &mut Shell {
        &mut self.shell
    }

    pub(in crate::voxel_app) fn window(&self) -> &winit::window::Window {
        &self.shell.window
    }

    pub fn into_shell(self) -> Shell {
        self.shell
    }

    /// 返回 `true` 表示玩家要回标题界面。
    pub fn event(&mut self, events: &ActiveEventLoop, event: WindowEvent) -> Result<bool, String> {
        let _ = self.shell.gui.on_window_event(&self.shell.window, &event);
        match event {
            WindowEvent::Focused(focused) => self.shell.sfx.set_focused(focused),
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                self.shell.gpu.resize(size.into());
            }
            WindowEvent::RedrawRequested => return self.draw(),
            _ => {}
        }
        Ok(false)
    }

    /// 看看子进程走到哪了，更新页面。
    fn follow(&mut self) {
        let Some(run) = &mut self.run else {
            return;
        };
        self.screen.view = match run.poll() {
            State::Running { done, status } => PerfView::Running { done, status },
            State::Done => report::view(run.dir()),
            State::Failed(why) => PerfView::Failed(why),
        };
    }

    fn act(&mut self, action: PerfAction) -> bool {
        match action {
            PerfAction::Quick => self.start(Depth::Quick),
            PerfAction::Full => self.start(Depth::Full),
            PerfAction::Occlusion => self.start(Depth::Occlusion(Current {
                size: self.shell.window.inner_size().into(),
                shaders: self.settings.shaders,
                glow: self.settings.glow,
                radius: self.settings.render_distance,
            })),
            PerfAction::Cancel => {
                self.run = None;
                self.screen.view = PerfView::Ready;
            }
            PerfAction::OpenFolder => {
                if let Some(run) = &self.run {
                    if let Err(e) = crate::storage::open_folder(run.dir()) {
                        eprintln!("{e}");
                    }
                }
            }
            PerfAction::Back => return true,
        }
        false
    }

    fn start(&mut self, depth: Depth) {
        if self.shell.gpu.backend_name() == "metal" {
            self.screen.view = PerfView::Failed(mw_ui::i18n::tr("desk.perf.native_metal"));
            return;
        }
        let active = self.shell.gpu.gpu_info().backend;
        match Run::start(depth, self.compat, &active) {
            Ok(run) => {
                self.run = Some(run);
                self.follow();
            }
            Err(why) => self.screen.view = PerfView::Failed(why),
        }
    }

    fn draw(&mut self) -> Result<bool, String> {
        let size = self.shell.window.inner_size();
        if self.shell.pacer.hidden() || size.width == 0 || size.height == 0 {
            return Ok(false);
        }
        self.follow();
        let now = Instant::now();
        let dt = mw_ui::clamp_dt(now.saturating_duration_since(self.sfx_last).as_secs_f32());
        let sfx_ms = (dt * 1000.0).round().min(100.0) as u32;
        self.sfx_last = now;
        self.shell.sfx.tick_ui(sfx_ms);
        let ctx = self.shell.gui.egui_ctx().clone();
        let mut raw = self.shell.gui.take_egui_input(&self.shell.window);
        self.shell.gpu.map_pointer(&mut raw);
        raw.events.extend(crate::agent::take_egui_events());
        let mut back = false;
        let mut list = DrawList::default();
        let mut scale = self.scale;
        let full = ctx.run_ui(raw, |root| {
            let c = root.ctx();
            let rect = c.content_rect();
            let points = (rect.width(), rect.height());
            scale = mw_ui::effective_scale(self.settings.gui_scale, points);
            if points != self.points || scale != self.scale {
                (self.points, self.scale) = (points, scale);
                self.translator.set_scale(scale);
            }
            let view = (points.0 / scale, points.1 / scale);
            let (input, time) = c.input(|i| (i.events.clone(), i.time));
            let tick = mw_ui::UiEvent::Tick { dt };
            if let Some(action) = self.screen.event(view, &tick) {
                back |= self.act(action);
            }
            for ev in self.translator.translate(&input, time, false) {
                if let Some(action) = self.screen.event(view, &ev) {
                    back |= self.act(action);
                }
            }
            self.shell.sfx.play_ui_sounds(self.screen.take_sounds());
            self.screen.draw(view, &self.settings, &mut list);
            crate::agent::set_ui_snapshot(&list, scale);
            let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("mw-perf"));
            paint_with_skin(
                &c.layer_painter(layer),
                &list,
                scale,
                egui::Vec2::ZERO,
                &FlatIcons,
                Some(&self.shell.skin),
            );
        });
        if back {
            self.shell.gpu.apply_egui_textures(full.textures_delta);
            return Ok(true);
        }
        // 眼睛放到高空朝上看：进过世界再来这里时，区块全在视野外，几乎不花显卡。
        let frame = Frame {
            eye: Vec3::new(0., 10_000., 0.).into(),
            forward: Vec3::new(0., 0.9, 0.436),
            up: Vec3::Y,
            seconds: 0.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        self.shell.gpu.set_time_of_day(0.45);
        let shot = crate::agent::take_shot_for_draw();
        let pre = shot.as_deref().map(crate::agent::stamp_shot);
        let draw_res = self.shell.gpu.draw(&frame, &ctx, full, shot.as_deref());
        for (path, result) in self.shell.gpu.take_shots() {
            let _ = crate::agent::finish_shot(&path, &result);
        }
        if let (Some(path), Some(pre)) = (shot.as_deref(), pre.as_ref()) {
            crate::agent::after_shot_draw(path, pre, &draw_res);
        }
        crate::agent::poll_shot_timeout();
        draw_res?;
        let running = matches!(self.screen.view, PerfView::Running { .. });
        let cap = if running { RUNNING_FPS } else { IDLE_FPS };
        self.shell.pacer.finish_frame(now, Instant::now(), cap);
        Ok(false)
    }
}
