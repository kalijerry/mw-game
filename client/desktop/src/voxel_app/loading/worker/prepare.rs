//! 后台工作线程的单个世界准备步骤，自 `worker.rs` 分离以控制单文件行数。

use super::{is_cancelled, PreparedWorld};
use crate::storage;
use crate::voxel_app::hosting::{self, Route};
use mw_ui::loading_screen::LoadingPhase;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

impl super::WorkerJob {
    /// 将标题页启动请求转为后台加载任务。
    pub(in crate::voxel_app::loading) fn from_launch(
        launch: crate::voxel_app::shell::Launch,
    ) -> Option<Self> {
        use crate::voxel_app::shell::Launch;
        Some(match launch {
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
                world_options,
            } if is_new || dir.is_none() => Self::Create {
                dir,
                seed,
                profile,
                creative,
                packs,
                edition,
                preset,
                gamerules,
                world_options,
            },
            Launch::Local {
                dir: Some(dir),
                seed,
                profile,
                creative,
                packs,
                preset,
                ..
            } => Self::ExistingLocal {
                dir,
                seed,
                profile,
                creative,
                packs,
                preset,
            },
            Launch::OpenWorld { slug } => Self::OpenWorld { slug },
            Launch::Continue => Self::Continue,
            _ => return None,
        })
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::voxel_app::loading) fn prepare_one(
    prepare_grid: bool,
    world: Option<PathBuf>,
    seed: i64,
    profile: mw_play::WorldProfile,
    creative: bool,
    packs: Option<mw_ui::PackSelection>,
    edition: mw_play::Edition,
    preset: Option<&'static str>,
    (gamerules, world_options): (
        Option<Box<mw_ui::GameruleSelection>>,
        Option<Box<mw_ui::WorldOptionsSelection>>,
    ),
    cancel: &AtomicBool,
    on_phase: &mut dyn FnMut(LoadingPhase),
) -> Result<Option<PreparedWorld>, String> {
    if is_cancelled(cancel) {
        return Ok(None);
    }
    on_phase(LoadingPhase::LoadPacks);
    let settings = storage::load_settings().0;
    let (budget, view_cfg) = super::super::super::pacing::requested_view(&settings);
    let radius_h = view_cfg.radius_h;
    // 仅在加载线程内等待。取消、失败时先收回本次任务的资源，绝不交给下一次进档。
    let (route, host, (models, problems, icons)) = std::thread::scope(|scope| {
        let assets = std::thread::Builder::new()
            .name("load-world-assets".into())
            .spawn_scoped(scope, crate::voxel_pack::models_and_icons);
        let route = hosting::plan(world.as_deref())?;
        let host = match &route {
            Route::Hosted(dir) if !is_cancelled(cancel) => {
                on_phase(LoadingPhase::LoadWorld);
                Some(crate::probe::timed("load.host", || {
                    hosting::start_host(dir.clone(), &view_cfg)
                })?)
            }
            _ => None,
        };
        let resources = match assets {
            Ok(task) => task
                .join()
                .unwrap_or_else(|err| std::panic::resume_unwind(err)),
            Err(_) => crate::voxel_pack::models_and_icons(),
        };
        Ok::<_, String>((route, host, resources))
    })?;
    problems.iter().for_each(|p| eprintln!("{p}"));
    if is_cancelled(cancel) {
        return Ok(None);
    }
    if let Route::Create(dir) = &route {
        on_phase(LoadingPhase::LoadWorld);
        hosting::create_with_options(
            dir,
            seed,
            profile.clone(),
            creative,
            packs,
            edition,
            (preset, gamerules.as_deref(), world_options.as_deref()),
        )?;
    }
    let (mut game, hosted, notes) = match host {
        Some(host) => hosting::connect(host, &models, view_cfg, budget)?,
        None => hosting::open_existing(&route, &models, &view_cfg, budget)?,
    };
    game.bind_city_horizon(hosted.host.dir());
    if is_cancelled(cancel) {
        return Ok(None);
    }
    let rigs = crate::moving::stock::Stock::begin(&game);
    let grid = prepare_grid.then(|| {
        crate::probe::timed("load.grid.table", || {
            crate::voxel_grid::prepare_materials(&game)
        })
    });
    Ok(Some(PreparedWorld {
        world: None,
        icons: Some(icons),
        grid,
        rigs,
        settings,
        radius_h,
        game,
        hosted: Some(hosted),
        notes,
        created_guard: None,
    }))
}
