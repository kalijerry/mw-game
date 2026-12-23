//! 标题主菜单的窗口部分：3D 实景巡航 / 静态氛围回退、语义 Toast 通知与界面事件分发。
//!
//! 菜单本身在 `mw-ui`，不碰世界和存档；彻底移除旧版裸 `egui::Area` 红字 `title-notice`。

mod backdrop_static;
mod create;
mod cruise;
mod join;
mod lan;
mod manage;
mod packs;
mod pad;

use super::{
    pacer::Pacer,
    shell::{Launch, Shell},
};
use crate::storage;
use backdrop_static::StaticBackdrop;
use cruise::{select_background_mode, CruiseScene, TitleBackgroundMode};
use mw_ui::{DrawList, NoticeLevel, Title, TitleAction};
use mw_uipaint::Translator;
use std::time::Instant;
use winit::{event::WindowEvent, event_loop::ActiveEventLoop};

pub struct TitleScene {
    shell: Shell,
    title: Title,
    translator: Translator,
    points: (f32, f32),
    scale: f32,
    start: Instant,
    pad: super::gamepad::GamepadInput,
    pad_last: Instant,
    sfx_last: Instant,
    cruise: CruiseScene,
    static_bg: StaticBackdrop,
    /// 选中的试玩场景；提示画出来一帧之后才开始搭。
    pub(super) trial: Option<&'static str>,
    input: super::binds::InputState,
    /// 正在打字：手机上要叫出软键盘。
    ime: bool,
    /// 联机页开着时在听的局域网广播。
    lan: Option<mw_local_host::Discovery>,
    /// 已接收一次进入请求，防止同帧或快速连点重复启动。
    launched: bool,
}

impl TitleScene {
    pub fn new(shell: Shell) -> Result<Self, String> {
        Self::new_with_notice(shell, None)
    }

    pub fn new_with_notice(mut shell: Shell, extra: Option<String>) -> Result<Self, String> {
        super::backdrop::clear_world_residuals(&mut shell.gpu);
        let (settings, problem) = storage::load_settings();
        storage::apply_locale(&settings.locale);
        if let Some(p) = &problem {
            eprintln!("{p}");
        }
        let scale = crate::gameui::start_scale(settings.gui_scale);
        let worlds = storage::world_entries(super::hosting::wanted(settings.solo_server));
        shell.window.set_cursor_visible(true);
        let _ = shell
            .window
            .set_cursor_grab(winit::window::CursorGrabMode::None);
        shell.window.request_redraw();
        let mut title = Title::new((0., 0.), settings.clone(), !worlds.is_empty())
            .with_worlds(worlds)
            .with_available_packs(packs::AVAILABLE)
            .with_trials(super::trial::groups());
        title.set_build_info(format!("{} · wgpu", crate::build_tag()));
        title.set_audio_devices(crate::sfx::Sfx::list_output_devices());
        for msg in extra.into_iter().chain(problem) {
            title.push_toast(msg, NoticeLevel::Error);
        }
        shell.sfx.apply_settings(&settings);
        shell.sfx.set_focused(shell.window.has_focus());
        if let Some(msg) = shell.sfx.take_notice() {
            title.set_audio_notice(Some(msg));
        }
        if let Some((addr, name)) = super::remote::last_login() {
            title = title
                .with_login(&addr, &name)
                .with_server_modes(super::remote::server_modes());
        }
        if let Some(crash) = crate::diag::latest_new_crash() {
            title.set_crash_banner(Some(mw_ui::CrashBanner {
                file_name: crash.file_name,
                report: crash.report,
            }));
        }
        Ok(Self {
            title,
            translator: Translator::new(scale),
            points: (0., 0.),
            scale,
            start: Instant::now(),
            pad: super::gamepad::GamepadInput::new(),
            pad_last: Instant::now(),
            sfx_last: Instant::now(),
            cruise: CruiseScene::new(),
            static_bg: StaticBackdrop::default(),
            trial: None,
            input: Default::default(),
            ime: false,
            lan: None,
            launched: false,
            shell,
        })
    }

    /// 推入一条标题层语义 Toast 通知（替代旧版裸 `egui::Area` 红字）。
    pub(super) fn push_toast(&mut self, msg: impl Into<String>, level: NoticeLevel) {
        self.title.push_toast(msg, level);
    }

    pub(super) fn pacer(&mut self) -> (&mut Pacer, &winit::window::Window) {
        (&mut self.shell.pacer, &self.shell.window)
    }

    pub(super) fn shell_mut(&mut self) -> &mut Shell {
        &mut self.shell
    }

    pub fn into_shell(self) -> Shell {
        if self.ime {
            self.shell.window.set_ime_allowed(false);
        }
        self.shell
    }

