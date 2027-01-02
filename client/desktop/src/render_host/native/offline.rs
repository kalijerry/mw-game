//! 真实临时世界或显式录制的离屏入口，不创建窗口。只有截图或验收请求等待对应的回执。
use super::{Native, RenderHost, WindowDraw};
use crate::render_host::{Feed, SceneSink};
use crate::tool_world::ToolWorld;
use glam::Vec3;
use mw_play::bench::probe::DT;
use mw_scene::scene::Frame;
use std::{
    env,
    ffi::OsString,
    path::Path,
    time::{Duration, Instant},
};

pub(super) fn argument<'a>(args: &'a [OsString], name: &str) -> Result<Option<&'a Path>, String> {
    let Some(at) = args.iter().position(|v| v == name) else {
        return Ok(None);
    };
    Ok(Some(Path::new(
        args.get(at + 1).ok_or_else(|| format!("{name} 需要路径"))?,
    )))
}

pub(crate) fn run(args: &[OsString], day: f32) -> Result<(), String> {
    let path = argument(args, "--snapshot")?;
    let recording = argument(args, "--scene-replay")?;
    let mut host = Native::new(None, [1600, 1000], false, true)?;
    let ctx = egui::Context::default();
    if let Some(input) = recording {
        super::replay::play(&mut host, &ctx, input, path)?;
    } else {
        world(&mut host, &ctx, day, path)?;
    }
    host.wait_frame()?;
    if path.is_some() {
        let start = Instant::now();
        loop {
            if let Some((_, result)) = host.take_shots().pop() {
                result?;
                break;
            }
            if start.elapsed() > Duration::from_secs(15) {
                return Err("未完成离屏截图".into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    let r = &host.reply;
    println!(
        "{}，{}，场景 {}，帧 {}，提交 {}，分块 {:?}，校验异常 {}",
        host.backend_name(),
        host.info.name,
        r.world,
        r.frame,
        r.submitted,
        r.tiles,
        r.failures
    );
    if r.failures != 0 || (r.flags & 8 != 0 && r.tiles != r.groups) {
        return Err("离屏绘制校验未通过".into());
    }
    Ok(())
}

fn world(
    host: &mut Native,
    ctx: &egui::Context,
    day: f32,
    path: Option<&Path>,
) -> Result<(), String> {
    let seed = env::var("MW_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2026);
    let (radius, detail) = env::var("MW_VIEW")
        .ok()
        .and_then(|s| {
            let (a, b) = s.split_once(',')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .unwrap_or((5, 3));
    let cfg = mw_stream::StreamConfig {
        radius_h: radius,
        radius_v: 3,
        lod: mw_stream::rings_for(radius, detail),
        ..Default::default()
    };
    let (models, _) = crate::voxel_pack::models();
    let mut w = match env::var_os("MW_NATIVE_WORLD") {
        Some(dir) => ToolWorld::open_copy(&models, Path::new(&dir), cfg)?,
        None => ToolWorld::create(&models, seed, cfg)?,
    };
    let mut feed = Feed::default();
    let mut moving = crate::moving::Moving::default();
    if env::var("MW_LEAVES").as_deref() != Ok("0") {
        w.game.set_bushy_leaves(crate::voxel_app::BUSHY_CHUNKS);
    }
    w.game.set_ground_cover(crate::voxel_app::cover_from_env());
    host.open_bench(&w.game, mw_graphics::voxel::pack::Tier::Baseline)?;
    host.set_time_of_day(day);
    host.fit_fog(radius);
    let start = Instant::now();
    let mut stable = 0;
    loop {
        if start.elapsed() > Duration::from_secs(100) {
            return Err("等待初始世界超时".into());
        }
        let mut out = w.frame(&mw_player::FrameInput::default(), DT);
        feed.upload(host, &mut w.game, &mut out, |_, _, _| {})?;
        let s = w.game.stats();
        let calm = s.generating + s.meshing + s.lighting == 0 && w.game.player().body.on_ground;
        if calm && host.world.resident() > 0 && !host.world.has_pending_uploads() {
            stable += 1;
        } else {
            stable = 0;
        }
        if stable < 30 {
            host.background()?;
            std::thread::sleep(Duration::from_millis(2));
            continue;
        }
        eprintln!("世界已就绪，{} 个区块", host.world.resident());
        let cubes = crate::factory_cubes::factory_cubes(&mut w.game);
        let frame = Frame {
            eye: out.camera.eye,
            forward: w.game.player().look.direction(),
            up: Vec3::Y,
            seconds: 0.,
            landscape: &[],
            structures: &[],
            moving: &cubes,
            revision: 1,
            fov: 0.,
            far: 0.,
        };
        host.draw_moving(&mut moving, &mut w.game, &out.actors, &frame);
        if let Ok(key) = env::var("MW_HAND") {
            let held = if key == "empty" {
                None
            } else {
                Some(mw_items::ItemStack::new(
                    w.game.items().id(&key).ok_or("找不到手持物")?,
                    1,
                ))
            };
            let view = crate::hand::View {
                outfit: moving.hand_outfit(&w.game),
                held,
                off: None,
                items: w.game.items(),
                eye: frame.eye,
                forward: frame.forward,
                up: frame.up,
                aim: Some((frame.eye, frame.forward)),
                shown: true,
                input: mw_scene::voxel::held::Input {
                    dt: 1.,
                    ..Default::default()
                },
            };
            host.update_hand(&mut crate::hand::Hand::loaded(), &w.game, view);
        }
        feed.draw(
            host,
            &out,
            &frame,
            DT,
            WindowDraw {
                ctx,
                full: Default::default(),
                shot: path,
                targets: None,
            },
        )?;
        return Ok(());
    }
}
