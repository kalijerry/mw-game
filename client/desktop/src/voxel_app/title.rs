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
mod worlds;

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
mod draw;

pub struct TitleScene {
    shell: Shell,
    title: Title,
    worlds: Option<worlds::Scan>,
    landscapes: Option<create::Scan>,
    fitting: Option<crate::fitting::Window>,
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
        shell.gpu.clear_world_residuals();
        let (mut settings, problem) = storage::load_settings();
        crate::render_host::fill_backend(&mut settings, &*shell.gpu);
        storage::apply_locale(&settings.locale);
        if let Some(p) = &problem {
            eprintln!("{p}");
        }
        let scale = crate::gameui::start_scale(settings.gui_scale);
        shell.window.set_cursor_visible(true);
        let _ = shell
            .window
            .set_cursor_grab(winit::window::CursorGrabMode::None);
        shell.window.request_redraw();
        let mut title = Title::new((0., 0.), settings.clone(), false)
            .with_available_packs(packs::AVAILABLE)
            .with_trials(super::trial::groups());
        let worlds = worlds::Scan::start(&mut title, None);
        let landscapes = create::scan(&mut title);
        title.set_build_info(format!(
            "{} · {}",
            crate::build_tag(),
            settings
                .active_backend
                .as_deref()
                .unwrap_or(shell.gpu.backend_name())
        ));
        title.set_audio_devices(crate::sfx::Sfx::list_output_devices());
        title.set_sound_catalog(crate::sfx::Sfx::sound_catalog());
        if let Some(state) = shell.gpu.shader_packs(None) {
            title.update_shader_packs(state);
        }
        for msg in extra
            .into_iter()
            .chain(problem)
            .chain(storage::take_settings_notice())
        {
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
            worlds,
            landscapes,
            fitting: None,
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
}
