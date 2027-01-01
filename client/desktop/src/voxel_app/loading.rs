//! 世界创建与加载场景：统一接管新建、继续游戏与打开指定存档三个入口。
//!
//! 首帧先画出加载界面，再启动后台线程执行候选扫描、校验与世界装配；
//! 窗口线程仅分帧执行音频、着色器与附近区块预热，绝不同步阻塞等待后台任务。

mod agent;
mod poll;
mod state;
mod warm;
mod worker;

use super::{pacer::Pacer, shaders, shell::Shell, Play};
use crate::storage;
use mw_graphics::voxel::pack::Tier;
use mw_ui::{
    loading_screen::{LoadingAction, LoadingKind, LoadingPhase, LoadingScreen},
    DrawList, Settings,
};
use mw_uipaint::{FlatIcons, Translator};
use state::{LoadStep, LoadingCoordinator};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::Receiver,
    Arc, Mutex,
};
use std::time::Instant;
use winit::{event::WindowEvent, event_loop::ActiveEventLoop};
pub(super) use worker::WorkerJob;
use worker::{spawn_worker, PreparedWorld, WorkerMsg};
mod start_worker_if_waiting;

/// 加载页前台动画帧率上限（失焦时由 `Pacer` 自动压到后台帧率）。
const LOADING_FPS: u32 = 60;
/// 动画时钟单步上限，避免系统休眠恢复后亮段瞬移。
const MAX_ANIM_DT_SECS: f32 = 0.1;

/// 退出加载场景时的结果。
pub(super) enum LoadingOutcome {
    Ready,
    Failed(String),
    Cancelled,
}

/// 标题页交接给加载场景的启动请求。
pub(super) struct LoadingRequest {
    pub job_id: u64,
    pub job: WorkerJob,
    pub tier: Tier,
}

pub struct LoadingScene {
    feed: crate::render_host::Feed,
    shell: Shell,
    screen: LoadingScreen,
    coord: LoadingCoordinator,
    settings: Settings,
    translator: Translator,
    points: (f32, f32),
    scale: f32,
    job_id: u64,
    pending_job: Option<WorkerJob>,
    rx: Option<Receiver<WorkerMsg>>,
    cancel: Arc<AtomicBool>,
    created_slot: Arc<Mutex<Option<PathBuf>>>,
    prepared: Option<PreparedWorld>,
    /// 本地宿主的世界进游戏前收脚下区块。
    warm: warm::Warm,
    overlay: Option<crate::overlay::Overlay>,
    vui: Option<crate::voxel_ui::VoxelUi>,
    shaders: Option<shaders::Shaders>,
    /// 后台读的手持模型，进游戏时交给第一人称的手。
    hand: Option<crate::hand::shelf::Shelf>,
    /// 另一条线程上还没建完的渲染器。
    building: Option<shaders::Starting>,
    tier: Tier,
    last_anim: Instant,
    aborted: bool,
    /// 这次装的是功能试玩场景，进去后照它布置。
    #[cfg(feature = "trials")]
    trial: Option<&'static mw_trials::Trial>,
}

impl LoadingScene {
    pub(super) fn new(shell: Shell, req: LoadingRequest) -> Self {
        let (settings, _) = storage::load_settings();
        storage::apply_locale(&settings.locale);
        let scale = crate::gameui::start_scale(settings.gui_scale);
        let (kind, phase) = match &req.job {
            WorkerJob::Create { .. } => (LoadingKind::Create, LoadingPhase::PrepareDir),
            WorkerJob::OpenWorld { .. } => (LoadingKind::Load, LoadingPhase::ValidateSave),
            WorkerJob::Continue => (LoadingKind::Load, LoadingPhase::ScanSaves),
            WorkerJob::ExistingLocal { .. } => (LoadingKind::Load, LoadingPhase::LoadPacks),
        };
        let mut coord = LoadingCoordinator::new();
        let _ = coord.begin(kind, phase);
        shell.window.set_cursor_visible(true);
        let _ = shell
            .window
            .set_cursor_grab(winit::window::CursorGrabMode::None);
        shell.window.request_redraw();
        Self {
            shell,
            feed: Default::default(),
            screen: LoadingScreen::new(kind, phase),
            coord,
            settings,
            translator: Translator::new(scale),
            points: (0., 0.),
            scale,
            job_id: req.job_id,
            pending_job: Some(req.job),
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            created_slot: Arc::new(Mutex::new(None)),
            prepared: None,
            warm: Default::default(),
            overlay: None,
            vui: None,
            shaders: None,
            hand: None,
            building: None,
            tier: req.tier,
            last_anim: Instant::now(),
            aborted: false,
            #[cfg(feature = "trials")]
            trial: None,
        }
    }

    pub(super) fn pacer(&mut self) -> (&mut Pacer, &winit::window::Window) {
        (&mut self.shell.pacer, &self.shell.window)
    }

    pub(super) fn shell_mut(&mut self) -> &mut Shell {
        &mut self.shell
    }

    pub(super) fn into_shell(self) -> Shell {
        self.shell
    }

    pub(super) fn cancel(&mut self) {
        if self.aborted {
            return;
        }
        self.aborted = true;
        self.cancel.store(true, Ordering::Release);
        (self.pending_job, self.overlay, self.vui, self.shaders) = (None, None, None, None);
        self.building = None;
        // 取消时释放已到达窗口线程或通道中的 `NewDirGuard`，自动清理新建目录。
        let _ = (self.rx.take(), self.prepared.take(), self.coord.abort());
    }

    pub(super) fn event(
        &mut self,
        events: &ActiveEventLoop,
        event: WindowEvent,
    ) -> Result<Option<LoadingOutcome>, String> {
        let _ = self.shell.gui.on_window_event(&self.shell.window, &event);
        match event {
            WindowEvent::Focused(focused) => self.shell.sfx.set_focused(focused),
            WindowEvent::CloseRequested => {
                self.cancel();
                events.exit();
            }
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => {
                self.shell.gpu.resize(s.into())
            }
            WindowEvent::RedrawRequested => return self.draw(),
            _ => {}
        }
        Ok(None)
    }

    /// 消费已准备完毕的世界并转移 `Shell` 到 `Play`，重置局内计时。
    pub(super) fn finish_ready(mut self) -> Play {
        let mut p = self.prepared.take().expect("prepared world ready");
        let overlay = self.overlay.take().expect("overlay ready");
        let vui = self.vui.take().expect("vui ready");
        let shaders = self.shaders.take().expect("shaders ready");
        // 世界已达可操作状态，此时才解除新建目录的清理守卫。
        if let Some(mut guard) = p.created_guard.take() {
            let _ = guard.disarm();
        }
        if let Ok(mut slot) = self.created_slot.lock() {
            *slot = None;
        }
        let mut play = Play::assemble(
            self.shell,
            p.world,
            p.game,
            overlay,
            vui,
            shaders,
            p.radius_h,
            p.settings.thread_auto,
        );
        play.feed = self.feed;
        play.moving = crate::moving::Moving::stocked(p.rigs);
        if let Some(shelf) = self.hand {
            play.hand = crate::hand::Hand::with_shelf(shelf);
        }
        if let Some(hosted) = p.hosted {
            play.attach(hosted);
            for held in self.warm.held {
                play.on_applied(held);
            }
        }
        for note in p.notes {
            play.set_notice(note);
        }
        #[cfg(feature = "trials")]
        if let Some(trial) = self.trial {
            play.enter_trial(trial);
        }
        play
    }
}

#[cfg(test)]
mod tests;
