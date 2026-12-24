//! `dual_bench` 世界准备、状态回退探针与 JSON 报告构造。

use super::{BenchCfg, PreparedWorld, RunStats, SEED};
use crate::tool_world::ToolWorld;
use glam::Vec3;
use mw_play::bench::{
    probe::{playable_ready, verify_controls},
    stats::{summarize_us, us_to_ms},
};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

pub(super) fn prepare_world(cfg: &BenchCfg) -> Result<PreparedWorld, String> {
    let t0 = Instant::now();
    let scfg = StreamConfig {
        radius_h: cfg.radius_h,
        radius_v: 3,
        lod: mw_stream::rings_for(cfg.radius_h, 4),
        threads: 2,
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut world = match &cfg.world_dir {
        Some(dir) => ToolWorld::open_copy(&models, dir, scfg)?,
        None => ToolWorld::create(&models, SEED, scfg)?,
    };
    world.command("/time set 12")?;
    world.command("/time stop")?;
    {
        let player = world.game.player_mut();
        let at = player.body.pos.as_vec3() + Vec3::new(0.0, 2.0, 0.0);
        player.teleport(at);
    }
    let deadline = Instant::now() + Duration::from_secs(180);
    let mut last_log = Instant::now();
    let (mut calm, mut loaded) = (0usize, 0usize);
    let mut meshes = BTreeMap::new();
    let mut last_out = None;
    while calm < 40 {
        if Instant::now() > deadline {
            return Err(format!(
                "dual-bench 等待区块加载超时（loaded={loaded} meshes={} idle={} calm={calm}）",
                meshes.len(),
                world.game.stream_is_idle()
            ));
        }
        let out = world.frame(&FrameInput::default(), 0.0);
        for key in &out.removed {
            meshes.remove(&key.map(i64::from));
        }
        meshes.extend(out.meshes.iter().map(|m| (m.key, m.clone())));
        let now = world.game.loaded_chunks().len();
        let arriving = std::mem::replace(&mut loaded, now) != now;
        let idle = world.game.stream_is_idle();
        calm = if idle && !arriving { calm + 1 } else { 0 };
        if last_log.elapsed() >= Duration::from_secs(10) {
            eprintln!(
                "[dual-bench] settling: elapsed={:.1}s loaded={loaded} meshes={} idle={idle} calm={calm}",
                t0.elapsed().as_secs_f32(),
                meshes.len()
            );
            last_log = Instant::now();
        }
        last_out = Some(out);
        std::thread::sleep(Duration::from_millis(2));
    }
    let out = last_out.ok_or_else(|| "dual-bench 未产生初始帧".to_string())?;
    let eye = out.camera.eye;
    let target = out.target.map(|h| {
        let cell = h.cell.to_array();
        let normal = h.normal.to_array();
        json!({ "cell": cell, "normal": normal, "distance": h.distance })
    });
    let before_pos = world.game.player().body.pos;
    let before_look = (world.game.player().look.yaw, world.game.player().look.pitch);
    let ctrl_check = probe_controls(cfg, &models);
    let probe = json!({
        "seed": SEED,
        "loaded_chunks": loaded,
        "mesh_count": meshes.len(),
        "player_pos": [before_pos.x, before_pos.y, before_pos.z],
        "player_look": [before_look.0, before_look.1],
        "eye": [eye.x, eye.y, eye.z],
        "target": target,
        "controls": ctrl_check,
    });
    let far = (cfg.radius_h as f32 * 16.0 * 1.5).max(220.0);
    Ok(PreparedWorld {
        world,
        meshes: meshes.into_values().collect(),
        eye,
        far,
        world_init_ms: t0.elapsed().as_secs_f64() * 1000.0,
        probe,
    })
}

fn probe_controls(cfg: &BenchCfg, models: &mw_scene::voxel::models::Models) -> Value {
    let scfg = StreamConfig {
        radius_h: cfg.radius_h.min(6),
        radius_v: 3,
        lod: mw_stream::rings_for(cfg.radius_h.min(6), 4),
        threads: 2,
        ..StreamConfig::default()
    };
    let opened = match cfg.world_dir.as_deref() {
        Some(world_dir) => ToolWorld::open_copy(models, world_dir, scfg),
        None => ToolWorld::create(models, SEED, scfg),
    };
    match opened {
        Ok(mut pw) => {
            let deadline = Instant::now() + Duration::from_secs(30);
            while !playable_ready(&pw.game) && Instant::now() < deadline {
                let _ = pw.frame(&FrameInput::default(), 0.0);
                std::thread::sleep(Duration::from_millis(2));
            }
            let before = pw.game.player().body.pos;
            verify_controls(&mut pw.game)
                .map(|(moved, start, end)| {
                    json!({
                        "ok": true,
                        "source": if cfg.world_dir.is_some() { "saved_world_copy" } else { "seeded_world" },
                        "before": [before.x, before.y, before.z],
                        "moved": moved,
                        "start": [start.x, start.y, start.z],
                        "end": [end.x, end.y, end.z],
                    })
                })
                .unwrap_or_else(|e| json!({ "ok": false, "err": e }))
        }
        Err(e) => json!({ "ok": false, "err": e }),
    }
}

pub(super) fn build_report(
    cfg: &BenchCfg,
    prep: &PreparedWorld,
    stats: &RunStats,
    shot: &Path,
) -> Value {
    let cpu = summarize_us(&stats.cpu_submit_us);
    let itp = summarize_us(&stats.input_to_submit_us);
    let gpu = summarize_us(&stats.gpu_us);
    json!({
        "backend": stats.backend,
        "device": stats.device,
        "driver": stats.driver,
        "driver_info": stats.driver_info,
        "resolution": cfg.size,
        "radius_h": cfg.radius_h,
        "tier": format!("{:?}", cfg.tier),
        "motion": format!("{:?}", cfg.motion),
        "warmup": cfg.warmup,
        "frames_per_round": cfg.frames,
        "rounds": cfg.rounds,
        "ref_frame_index": stats.ref_frame_index,
        "screenshot": shot.display().to_string(),
        "cold_start_ms": {
            "world_init": prep.world_init_ms,
            "renderer_init": stats.renderer_init_ms,
            "tiles_upload": stats.tiles_upload_ms,
            "chunks_upload": stats.chunks_upload_ms,
            "first_frame": stats.first_frame_ms,
        },
        "steady_state_ms": {
            "gpu_source": stats.gpu_source,
            "cpu_submit": {
                "count": cpu.count,
                "p50": us_to_ms(cpu.p50_us),
                "p95": us_to_ms(cpu.p95_us),
                "p99": us_to_ms(cpu.p99_us),
            },
            "input_to_submit": {
                "count": itp.count,
                "p50": us_to_ms(itp.p50_us),
                "p95": us_to_ms(itp.p95_us),
                "p99": us_to_ms(itp.p99_us),
            },
            "gpu": {
                "count": gpu.count,
                "p50": us_to_ms(gpu.p50_us),
                "p95": us_to_ms(gpu.p95_us),
                "p99": us_to_ms(gpu.p99_us),
            },
        },
        "memory": {
            "rss_peak_kib": stats.rss_peak_kib,
            "metal_allocated_peak_bytes": stats.metal_allocated_peak_bytes,
        },
        "scene": {
            "chunks_uploaded": prep.meshes.len(),
            "chunks_drawn": stats.chunks_drawn,
            "triangles_drawn": stats.triangles_drawn,
            "tiles_count": stats.tiles_count,
        },
        "probe": prep.probe,
    })
}
