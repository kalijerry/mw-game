//! 窗口外壳：创建窗口和渲染器，在标题界面与游戏局之间切换。

mod open;

pub use super::seed::{fresh_seed, seed_from_input};
use super::{
    backdrop::TitleBackdrop, loading::LoadingScene, pacer::Pacer, perf::PerfScene,
    title::TitleScene, Play,
};
use crate::render_host::RenderHost;
use mw_ui::settings::GraphicsBackend;
use std::{path::PathBuf, sync::Arc};
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowId},
};

/// 标题和游戏局共用的窗口、界面输入状态、音频与渲染器，切换界面时整体移交。
pub struct Shell {
    pub window: Arc<Window>,
    pub gui: egui_winit::State,
    pub gpu: Box<dyn RenderHost>,
    pub(super) pacer: Pacer,
    /// 共享音效宿主，让标题、加载、性能页与游玩局共用同一音频会话。
    pub(super) sfx: crate::sfx::Sfx,
    /// 标题界面共用的材质包皮肤。
    pub(super) skin: mw_uipaint::GuiSkin,
    /// 最近一次退出世界时计算的安全背景视角；首次启动前为 `None`（纯天空默认视角）。
    pub(super) backdrop: Option<TitleBackdrop>,
}

impl Shell {
    pub(super) fn into_parts(self) -> (Arc<Window>, egui_winit::State, Box<dyn RenderHost>, Pacer) {
        (self.window, self.gui, self.gpu, self.pacer)
    }

    pub(super) fn into_parts_with_sfx(
        self,
    ) -> (
        Arc<Window>,
        egui_winit::State,
        Box<dyn RenderHost>,
        Pacer,
        crate::sfx::Sfx,
    ) {
        (self.window, self.gui, self.gpu, self.pacer, self.sfx)
    }
}

/// 要开的世界：本地存档目录与种子、继续游戏候选列表，或远程权威服务端配置。
pub enum Launch {
    Local {
        dir: Option<PathBuf>,
        seed: i64,
        profile: mw_play::WorldProfile,
        creative: bool,
        packs: Option<mw_ui::PackSelection>,
        /// 新建时选的版本；已有存档按存档记录打开。
        edition: mw_play::Edition,
        is_new: bool,
        /// 新建时选的生成器预设（超平坦、废城探险固定地图），`None` 是普通地形。
        /// 已有存档按存档里钉选的预设打开。
        preset: Option<&'static str>,
        /// 新建时选定的初始游戏规则。
        gamerules: Option<Box<mw_ui::GameruleSelection>>,
        /// 新建时选定的模式、难度、极限、奖励箱与世界预设。
        world_options: Option<Box<mw_ui::WorldOptionsSelection>>,
    },
    OpenWorld {
        slug: String,
    },
    Continue,
    Remote(Box<(mw_net::RemoteConfig, Option<super::remote::DirectTunnel>)>),
    /// 现搭一个功能试玩场景。
    Trial(&'static str),
    /// 性能测试页，不开世界。
    Perf,
}

pub(super) enum Scene {
    Title(Box<TitleScene>),
    Loading(Box<LoadingScene>),
    Play(Box<Play>),
    Perf(Box<PerfScene>),
}

pub(super) struct App {
    pub(super) scene: Option<Scene>,
    error: Option<String>,
    compat: bool,
    backend: Option<GraphicsBackend>,
    pub(super) tier: mw_graphics::voxel::pack::Tier,
    /// 系统收回了窗口（手机切到后台），见 `lifecycle.rs`。
    pub(super) asleep: bool,
    /// 重画链兜底，见 `redraw_watch.rs`。
    pub(super) redraw: super::redraw_watch::RedrawWatch,
    /// 代理控制状态（任务队列、平滑操作原语与加载页监测）。
    pub(super) agent: crate::agent::shell_pump::AgentHost,
    /// 全局单调递增的加载任务编号，保证过期结果被丢弃。
    pub(super) next_job_id: u64,
}

impl App {
    pub(super) fn fail(&mut self, events: &ActiveEventLoop, e: String) {
        self.error = Some(e);
        events.exit();
    }

    pub(super) fn back_to_title(&mut self, events: &ActiveEventLoop, shell: Shell, notice: String) {
        crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &notice);
        eprintln!("{notice}");
        match TitleScene::new_with_notice(shell, Some(notice)) {
            Ok(t) => self.scene = Some(Scene::Title(Box::new(t))),
            Err(e) => self.fail(events, e),
        }
    }

