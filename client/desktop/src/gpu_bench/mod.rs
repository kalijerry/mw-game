//! `--gpu-bench 目录`：离屏跑一组固定机位和一条固定移动路线，导出每个绘制步骤的显卡耗时。
//!
//! 世界用固定种子现生成，机位固定、游戏时间冻结，同一台机器上两次结果可直接对比
//! （`--gpu-compare 旧.json 新.json`）。报告还带进世界分段耗时和硬件。参数见 `docs/guides/gpu-bench.md`，`MW_COVER` 换装饰草档位。

mod args;
pub(crate) mod case;
mod compare;
mod entry;
pub mod live;
pub(crate) mod progress;
mod report;
#[cfg(feature = "factory")]
mod route;
#[cfg(feature = "factory")]
mod scenery;
#[cfg(feature = "factory")]
mod stations;
mod stats;
pub(crate) mod summary;
#[cfg(feature = "factory")]
mod walk;
mod world_view;

pub use compare::run as compare;

#[cfg(feature = "factory")]
use crate::tool_world::ToolWorld;
#[cfg(feature = "factory")]
use crate::voxel_view as view;
#[cfg(feature = "factory")]
use mw_graphics::Renderer;
#[cfg(feature = "factory")]
use mw_stream::{LodRing, StreamConfig};
#[cfg(feature = "factory")]
use std::time::Instant;
use std::{ffi::OsString, path::Path};

#[cfg(feature = "factory")]
const SEED: i64 = 42;

#[cfg(feature = "factory")]
pub fn run(
    dir: &Path,
    args: &[OsString],
    compat: bool,
    preference: mw_graphics::BackendPreference,
) -> Result<(), String> {
    let plan = args::Plan::parse(args)?;
    let first = &plan.cases[0];
    let mut gpu = Renderer::offscreen_with_preference(first.size, compat, preference)?;
    // 子进程不能把备用后端的耗时算到窗口实际使用的接口上。
    let expected = match preference {
        mw_graphics::BackendPreference::Auto => None,
        mw_graphics::BackendPreference::Dx12 => Some("dx12"),
        mw_graphics::BackendPreference::Vulkan => Some("vulkan"),
    };
    let actual = &gpu.gpu_report().backend;
    if !compat && expected.is_some_and(|api| api != actual) {
        return Err(format!(
            "指定的图形接口不可用，当前接口为 {actual}，已停止跑分"
        ));
    }
    gpu.set_glow(first.glow)?;
    let cfg = plan.world_view.as_ref().map_or_else(
        || StreamConfig {
            radius_h: plan.radius,
            radius_v: 3,
            lod: vec![LodRing { from: 4, step: 2 }, LodRing { from: 6, step: 4 }],
            ..StreamConfig::default()
        },
        // 本机宿主按脚底区块授权，流式加载以眼睛为中心。两者可能差一层。
        |view| StreamConfig {
            radius_v: view.stream.radius_v + 1,
            ..view.stream.clone()
        },
    );
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let clock = Instant::now();
    let mut world = ToolWorld::create(&models, SEED, cfg)?;
    let world_took = clock.elapsed();
    if plan.world_view.is_some() {
        world.use_desktop_sync();
    }
    let game = &mut world.game;
    if let Some(view) = &plan.world_view {
        // 连接后立即用玩家的竖直半径发请求，不为宿主预留的范围多加载一层。
        game.set_vertical_view(view.stream.radius_v);
        game.set_bushy_leaves(view.bushy);
        game.set_ground_cover(view.cover);
    } else {
        game.set_ground_cover(crate::voxel_app::cover_from_env());
    }
    // 进世界按要测的最高档装配，那是这台机器上最慢的情况。
    let top = plan
        .cases
        .iter()
        .max_by_key(|c| c.tier as u8)
        .unwrap_or(first);
    gpu.set_glow(top.glow)?;
    let clock = Instant::now();
    let made = view::prepare(
        &gpu.voxel_builder(),
        &game.tile_blocks(),
        &game.tile_names(),
        top.tier,
    )?;
    let tiles_took = made.tiles_took;
    let prepared = clock.elapsed();
    let clock = Instant::now();
    for line in view::install(&mut gpu, made)? {
        eprintln!("{line}");
    }
    let installed = clock.elapsed();
    view::fit_fog(&mut gpu, plan.radius);
    #[cfg(feature = "lab")]
    crate::lab::apply(&mut gpu, game);
    let route::Run {
        series,
        notes,
        chunks_took,
        checks,
    } = route::run(&mut world, &mut gpu, &plan, dir)?;
    let mut head = report::Head::new(&gpu, plan.rounds, plan.radius, notes);
    head.world_view = plan.world_view;
    head.pixel_checks = checks;
    head.entry = Some(entry::Entry {
        world: world_took,
        tiles: tiles_took,
        renderer: prepared.saturating_sub(tiles_took) + installed,
        chunks: chunks_took,
        tier: case::tier_key(top.tier),
        pack_size: crate::voxel_pack::chosen_size(),
    });
    report::write(dir, &head, &series)
}

/// 固定机位里有工厂方块，纯底座构建不带这项测速。
#[cfg(not(feature = "factory"))]
pub fn run(
    _dir: &Path,
    _args: &[OsString],
    _compat: bool,
    _preference: mw_graphics::BackendPreference,
) -> Result<(), String> {
    Err("--gpu-bench 需要带工厂内容的构建".into())
}
