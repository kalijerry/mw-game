//! 加载页后台消息消费、窗口线程分步准备与 `App` 侧场景切换。

use super::state::{remove_incomplete_dir, LoadStep};
use super::worker::{PreparedWorld, WorkerJob, WorkerMsg};
use super::{LoadingOutcome, LoadingRequest, LoadingScene};
use crate::storage;
use crate::voxel_app::draw::{begin_chunk_diag, sync_chunk_diag};
use crate::voxel_app::shaders;
use crate::voxel_app::shell::{App, Launch, Scene, Shell};
use mw_graphics::voxel::pack::Tier;
use mw_ui::loading_screen::LoadingPhase;
use std::sync::mpsc::TryRecvError;
use winit::event_loop::ActiveEventLoop;

impl LoadingScene {
    #[cfg(feature = "trials")]
    pub(in crate::voxel_app) fn for_trial(&mut self, trial: &'static mw_trials::Trial) {
        if trial.top_tier {
            self.tier = Tier::Top;
        }
        self.trial = Some(trial);
    }

    /// 窗口隐藏时也持续消费后台进度，恢复可见时直接显示最新阶段。
    pub(in crate::voxel_app) fn poll_background(&mut self) -> Option<LoadingOutcome> {
        if self.aborted {
            return None;
        }
        if let Some(err) = self.drain_worker() {
            return Some(LoadingOutcome::Failed(err));
        }
        match self.step_window_work() {
            Ok(done) => done,
            Err(err) => {
                self.cancel();
                Some(LoadingOutcome::Failed(err))
            }
        }
    }

    pub(super) fn drain_worker(&mut self) -> Option<String> {
        let (mut disconnected, mut failed, mut prepared) = (false, None, None);
        let coord_id = self.coord.active_id().unwrap_or(0);
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(WorkerMsg::Phase { job_id, phase }) if job_id == self.job_id => {
                        self.coord.on_phase(coord_id, phase);
                    }
                    Ok(WorkerMsg::CreatedDir { job_id, dir }) if job_id == self.job_id => {
                        self.coord.record_created_dir(coord_id, dir);
                    }
                    Ok(WorkerMsg::Detail { job_id, text }) if job_id == self.job_id => {
                        self.coord.on_detail(coord_id, text);
                    }
                    Ok(WorkerMsg::Prepared {
                        job_id,
                        prepared: world,
                    }) if job_id == self.job_id => {
                        prepared = Some(*world);
                        break;
                    }
                    Ok(WorkerMsg::Failed { job_id, error }) if job_id == self.job_id => {
                        failed = Some(error);
                        break;
                    }
                    Ok(_) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if let Some(err) = failed {
            let _ = self.rx.take();
            let _ = self.prepared.take();
            remove_incomplete_dir(self.coord.fail(coord_id).as_deref());
            return Some(err);
        }
        if let Some(world) = prepared {
            self.apply_prepared(coord_id, world);
        } else if disconnected && self.prepared.is_none() {
            let _ = self.rx.take();
            remove_incomplete_dir(self.coord.fail(coord_id).as_deref());
            return Some(mw_ui::i18n::tr("desk.title.no_continue"));
        }
        None
    }

    fn apply_prepared(&mut self, coord_id: u64, mut world: PreparedWorld) {
        self.rx = None;
        self.settings = world.settings.clone();
        storage::apply_locale(&self.settings.locale);
        let session = world.hosted.as_ref().map(|h| &h.session);
        begin_chunk_diag(&mut world.game, session, true);
        self.prepared = Some(world);
        self.coord.on_prepared(coord_id);
    }

    pub(super) fn step_window_work(&mut self) -> Result<Option<LoadingOutcome>, String> {
        // 这几步都在窗口线程上做，单独记下来，卡住时录制里看得出是哪一步。
        let name = match self.coord.step {
            LoadStep::PrepareAudio => "load.audio",
            LoadStep::PrepareShaders => "load.shaders",
            LoadStep::PrepareChunks => "load.chunks",
            _ => return Ok(None),
        };
        crate::probe::timed(name, || self.window_step())
    }