    pub(super) fn show_title(&mut self, events: &ActiveEventLoop, shell: Shell) {
        match TitleScene::new(shell) {
            Ok(t) => self.scene = Some(Scene::Title(Box::new(t))),
            Err(e) => self.fail(events, e),
        }
    }

    fn start(&mut self, events: &ActiveEventLoop, shell: Shell, launch: Launch) {
        match launch {
            Launch::Perf => {
                self.scene = Some(Scene::Perf(Box::new(PerfScene::new(shell, self.compat))));
            }
            Launch::Local { .. } | Launch::OpenWorld { .. } | Launch::Continue => {
                self.start_loading_launch(shell, launch);
            }
            Launch::Trial(id) => self.start_trial(events, shell, id),
            Launch::Remote(boxed) => match Play::open_remote(shell, boxed.0, boxed.1, self.tier) {
                Ok(play) => self.scene = Some(Scene::Play(Box::new(play))),
                Err((shell, err)) => self.back_to_title(events, shell, err),
            },
        }
    }

    /// 把窗口事件交给当前场景。
    pub(super) fn handle_window_event(&mut self, events: &ActiveEventLoop, event: WindowEvent) {
        self.track_window(&event);
        if matches!(event, WindowEvent::RedrawRequested) {
            if self.asleep
                || !self
                    .pacer()
                    .is_some_and(|(pacer, _)| pacer.begin_frame(super::Instant::now()))
            {
                return;
            }
            self.pump_agent(events);
        }
        match self.scene.take() {
            Some(Scene::Play(mut play)) => match play.event(events, event) {
                Err(e) => self.fail(events, e),
                Ok(()) if play.leave => {
                    self.agent
                        .leave_play(&mw_ui::i18n::tr("desk.agent.left_to_menu"));
                    crate::diag::set_world_meta("none", false, Vec::new());
                    if play.perf {
                        self.start(events, play.into_shell(), Launch::Perf);
                    } else {
                        // 整个旧世界在这里释放。
                        let shell = crate::probe::timed("leave.drop", || play.into_shell());
                        self.show_title(events, shell);
                    }
                }
                Ok(()) => self.scene = Some(Scene::Play(play)),
            },
            Some(Scene::Title(mut title)) => match title.event(events, event) {
                Err(e) => self.fail(events, e),
                Ok(Some(launch)) => self.start(events, title.into_shell(), launch),
                Ok(None) => self.scene = Some(Scene::Title(title)),
            },
            Some(Scene::Loading(mut loading)) => match loading.event(events, event) {
                Err(e) => {
                    loading.cancel();
                    self.back_to_title(events, loading.into_shell(), e);
                }
                Ok(Some(outcome)) => self.finish_loading(events, loading, outcome),
                Ok(None) => self.scene = Some(Scene::Loading(loading)),
            },
            Some(Scene::Perf(mut perf)) => match perf.event(events, event) {
                Err(e) => self.fail(events, e),
                Ok(true) => self.show_title(events, perf.into_shell()),
                Ok(false) => self.scene = Some(Scene::Perf(perf)),
            },
            None => {}
        }
    }
}

impl ApplicationHandler for App {
    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        let started = match cause {
            StartCause::ResumeTimeReached { start, .. }
            | StartCause::WaitCancelled { start, .. } => Some(start),
            _ => None,
        };
        self.finish_pace_wait(started);
    }

    fn resumed(&mut self, events: &ActiveEventLoop) {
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
        self.sleep();
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        self.idle(events);
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        self.deliver(events, event);
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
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

pub fn run(
    windows: EventLoop<()>,
    compat: bool,
    tier: mw_graphics::voxel::pack::Tier,
) -> Result<(), String> {
    run_with_backend(windows, compat, tier, None)
}

pub(crate) fn run_with_backend(
    windows: EventLoop<()>,
    compat: bool,
    tier: mw_graphics::voxel::pack::Tier,
    backend: Option<GraphicsBackend>,
) -> Result<(), String> {
    let mut app = App {
        scene: None,
        error: None,
        compat,
        backend,
        tier,
        asleep: false,
        redraw: Default::default(),
        agent: Default::default(),
        next_job_id: 1,
    };
    let result = windows.run_app(&mut app);
    crate::storage::flush_settings();
    result.map_err(|e| e.to_string())?;
    if let Some(path) = crate::probe::finish() {
        eprintln!("诊断报告：{}", path.display());
    }
    app.error.map_or(Ok(()), Err)
}
