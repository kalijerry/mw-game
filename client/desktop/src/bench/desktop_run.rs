//! 桌面端单局基准执行循环（GPU 上传、视锥剔除核对、GpuTimer 与输入到呈现延迟）。

use super::desktop::{DesktopExtra, RunCtx};
use crate::tool_world::ToolWorld;
use glam::{Mat4, Vec3};
use mw_play::bench::{
    cache::{copy_dir_recursive, drop_dir_cache, warm_dir_cache, TempDir},
    probe::{all_targets_ready, is_clipping, playable_ready, verify_controls_with, DT},
    stats::peak_rss_kib,
    EnterSample, RunFailure,
};
use mw_player::FrameInput;
use mw_scene::{scene::Frame, voxel::Frustum};
use mw_world::Coord;
use std::collections::HashSet;
use std::time::Instant;

pub(super) fn run_batch(
    ctx: &mut RunCtx<'_>,
    extra: &mut DesktopExtra,
) -> (Vec<EnterSample>, Vec<RunFailure>) {
    let mut ok = Vec::with_capacity(ctx.cfg.runs);
    let mut fail = Vec::new();
    for i in 0..ctx.cfg.runs {
        match run_one(ctx, extra) {
            Ok(s) => ok.push(s),
            Err(reason) => fail.push(RunFailure {
                run_index: i + 1,
                reason,
            }),
        }
    }
    (ok, fail)
}

fn run_one(rc: &mut RunCtx<'_>, extra: &mut DesktopExtra) -> Result<EnterSample, String> {
    let run_dir = TempDir::create("mw-desk-bench")?;
    let cache_method = match rc.master {
        None => "empty_dir".to_string(),
        Some((src, _, _)) => {
            copy_dir_recursive(src, run_dir.path())?;
            if rc.cold {
                drop_dir_cache(run_dir.path())?
            } else {
                let (files, bytes) = warm_dir_cache(run_dir.path())?;
                format!("warm_page_cache ({files} {bytes} files/bytes)")
            }
        }
    };
    let t0 = Instant::now();
    // 新世界的用时含建世界；重开的用时含开服、读档和收区块。
    let mut world = match rc.master {
        None => ToolWorld::create(rc.models, rc.cfg.seed, rc.scfg.clone())?,
        Some(_) => ToolWorld::open_in(rc.models, run_dir.path(), rc.scfg.clone())?,
    };
    let mut feed = crate::render_host::Feed::default();
    rc.shell.gpu.open_bench(&world.game, rc.tier)?;
    rc.shell.gpu.fit_fog(rc.cfg.radius_h);
    let egui_ctx = rc.shell.gui.egui_ctx().clone();
    let far = (rc.cfg.radius_h as f32 * 16.0 * 1.5).max(220.0);
    let [width, height] = rc.shell.gpu.render_size().0;
    let aspect = width as f32 / height.max(1) as f32;
    let fovy = mw_scene::scene::fovy(0., aspect);
    let mut non_empty_keys: HashSet<[Coord; 3]> = HashSet::new();
    let (mut playable_collision_us, mut playable_us) = (None, None);
    let (mut targets, mut edit_persisted) = (Vec::new(), None);
    loop {
        if t0.elapsed() >= rc.timeout {
            return Err("桌面基准单次超时".to_string());
        }
        let step_t0 = Instant::now();
        let mut out = world.frame(&FrameInput::default(), DT);
        track(&mut non_empty_keys, &out);
        feed.upload(
            rc.shell.gpu.as_mut(),
            &mut world.game,
            &mut out,
            |_, _, _| {},
        )?;
        let env = &out.environment;
        rc.shell
            .gpu
            .set_time_of_day((env.phase_ms as f64 / env.day_length_ms.max(1) as f64) as f32);
        rc.shell.gpu.bench_sky(env);
        let mut raw = rc.shell.gui.take_egui_input(&rc.shell.window);
        rc.shell.gpu.map_pointer(&mut raw);
        let full = egui_ctx.run_ui(raw, |_| {});
        let forward = world.game.player().look.direction();
        let frame = Frame {
            eye: out.camera.eye,
            forward,
            up: Vec3::Y,
            seconds: t0.elapsed().as_secs_f32(),
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.0,
            far,
        };
        let vp = Mat4::perspective_rh(fovy, aspect, 0.035, far)
            * Mat4::look_to_rh(out.camera.eye.as_vec3(), forward, Vec3::Y);
        let frustum = Frustum::from_view_proj(vp);
        let keys: Vec<_> = non_empty_keys.iter().copied().collect();
        let receipt = feed.draw(
            rc.shell.gpu.as_mut(),
            &out,
            &frame,
            DT,
            crate::render_host::WindowDraw {
                ctx: &egui_ctx,
                full,
                shot: None,
                targets: Some((&keys, &frustum)),
            },
        )?;
        extra
            .input_to_present_us
            .push(step_t0.elapsed().as_micros() as u64);
        if let Some(ms) = rc.shell.gpu.gpu_ms() {
            extra.gpu_ms_samples_us.push((ms * 1000.0) as u64);
        }
        if is_clipping(&world.game) {
            extra.clip_events += 1;
        }
        let coverage = receipt.coverage.ok_or("当前后端未提供区块可见性回执")?;
        let (uploaded_ok, drawn_ok, uploaded_count) = (
            coverage.all_uploaded,
            coverage.all_drawn_or_culled,
            coverage.resident,
        );
        extra.uploaded_peak = extra.uploaded_peak.max(uploaded_count);
        if playable_collision_us.is_none() && playable_ready(&world.game) && uploaded_ok {
            playable_collision_us = Some(t0.elapsed().as_micros() as u64);
            targets = world.game.target_chunks();
            if let Some((_, pos, expected)) = rc.master {
                edit_persisted = Some(world.game.block(pos) == Some(expected));
            }
            feed.skip();
            verify_controls_with(&mut world.game, &mut |g, out| {
                track(&mut non_empty_keys, out);
                feed.upload(rc.shell.gpu.as_mut(), g, out, |_, _, _| {})
            })?;
            playable_us = Some(t0.elapsed().as_micros() as u64);
            // 操作探针又推进并上传了若干批。必须用随后一次绘制的回执判定就绪。
            continue;
        }
        if playable_us.is_some() {
            let (ok, loaded, meshed) = all_targets_ready(&world.game, &targets);
            if ok && world.game.stream_is_idle() && uploaded_ok && drawn_ok {
                return Ok(EnterSample {
                    playable_collision_us: playable_collision_us.unwrap_or(0),
                    playable_us: playable_us.unwrap_or(0),
                    view_ready_us: t0.elapsed().as_micros() as u64,
                    target_chunks: targets.len(),
                    loaded_chunks: loaded,
                    meshed_chunks: meshed,
                    queue_peaks: world.game.stream_timings().queue_peaks,
                    peak_rss_kib: peak_rss_kib(),
                    cache_method,
                    edit_persisted,
                });
            }
        }
    }
}

fn track(non_empty_keys: &mut HashSet<[Coord; 3]>, out: &mw_play::FrameOutput) {
    for key in &out.removed {
        non_empty_keys.remove(key);
    }
    for m in &out.meshes {
        if !m.opaque.is_empty() || !m.translucent.is_empty() {
            non_empty_keys.insert(m.key);
        } else {
            non_empty_keys.remove(&m.key);
        }
    }
}
