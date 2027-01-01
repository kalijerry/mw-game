//! 显式运行的自建世界走查。实际流式网格由游戏产生，窗口由记录宿主替代。
use super::*;
use crate::tool_world::ToolWorld;
use glam::{Vec2, Vec3};
use mw_play::bench::probe::{playable_ready, verify_controls_with, DT};
use mw_player::FrameInput;
use mw_scene::delivery::tape::{replay, Entry};
use std::{
    fs::File,
    io::BufReader,
    time::{Duration, Instant},
};

#[test]
#[ignore = "需要本地自建世界和新的 MW_SCENE_CAPTURE 路径"]
fn record_game_scene() -> Result<(), String> {
    let path = std::env::var_os("MW_SCENE_CAPTURE")
        .map(PathBuf::from)
        .ok_or("未指定采集路径")?;
    assert!(!path.exists());
    let (models, _) = crate::voxel_pack::models();
    let cfg = mw_stream::StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 3,
        lod: vec![],
        ..Default::default()
    };
    let mut world = ToolWorld::create(&models, 2026, cfg)?;
    let mut host = StubHost {
        size: [1280, 720],
        ..Default::default()
    };
    host.open_bench(&world.game, Tier::Baseline)?;
    let mut feed = Feed::default();
    let ctx = egui::Context::default();
    let start = Instant::now();
    let mut frames = 0;
    let mut edits = None;
    let mut changed = false;
    loop {
        if start.elapsed() > Duration::from_secs(90) {
            return Err("等待自建场景超时".into());
        }
        let input = FrameInput {
            mouse_delta: if edits.is_some() {
                Vec2::new(4., 0.)
            } else {
                Vec2::ZERO
            },
            ..Default::default()
        };
        let mut out = world.frame(&input, DT);
        if edits.is_some() && (!out.removed.is_empty() || !out.meshes.is_empty()) {
            changed = true;
        }
        feed.upload(&mut host, &mut world.game, &mut out, |_, _, _| {})?;
        frames += 1;
        let frame = Frame {
            eye: out.camera.eye,
            forward: world.game.player().look.direction(),
            up: Vec3::Y,
            seconds: frames as f32 * DT,
            landscape: &[],
            structures: &[],
            moving: &[],
            revision: 1,
            fov: 75.,
            far: 220.,
        };
        let env = &out.environment;
        host.set_time_of_day((env.phase_ms as f64 / env.day_length_ms.max(1) as f64) as f32);
        let receipt = feed.draw(
            &mut host,
            &out,
            &frame,
            DT,
            WindowDraw {
                ctx: &ctx,
                full: egui::FullOutput::default(),
                shot: None,
                targets: None,
            },
        )?;
        assert_eq!(receipt.frame, frames);
        if let Some(at) = edits {
            if changed && frames > at + 3 && world.game.stream_is_idle() {
                break;
            }
        } else if playable_ready(&world.game) && world.game.stream_is_idle() && host.uploaded > 0 {
            edits = Some(frames);
            feed.skip();
            host.reject_once = true;
            let (moved, broken, placed) = verify_controls_with(&mut world.game, &mut |g, out| {
                changed |= !out.meshes.is_empty() || !out.removed.is_empty();
                feed.upload(&mut host, g, out, |_, _, _| {})
            })?;
            eprintln!("移动 {moved:.3}，拆除 {broken:?}，放置 {placed:?}");
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(host.resets, 2);
    assert_eq!(host.draws as u64, frames);
    drop(feed);
    let mut seen = 0;
    let mut layers = 0;
    let input = BufReader::new(File::open(&path).map_err(|e| e.to_string())?);
    let replayed = replay(input, |e| match e {
        Entry::Frame(_) => seen += 1,
        Entry::Materials(_, t) => layers = t.layers.len(),
        _ => {}
    })
    .map_err(|e| e.to_string())?;
    let sample = replayed.snapshot();
    assert_eq!(frames, seen);
    assert!(layers > 0 && !sample.versions.is_empty());
    eprintln!(
        "画面 {frames}，材质 {layers}，驻留网格 {}，提交 {}",
        sample.versions.len(),
        sample.stamp.sequence
    );
    Ok(())
}
