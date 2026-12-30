//! 原生 Metal 后端入口：解析 `--backend` / `MW_BACKEND`，并在 macOS 上提供离屏冒烟、截图与交互预览。

#[cfg(target_os = "macos")]
mod preview;
#[cfg(target_os = "macos")]
mod scene;

mod selection;
pub(crate) use selection::resolve_backend;
use std::ffi::OsString;
#[cfg(target_os = "macos")]
use std::path::Path;

/// 离线对照工具选择的渲染宿主。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RenderBackend {
    Wgpu,
    Metal,
}

/// 校验 `--backend=metal` 暂不支持的离线基准与审计参数。
pub(crate) fn reject_offline_tools(args: &[OsString]) -> Result<(), String> {
    const WGPU_ONLY: &[&str] = &[
        "--gpu-bench",
        "--gpu-light-bench",
        "--gpu-compare",
        "--bench",
        "--frame-bench",
        "--audit",
    ];
    if args
        .iter()
        .any(|v| v.to_str().is_some_and(|s| WGPU_ONLY.contains(&s)))
    {
        return Err("离线基准与审计工具当前仅支持默认的 wgpu 后端（对照基准见 #4303）".into());
    }
    Ok(())
}

/// 在 `--backend=metal` / `MW_BACKEND=metal` 时分派离屏冒烟、截图或交互窗口。
pub(crate) fn dispatch(args: &[OsString], is_smoke: bool, time: f32) -> Result<(), String> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (args, is_smoke, time);
        Err("原生 Metal 后端仅支持 macOS；请使用默认的 wgpu 后端".into())
    }
    #[cfg(target_os = "macos")]
    {
        use mw_telemetry::Level;
        if is_smoke {
            let res = smoke();
            match &res {
                Ok(()) => crate::diag::log(Level::Info, "mw_desktop", "metal smoke ok"),
                Err(e) => crate::diag::log(
                    Level::Error,
                    "mw_desktop",
                    &format!("metal smoke failed: {e}"),
                ),
            }
            return res;
        }
        if let Some(i) = args.iter().position(|v| v == "--snapshot") {
            let path = args
                .get(i + 1)
                .ok_or_else(|| mw_ui::i18n::tr("desk.main.snapshot_path_missing"))?;
            return snapshot(Path::new(path), time);
        }
        preview::run_window(time)
    }
}

#[cfg(target_os = "macos")]
fn preferred_upscale(report: &mw_metal::MetalReport) -> mw_metal::UpscaleMode {
    if report.metalfx_temporal {
        mw_metal::UpscaleMode::MetalFxTemporal
    } else if report.metalfx_spatial {
        mw_metal::UpscaleMode::MetalFxSpatial
    } else {
        mw_metal::UpscaleMode::Off
    }
}

#[cfg(target_os = "macos")]
fn print_report(r: &mw_metal::MetalReport) {
    println!(
        "Metal 设备: {} | 家族: {} ({}) | 统一内存: {} | MetalFX(时域={} 空间={} 插帧={})",
        r.device_name,
        r.metal_family,
        r.apple_gpu_family,
        r.has_unified_memory,
        r.metalfx_temporal,
        r.metalfx_spatial,
        r.metalfx_frame_interpolation,
    );
}

#[cfg(target_os = "macos")]
fn smoke() -> Result<(), String> {
    let size = [640, 360];
    let mut renderer = mw_metal::Renderer::offscreen(size)?;
    let report = renderer.report().clone();
    print_report(&report);
    let mode = preferred_upscale(&report);
    renderer.set_upscale(0.67, mode);
    scene::upload_demo_voxels(&mut renderer);
    let cubes = scene::demo_cubes();
    let ctx = egui::Context::default();
    crate::storage::fonts(&ctx);
    let mut last = mw_metal::FrameStats::default();
    for step in 0..2 {
        let eye = glam::Vec3::new(0.15 * step as f32, 3.2, 10.5);
        let forward = (glam::Vec3::new(0.0, 1.0, 0.0) - eye).normalize();
        let frame = scene::demo_frame(eye, forward, step as f32 * 0.016, &cubes);
        let out = scene::status_hud(&ctx, size, &report, last, mode, 0.67);
        last = renderer.draw(&frame, &ctx, out, None)?;
    }
    renderer.wait_idle();
    println!(
        "Metal 冒烟通过: render={}x{} -> output={}x{} | mode={:?} | upscaled={} | cubes={} chunks={}",
        last.render_size[0],
        last.render_size[1],
        last.output_size[0],
        last.output_size[1],
        last.upscale_mode,
        last.upscaled,
        last.cubes_drawn,
        last.chunks_drawn,
    );
    Ok(())
}

#[cfg(target_os = "macos")]
fn snapshot(path: &Path, time: f32) -> Result<(), String> {
    let size = [1280, 720];
    let mut renderer = mw_metal::Renderer::offscreen(size)?;
    renderer.set_time_of_day(time);
    let report = renderer.report().clone();
    let mode = preferred_upscale(&report);
    renderer.set_upscale(0.67, mode);
    scene::upload_demo_voxels(&mut renderer);
    let cubes = scene::demo_cubes();
    let ctx = egui::Context::default();
    crate::storage::fonts(&ctx);
    let mut last = mw_metal::FrameStats::default();
    for step in 0..4 {
        let angle = (step as f32) * 0.03;
        let eye = glam::Vec3::new(angle.sin() * 11.0, 4.2, angle.cos() * 11.0);
        let forward = (glam::Vec3::new(0.0, 1.2, 0.0) - eye).normalize();
        let frame = scene::demo_frame(eye, forward, step as f32 * 0.016, &cubes);
        let out = scene::status_hud(&ctx, size, &report, last, mode, 0.67);
        let target = (step == 3).then_some(path);
        last = renderer.draw(&frame, &ctx, out, target)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    #[test]
    fn metal_rejects_wgpu_only_offline_tools() {
        for flag in [
            "--gpu-bench",
            "--gpu-compare",
            "--bench",
            "--frame-bench",
            "--audit",
        ] {
            assert!(
                reject_offline_tools(&os(&["--backend=metal", flag])).is_err(),
                "{flag} should be rejected under metal"
            );
        }
        assert!(reject_offline_tools(&os(&[
            "--backend=metal",
            "--playtest",
            "--playtest-profile=authentic"
        ]))
        .is_ok());
        assert!(reject_offline_tools(&os(&["--backend=metal", "--smoke"])).is_ok());
        assert!(reject_offline_tools(&os(&["--backend=metal", "--snapshot", "out.png"])).is_ok());
    }
}
