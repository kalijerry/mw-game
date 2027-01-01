//! `dual_bench` 的 macOS 原生 `Metal` 离屏测量实现。

use super::{
    camera_pose, rss_now_kib, BenchCfg, PreparedWorld, RunStats, TIME_OF_DAY, VIEW_FOV_DEG,
};
use glam::Vec3;
use mw_metal::{FogConfig, Renderer, Tier as MetalTier, TileSet};
use mw_scene::scene::Frame;
use std::path::Path;
use std::time::Instant;

fn map_tier(tier: mw_graphics::voxel::pack::Tier) -> MetalTier {
    match tier {
        mw_graphics::voxel::pack::Tier::Baseline => MetalTier::Baseline,
        mw_graphics::voxel::pack::Tier::Low => MetalTier::Low,
        mw_graphics::voxel::pack::Tier::Medium => MetalTier::Medium,
        mw_graphics::voxel::pack::Tier::High => MetalTier::High,
        mw_graphics::voxel::pack::Tier::Top => MetalTier::Top,
        mw_graphics::voxel::pack::Tier::Cinema => MetalTier::Cinema,
    }
}

pub(super) fn run(cfg: &BenchCfg, prep: &PreparedWorld, shot: &Path) -> Result<RunStats, String> {
    let t_init = Instant::now();
    let mut renderer = Renderer::offscreen(cfg.size)?;
    renderer.set_time_of_day(TIME_OF_DAY);
    renderer.set_tier(map_tier(cfg.tier))?;
    renderer.set_measure_gpu(true);
    let reach = cfg.radius_h.max(1) as f32 * 16.0;
    renderer.set_fog(FogConfig {
        start: reach * 0.55,
        end: reach * 0.9,
        enabled: true,
    });
    let renderer_init_ms = t_init.elapsed().as_secs_f64() * 1000.0;

    let t_tiles = Instant::now();
    let size = crate::voxel_pack::chosen_size();
    let (set, _log) = crate::voxel_pack::tiles_at(
        size,
        &prep.world.game.tile_blocks(),
        &prep.world.game.tile_names(),
    );
    let tiles_count = set.layers.len();
    // 这个后端没有图集，手画机器的整张贴图按缺失贴图传。
    let plain = (set.size * set.size * 4) as usize;
    let missing = set.layers.first().cloned().unwrap_or_default();
    let layers = set.layers.into_iter();
    let layers = layers.map(|l| if l.len() == plain { l } else { missing.clone() });
    renderer.set_tiles(&TileSet::new(set.size, layers.collect()))?;
    let tiles_upload_ms = t_tiles.elapsed().as_secs_f64() * 1000.0;

    let t_chunks = Instant::now();
    for mesh in &prep.meshes {
        renderer.upload_chunk_mesh(mesh);
    }
    let chunks_upload_ms = t_chunks.elapsed().as_secs_f64() * 1000.0;

    let ctx = egui::Context::default();
    crate::storage::fonts(&ctx);
    let draw_once = |r: &mut Renderer,
                     i: usize,
                     file: Option<&Path>|
     -> Result<(u64, u64, Option<u64>, mw_metal::FrameStats), String> {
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
        let stats = r.draw(&frame, &ctx, full, file)?;
        let total_us = submit_t0.elapsed().as_micros() as u64;
        let gpu_us = stats.gpu_ms.map(|ms| (ms * 1000.0) as u64);
        // `measure_gpu` 打开时 `draw` 内部含 `waitUntilCompleted`；用总耗时减 GPU 耗时估算 CPU 提交开销。
        let cpu_submit_us = total_us.saturating_sub(gpu_us.unwrap_or(0));
        let input_to_submit_us = input_t0.elapsed().as_micros().min(u64::MAX as u128) as u64;
        let input_to_submit_us = input_to_submit_us.saturating_sub(gpu_us.unwrap_or(0));
        Ok((cpu_submit_us, input_to_submit_us, gpu_us, stats))
    };

    let t_first = Instant::now();
    let _ = draw_once(&mut renderer, 0, None)?;
    let first_frame_ms = t_first.elapsed().as_secs_f64() * 1000.0;

    for i in 0..cfg.warmup {
        let _ = draw_once(&mut renderer, i, None)?;
    }

    let mut cpu_submit_us = Vec::with_capacity(cfg.rounds * cfg.frames);
    let mut input_to_submit_us = Vec::with_capacity(cfg.rounds * cfg.frames);
    let mut gpu_us = Vec::with_capacity(cfg.rounds * cfg.frames);
    let mut rss_peak_kib = rss_now_kib();
    let mut alloc_peak = renderer.allocated_bytes();
    let mut last_stats = mw_metal::FrameStats::default();
    for _ in 0..cfg.rounds {
        for i in 0..cfg.frames {
            let (cpu, itp, g, st) = draw_once(&mut renderer, i, None)?;
            cpu_submit_us.push(cpu);
            input_to_submit_us.push(itp);
            if let Some(us) = g {
                gpu_us.push(us);
            }
            if let Some(bytes) = renderer.allocated_bytes() {
                alloc_peak = Some(alloc_peak.map_or(bytes, |p| p.max(bytes)));
            }
            last_stats = st;
        }
        if let Some(now) = rss_now_kib() {
            rss_peak_kib = Some(rss_peak_kib.map_or(now, |p| p.max(now)));
        }
    }

    let ref_frame_index = cfg.frames / 2;
    let _ = draw_once(&mut renderer, ref_frame_index, Some(shot))?;

    let rep = renderer.report();
    Ok(RunStats {
        backend: "metal",
        device: rep.device_name.clone(),
        driver: rep.metal_family.clone(),
        driver_info: format!(
            "{} (unified={})",
            rep.apple_gpu_family, rep.has_unified_memory
        ),
        renderer_init_ms,
        tiles_upload_ms,
        chunks_upload_ms,
        first_frame_ms,
        gpu_source: "metal_cmd_gpu_timestamps",
        cpu_submit_us,
        input_to_submit_us,
        gpu_us,
        rss_peak_kib,
        metal_allocated_peak_bytes: alloc_peak,
        chunks_drawn: last_stats.world_chunks_drawn as usize,
        triangles_drawn: u64::from(last_stats.voxel_triangles),
        tiles_count,
        ref_frame_index,
    })
}