    /// 返回要开的世界；没有选定时返回空。
    pub fn event(
        &mut self,
        events: &ActiveEventLoop,
        event: WindowEvent,
    ) -> Result<Option<Launch>, String> {
        if self.handle_rebind_event(&event) {
            return Ok(None);
        }
        let _ = self.shell.gui.on_window_event(&self.shell.window, &event);
        match event {
            WindowEvent::Focused(focused) => self.shell.sfx.set_focused(focused),
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                self.shell.gpu.resize(size.into());
            }
            WindowEvent::RedrawRequested => return self.draw(events),
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, events: &ActiveEventLoop) -> Result<Option<Launch>, String> {
        let size = self.shell.window.inner_size();
        if self.shell.pacer.hidden() || size.width == 0 || size.height == 0 {
            return Ok(None);
        }
        if let Some(id) = self.trial.take() {
            return Ok(Some(Launch::Trial(id)));
        }
        self.tick_sfx();
        self.listen_lan();
        let seconds = self.start.elapsed().as_secs_f32();
        let ctx = self.shell.gui.egui_ctx().clone();
        let raw = self.take_egui_input();
        let mut pad_events = self.poll_pad_events();
        let mut launch = None;
        let mut list = DrawList::default();
        let mut scale = self.scale;
        let mut bg_mode = TitleBackgroundMode::StaticFallback;

        let full = ctx.run_ui(raw, |root| {
            let c = root.ctx();
            let rect = c.content_rect();
            let points = (rect.width(), rect.height());
            scale = mw_ui::effective_scale(self.title.settings().gui_scale, points);
            if points != self.points || scale != self.scale {
                (self.points, self.scale) = (points, scale);
                self.translator.set_scale(scale);
                self.title.set_size((points.0 / scale, points.1 / scale));
            }
            let view = (points.0 / scale, points.1 / scale);
            let (input, time) = c.input(|i| (i.events.clone(), i.time));
            let typing = self.title.is_text_editing();
            for ev in self
                .translator
                .translate(&input, time, typing)
                .into_iter()
                .chain(std::mem::take(&mut pad_events))
            {
                let was_listening = self.title.listening_key();
                let actions = self.title.event(&ev);
                if was_listening
                    && !self.title.listening_key()
                    && actions
                        .iter()
                        .any(|a| matches!(a, TitleAction::SettingsChanged(_)))
                {
                    self.save_title_settings();
                }
                for action in actions {
                    if self.launched || launch.is_some() {
                        break;
                    }
                    match action {
                        TitleAction::CreateWorld {
                            seed_text,
                            profile,
                            flat,
                            packs,
                        } => match create::launch(&seed_text, profile, flat, packs) {
                            Some(new) => launch = Some(new),
                            None => self.push_toast(
                                mw_ui::i18n::tr("desk.title.seed_out_of_range"),
                                NoticeLevel::Error,
                            ),
                        },
                        TitleAction::Continue => launch = Some(Launch::Continue),
                        TitleAction::OpenWorld { slug } => launch = self.open_world(&slug),
                        join @ TitleAction::ConnectServer { .. } => launch = self.join(join),
                        TitleAction::PerfTest => {
                            self.save_title_settings();
                            launch = Some(Launch::Perf);
                        }
                        TitleAction::SettingsDone(s) => {
                            self.sync_sfx_settings(&s);
                            self.save_title_settings();
                        }
                        TitleAction::SettingsChanged(s) => {
                            storage::sync_locale(&s.locale);
                            self.sync_sfx_settings(&s);
                        }
                        TitleAction::DismissCrashBanner { file_name } => {
                            if let Err(e) = crate::diag::acknowledge_crash(&file_name) {
                                let msg = mw_ui::i18n::tr_args(
                                    "desk.title.crash_ack_failed",
                                    &[("error", &e.to_string())],
                                );
                                crate::diag::log(mw_telemetry::Level::Warn, "title", &msg);
                                eprintln!("{msg}");
                                self.push_toast(msg, NoticeLevel::Warning);
                            }
                        }
                        TitleAction::Exit => events.exit(),
                        other => self.manage_world(other),
                    }
                }
            }
            self.shell.sfx.play_ui_sounds(self.title.take_sounds());
            self.serve_keymap_request();
            let keyboard = self.title.wants_keyboard();
            let tapped = input.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Touch {
                        phase: egui::TouchPhase::End,
                        ..
                    }
                )
            });
            if keyboard != self.ime || keyboard && tapped {
                self.ime = keyboard;
                self.shell.window.set_ime_allowed(keyboard);
            }

            let reduced = self.title.settings().accessibility.reduces_motion();
            bg_mode = select_background_mode(
                self.shell.backdrop,
                self.title.settings(),
                view,
                cfg!(target_os = "android"),
            );
            if bg_mode == TitleBackgroundMode::StaticFallback {
                self.static_bg.paint(c, seconds, reduced);
            }
            self.title.draw(&mut list);
            crate::agent::ui_tree::record_draw_list(&list, scale);
            self.paint_list(c, &list, scale);
        });
        if launch.is_some() {
            self.launched = true;
            self.shell.gpu.apply_egui_textures(full.textures_delta);
            return Ok(launch);
        }

        self.render_background_frame(bg_mode, seconds, &ctx, full)?;
        self.shell.pacer.wait(0);
        self.shell.window.request_redraw();
        Ok(None)
    }
}
