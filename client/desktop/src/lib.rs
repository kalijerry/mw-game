//! 客户端程序本体：窗口、标题界面和游戏局。
//!
//! 各平台的入口包只负责启动它。桌面入口（`main.rs`）调 [`main`]，由命令行参数选功能；
//! 手机入口自己建好窗口循环，准备好资源和存档目录后调 [`play`]。
// 纯底座构建里离屏工具整组不编，留下只给它们用的公共件是正常的。
#![cfg_attr(not(feature = "factory"), allow(dead_code, unused_imports))]

mod agent;
mod air;
mod audit;
#[cfg(feature = "factory")]
mod bee_cubes;
mod bench;
mod blast_view;
mod block_colors;
mod block_icons;
#[cfg(feature = "factory")]
mod cart_cubes;
mod debug_marks;
mod debugger;
mod diag;
mod dual_bench;
mod extensions;
mod factory_cubes;
mod far_options;
mod far_view;
mod fast_raster;
mod fishing_cubes;
pub mod fitting;
#[cfg(feature = "factory")]
mod frame_bench;
mod gameui;
mod global_light;
mod gpu_bench;
mod hand;
mod headless_host;
mod hurt_view;
#[cfg(feature = "lab")]
mod lab;
mod metal_backend;
mod moving;
mod overlay;
pub mod particles;
mod probe;
mod probe_ext;
mod render_host;
mod restart;
mod sfx;
mod smoke;
mod storage;
mod survival;
#[cfg(feature = "factory")]
mod tag_palette;
#[cfg(feature = "factory")]
mod tag_plates;
#[cfg(feature = "factory")]
#[cfg(test)]
mod test_game;
#[cfg(test)]
mod test_world;
#[cfg(feature = "factory")]
mod tool_world;
mod top_effects;
mod trace;
#[cfg(feature = "factory")]
mod train_cubes;
mod voxel_app;
#[cfg(all(feature = "vault", test))]
mod voxel_craft_tests;
mod voxel_grid;
#[cfg(feature = "vault")]
mod voxel_order;
mod voxel_pack;
#[cfg(feature = "factory")]
mod voxel_shot;
mod voxel_ui;
#[cfg(feature = "vault")]
mod voxel_vault;
mod voxel_view;
pub mod world_options;

use mw_graphics::voxel::pack::Tier;
use mw_telemetry::Level;
use std::{env, path::Path};

/// 版本号与构建标记（滚动测试版由 `MW_BUILD` 注入），显示在窗口标题。
fn build_tag() -> String {
    format!(
        "{} {}",
        env!("CARGO_PKG_VERSION"),
        option_env!("MW_BUILD").unwrap_or("dev")
    )
}

