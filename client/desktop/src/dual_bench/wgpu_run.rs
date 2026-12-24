//! `dual_bench` 的默认 `wgpu` 离屏测量实现。

use super::{
    camera_pose, rss_now_kib, BenchCfg, PreparedWorld, RunStats, TIME_OF_DAY, VIEW_FOV_DEG,
};
use crate::voxel_view as view;
use glam::Vec3;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use std::path::Path;
use std::time::Instant;

pub(super) fn run(cfg: &BenchCfg, prep: &PreparedWorld, shot: &Path) -> Result<RunStats, String> {
    let t_init = Instant::now();
    let mut gpu = Renderer::offscreen(cfg.size, cfg.compat)?;
    gpu.keep_offscreen_target();
    gpu.time_of_day = TIME_OF_DAY;
    let renderer_init_ms = t_init.elapsed().as_secs_f64() * 1000.0;

    let t_tiles = Instant::now();
    let made = view::prepare(
        &gpu.voxel_builder(),
        &prep.world.game.tile_blocks(),
        &prep.world.game.tile_names(),
        cfg.tier,
    )?;
    let tiles_count = made.tiles_took;
    let _ = view::install(&mut gpu, made)?;
    view::fit_fog(&mut gpu, cfg.radius_h);
    let tiles_upload_ms = t_tiles.elapsed().as_secs_f64() * 1000.0;
    let _ = tiles_count;

    let t_chunks = Instant::now();
    if let Some((voxels, device)) = gpu.voxels() {
        for mesh in &prep.meshes {
            voxels.upload(device, std::slice::from_ref(mesh));
        }
    }
    let chunks_upload_ms = t_chunks.elapsed().as_secs_f64() * 1000.0;

    let ctx = egui::Context::default();
    crate::storage::fonts(&ctx);
    let draw_once = |gpu: &mut Renderer,
                     i: usize,
                     file: Option<&Path>|
     -> Result<(u64, u64, Option<u64>), String> {
        let input_t0 = Instant::now();
        let (eye, forward) = camera_pose(prep.eye, cfg.motion, i);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(cfg.size[0] as f32, cfg.size[1] as f32),
            )),
            time: Some(i as f64 / 60.0),
            ..Default::default()
        };
        let full = ctx.run_ui(raw, |_| {});
        let frame = Frame {
            eye,
            forward,
            up: Vec3::Y,
            seconds: 0.0,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: VIEW_FOV_DEG,
            far: prep.far,
        };
        let submit_t0 = Instant::now();
        gpu.draw(&frame, &ctx, full, file)?;
        let cpu_submit_us = submit_t0.elapsed().as_micros() as u64;
        let input_to_submit_us = input_t0.elapsed().as_micros() as u64;
        gpu.wait_idle()?;
        let gpu_us = gpu.gpu_ms().map(|ms| (ms * 1000.0) as u64);
        Ok((cpu_submit_us, input_to_submit_us, gpu_us))
    };

    let t_first = Instant::now();
    let _ = draw_once(&mut gpu, 0, None)?;
    let first_frame_ms = t_first.elapsed().as_secs_f64() * 1000.0;

    for i in 0..cfg.warmup {
        let _ = draw_once(&mut gpu, i, None)?;
    }

    let mut cpu_submit_us = Vec::with_capacity(cfg.rounds * cfg.frames);
    let mut input_to_submit_us = Vec::with_capacity(cfg.rounds * cfg.frames);
    let mut gpu_us = Vec::with_capacity(cfg.rounds * cfg.frames);
    let mut rss_peak_kib = rss_now_kib();
    for _ in 0..cfg.rounds {
        for i in 0..cfg.frames {
            let (cpu, itp, g) = draw_once(&mut gpu, i, None)?;
            cpu_submit_us.push(cpu);
            input_to_submit_us.push(itp);
            if let Some(us) = g {
                gpu_us.push(us);
            }
        }
        if let Some(now) = rss_now_kib() {
            rss_peak_kib = Some(rss_peak_kib.map_or(now, |p| p.max(now)));
        }
    }

    let ref_frame_index = cfg.frames / 2;
    let _ = draw_once(&mut gpu, ref_frame_index, Some(shot))?;

    let info = gpu.gpu_report();
    let stats = gpu.voxel_stats();
    let (chunks_drawn, triangles_drawn) = stats
        .map(|s| (s.drawn_chunks, u64::from(s.arena_vertices) / 3))
        .unwrap_or((0, 0));
    Ok(RunStats {
        backend: "wgpu",
        device: info.name.clone(),
        driver: info.driver.clone(),
        driver_info: format!("{} ({})", info.backend, info.driver_info),
        renderer_init_ms,
        tiles_upload_ms,
        chunks_upload_ms,
        first_frame_ms,
        gpu_source: "wgpu_timestamp_query",
        cpu_submit_us,
        input_to_submit_us,
        gpu_us,
        rss_peak_kib,
        metal_allocated_peak_bytes: None,
        chunks_drawn,
        triangles_drawn,
        tiles_count: 0,
        ref_frame_index,
    })
}