    fn window_step(&mut self) -> Result<Option<LoadingOutcome>, String> {
        match self.coord.step {
            LoadStep::PrepareAudio => {
                if let Some(p) = self.prepared.as_mut() {
                    let mut overlay = match &p.hosted {
                        Some(h) => crate::overlay::Overlay::hosted(h.host.dir().to_owned()),
                        None => crate::overlay::Overlay::new(p.world.clone()),
                    };
                    let hosted = p.hosted.is_some();
                    if hosted {
                        overlay.net = Some(crate::overlay::NetHudState::connecting());
                    } else {
                        overlay.load_home();
                    }
                    overlay.start_audio_with_device(
                        crate::voxel_pack::pack_dir(),
                        p.settings.output_device.as_deref(),
                    );
                    let vui = crate::voxel_ui::VoxelUi::in_world(&p.game)?;
                    self.overlay = Some(overlay);
                    self.vui = Some(vui);
                    self.coord
                        .advance_step(LoadStep::PrepareShaders, LoadingPhase::PrepareShaders);
                }
            }
            LoadStep::PrepareShaders => {
                if let Some(p) = self.prepared.as_mut() {
                    let Some(building) = self.building.take() else {
                        self.building = Some(shaders::Shaders::begin(
                            self.shell.gpu.as_mut(),
                            &p.game,
                            self.tier,
                            p.settings.shaders,
                        )?);
                        return Ok(None);
                    };
                    let ready = building.ready();
                    // 趁渲染器在后台构建，给实际窗口装上这套图标与皮肤，不模拟一帧游玩。
                    if let Some(icons) = p.icons.take() {
                        let ui = &mut self.vui.as_mut().expect("vui ready").ui;
                        let ctx = self.shell.gui.egui_ctx();
                        crate::probe::timed("load.ui", || {
                            ui.prepare_assets(ctx, || icons);
                        });
                        self.warm.glyphs = super::warm::HudGlyphs::new(
                            ctx,
                            self.overlay.as_ref().expect("overlay ready"),
                            ui,
                            p.game.is_pure_base_mainline(),
                            self.scale,
                        );
                    } else if !ready {
                        self.warm.glyphs.step(self.shell.gui.egui_ctx());
                    }
                    if !ready {
                        self.building = Some(building);
                        return Ok(None);
                    }
                    let s = building.finish(self.shell.gpu.as_mut(), &p.game)?;
                    self.shell.gpu.fit_fog(p.radius_h);
                    self.shaders = Some(s);
                    // 排在装贴图后面：文件刚读过，不和它抢硬盘。
                    self.hand = Some(crate::hand::shelf::Shelf::open());
                    self.coord
                        .advance_step(LoadStep::PrepareChunks, LoadingPhase::PrepareChunks);
                }
            }
            LoadStep::PrepareChunks => {
                if let Some(p) = self.prepared.as_mut() {
                    let (mut update, r, enter) = match &p.hosted {
                        Some(h) => {
                            let step = self.warm.step(&mut p.game, &h.session);
                            (step.update, step.progress, step.enter)
                        }
                        None => {
                            let update = p.game.loading_stream_step();
                            let r = p.game.loading_readiness();
                            (update, r, r.ready)
                        }
                    };
                    self.shell.gpu.follow(p.game.player().camera().eye);
                    let removed: Vec<[mw_world::Coord; 3]> =
                        update.removed.drain(..).map(|k| k.map(i64::from)).collect();
                    self.shell.gpu.upload_chunks(&removed, &update.meshes);
                    let session = p.hosted.as_ref().map(|h| &h.session);
                    sync_chunk_diag(&mut p.game, session, &update.meshes);
                    self.coord.on_chunk_progress(r.done, r.total);
                    if enter && p.rigs.done() {
                        if let (Some(prepared), Some(gpu)) =
                            (p.grid.take(), self.shell.gpu.as_wgpu_mut())
                        {
                            crate::probe::timed("load.grid.install", || {
                                let traced = p.settings.global_light;
                                crate::top_effects::preload(gpu, &p.game, traced);
                                crate::voxel_grid::warm(gpu, &p.game, prepared);
                            });
                        }
                        self.coord.finish_ready(self.coord.active_id().unwrap_or(0));
                        return Ok(Some(LoadingOutcome::Ready));
                    }
                    // 复用渲染器时着色器可能立刻就绪。只借没有网格上传和卸载的空帧继续预排。
                    if update.meshes.is_empty() && removed.is_empty() {
                        self.warm.glyphs.step(self.shell.gui.egui_ctx());
                    }
                }
            }
            _ => {}
        }
        Ok(None)
    }
}

impl App {
    /// 将标题页的本地启动请求翻译为后台加载任务，分配全局单调 `job_id`。
    pub(in crate::voxel_app) fn start_loading_launch(&mut self, shell: Shell, launch: Launch) {
        let job = match launch {
            Launch::Local {
                dir,
                seed,
                profile,
                creative,
                packs,
                edition,
                is_new,
                preset,
                gamerules,
            } if is_new || dir.is_none() => WorkerJob::Create {
                dir,
                seed,
                profile,
                creative,
                packs,
                edition,
                preset,
                gamerules,
            },
            Launch::Local {
                dir: Some(dir),
                seed,
                profile,
                creative,
                packs,
                preset,
                ..
            } => WorkerJob::ExistingLocal {
                dir,
                seed,
                profile,
                creative,
                packs,
                preset,
            },
            Launch::OpenWorld { slug } => WorkerJob::OpenWorld { slug },
            Launch::Continue => WorkerJob::Continue,
            _ => return,
        };
        let job_id = self.next_job_id;
        self.next_job_id = self.next_job_id.saturating_add(1);
        let req = LoadingRequest {
            job_id,
            job,
            tier: self.tier,
        };
        self.scene = Some(Scene::Loading(Box::new(LoadingScene::new(shell, req))));
    }

    /// 统一处理加载场景退出结果（前台事件与后台轮询共用）。
    pub(in crate::voxel_app) fn finish_loading(
        &mut self,
        events: &ActiveEventLoop,
        mut loading: Box<LoadingScene>,
        outcome: LoadingOutcome,
    ) {
        match outcome {
            LoadingOutcome::Ready => {
                let play = crate::probe::timed("load.enter", || loading.finish_ready());
                self.scene = Some(Scene::Play(Box::new(play)));
            }
            LoadingOutcome::Failed(err) => {
                loading.cancel();
                self.back_to_title(events, loading.into_shell(), err);
            }
            LoadingOutcome::Cancelled => {
                self.show_title(events, loading.into_shell());
            }
        }
    }
}