fn run() -> Result<(), String> {
    diag::init();
    storage::apply_locale(&storage::load_settings().0.locale);
    diag::log(
        Level::Info,
        "mw_desktop",
        &format!("starting {}", build_tag()),
    );
    let mut args: Vec<_> = env::args_os().skip(1).collect();
    let command = metal_backend::resolve_backend(&mut args)?;
    let has = |key: &str| args.iter().any(|v| v == key);
    let is_metal = command == Some(mw_ui::settings::GraphicsBackend::NativeMetal);
    let backend = if is_metal {
        metal_backend::RenderBackend::Metal
    } else {
        metal_backend::RenderBackend::Wgpu
    };
    fast_raster::configure(&args, is_metal)?;
    #[cfg(all(windows, target_arch = "x86_64", feature = "factory"))]
    if command == Some(mw_ui::settings::GraphicsBackend::NativePipeline)
        && (has("--smoke") || has("--snapshot") || has("--scene-replay"))
    {
        return render_host::native::offline::run(&args, snapshot_time())
            .inspect_err(|e| diag::log(Level::Error, "render_host", e));
    }
    if has("--scene-replay") {
        #[cfg(all(windows, target_arch = "x86_64", feature = "factory"))]
        return render_host::native::replay::original(
            &args,
            if has("--compat") {
                mw_graphics::BackendPreference::Dx12
            } else {
                render_host::preference(command.unwrap_or_default())
            },
        )
        .inspect_err(|e| diag::log(Level::Error, "render_host", e));
        #[cfg(not(all(windows, target_arch = "x86_64", feature = "factory")))]
        return Err("场景离屏回放需要带工厂内容的 Windows x64 版本".into());
    }
    if has("--gpu-light-bench") {
        if is_metal {
            metal_backend::reject_offline_tools(&args)?;
        }
        #[cfg(feature = "factory")]
        return voxel_shot::light_bench::run(
            &args,
            render_host::preference(command.unwrap_or_default()),
        );
        #[cfg(not(feature = "factory"))]
        return Err("--gpu-light-bench 需要带工厂内容的构建".into());
    }
    if is_metal {
        if let Some(i) = args.iter().position(|v| v == "--dual-bench") {
            let dir = args.get(i + 1).ok_or("--dual-bench 需要输出目录")?;
            return dual_bench::run(Path::new(dir), backend, has("--compat"), parse_tier(&args));
        }
        // 保留离屏冒烟与静态截图快捷路径，其余流程接入完整桌面宿主与探针。
        if has("--smoke") || has("--snapshot") {
            return metal_backend::dispatch(&args, has("--smoke"), snapshot_time());
        }
        metal_backend::reject_offline_tools(&args)?;
        #[cfg(not(target_os = "macos"))]
        return Err("原生 Metal 后端仅支持 macOS；请使用默认的 wgpu 后端".into());
    }
    // 要在实验状态布防之前分流：它自己只派子进程。
    #[cfg(feature = "lab")]
    if let Some(i) = args.iter().position(|v| v == "--lab-bench") {
        return lab::bench::run(args.get(i + 1));
    }
    #[cfg(feature = "lab")]
    if lab::start(&args)? {
        return Ok(());
    }
    // 只决定开局的光影档位，不改已保存的设置。
    let tier = parse_tier(&args);
    if has("--smoke") {
        let res = smoke::run();
        match &res {
            Ok(()) => diag::log(Level::Info, "mw_desktop", "smoke ok"),
            Err(e) => diag::log(Level::Error, "mw_desktop", &format!("smoke failed: {e}")),
        }
        return res;
    }
    if let Some(i) = args.iter().position(|v| v == "--gpu-bench") {
        let dir = args.get(i + 1).ok_or("--gpu-bench 需要输出目录")?;
        return gpu_bench::run(
            Path::new(dir),
            &args,
            has("--compat"),
            render_host::preference(command.unwrap_or_default()),
        );
    }
    if let Some(i) = args.iter().position(|v| v == "--gpu-compare") {
        let (Some(old), Some(new)) = (args.get(i + 1), args.get(i + 2)) else {
            return Err("--gpu-compare 需要旧、新两份 gpu-bench.json".into());
        };
        let again = args.get(i + 3).map(Path::new);
        return gpu_bench::compare(Path::new(old), Path::new(new), again);
    }
    if has("--bench") {
        return bench::run(&args, has("--compat"), tier, command.unwrap_or_default());
    }
    if let Some(i) = args.iter().position(|v| v == "--frame-bench") {
        let dir = args.get(i + 1).ok_or("--frame-bench 需要输出目录")?;
        #[cfg(feature = "factory")]
        return frame_bench::run(Path::new(dir), has("--compat"), tier);
        #[cfg(not(feature = "factory"))]
        return Err(format!("--frame-bench 需要带工厂内容的构建：{dir:?}"));
    }
    if let Some(i) = args.iter().position(|v| v == "--dual-bench") {
        let dir = args.get(i + 1).ok_or("--dual-bench 需要输出目录")?;
        return dual_bench::run(Path::new(dir), backend, has("--compat"), tier);
    }
    if let Some(i) = args.iter().position(|v| v == "--audit") {
        let dir = args.get(i + 1).ok_or("--audit 需要输出目录")?;
        return audit::run(Path::new(dir), has("--compat"), tier);
    }
    if let Some(i) = args.iter().position(|v| v == "--snapshot") {
        let path = args
            .get(i + 1)
            .ok_or_else(|| mw_ui::i18n::tr("desk.main.snapshot_path_missing"))?;
        #[cfg(feature = "factory")]
        return voxel_shot::run(Path::new(path), has("--compat"), tier, snapshot_time());
        #[cfg(not(feature = "factory"))]
        return Err(format!("--snapshot 需要带工厂内容的构建：{path:?}"));
    }
    {
        let agent_on = agent::enabled(&args);
        agent::init(agent_on);
        probe::init(agent_on || probe::enabled(&args));
        let windows = winit::event_loop::EventLoop::new().map_err(|e| e.to_string())?;
        voxel_app::run_with_backend(windows, has("--compat"), tier, command)
    }
}

/// 在建好的窗口循环里从标题界面开始游戏，退出时返回。画质按已保存的设置。
///
/// 调用前要让当前目录或它的上级含有 `assets/`，并让 `MW_SAVE_DIR` 或系统的
/// 数据目录变量指向可写的地方。
pub fn play(windows: winit::event_loop::EventLoop<()>) -> Result<(), String> {
    diag::init();
    storage::apply_locale(&storage::load_settings().0.locale);
    diag::log(
        Level::Info,
        "mw_desktop",
        &format!("starting {}", build_tag()),
    );
    probe::init(probe::enabled(&[]));
    voxel_app::run(windows, false, Tier::Baseline)
}

/// 截图的时刻（一天的 0..1）：`MW_TIME` 指定，默认白天。
fn snapshot_time() -> f32 {
    env::var("MW_TIME")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.45)
}

fn parse_tier(args: &[std::ffi::OsString]) -> Tier {
    let has = |key: &str| args.iter().any(|v| v == key);
    if has("--cinema") {
        Tier::Cinema
    } else if has("--top") {
        Tier::Top
    } else if has("--high") {
        Tier::High
    } else if has("--medium") {
        Tier::Medium
    } else if has("--low") {
        Tier::Low
    } else {
        Tier::Baseline
    }
}

/// 桌面程序的入口：按命令行参数进游戏、跑测试工具或截图。
pub fn main() -> std::process::ExitCode {
    mw_crashdump::run_helper_if_requested();
    mw_save::generation::set_scan_scheduler(storage::schedule_save_checks);
    let result = run();
    // 报错退出也算走完了退出流程；崩溃和卡死走不到这里。
    #[cfg(feature = "lab")]
    lab::exit();
    match result {
        Ok(()) => {
            restart::relaunch();
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            diag::log(Level::Error, "mw_desktop", &e);
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[test]
fn outage_and_collection() {
    smoke::run().unwrap();
}

#[test]
fn voxel_world_smoke() {
    smoke::run().unwrap();
}
