//! 真实临时世界或显式录制的离屏入口，不创建窗口。只有截图或验收请求等待对应的回执。
mod clip;

use super::{Native, RenderHost, WindowDraw};
use crate::render_host::{Feed, SceneSink};
use crate::tool_world::ToolWorld;
use glam::{DVec3, Vec3};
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
    let size = match env::var("MW_NATIVE_SIZE").or_else(|_| env::var("MW_SIZE")) {
        Ok(raw) => raw
            .split_once('x')
            .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
            .filter(|s| s.iter().all(|v| (1..=16384).contains(v)))
            .ok_or("MW_NATIVE_SIZE 需要 1..16384 的宽x高")?,
        Err(_) => [1600, 1000],
    };
    let mut host = Native::new(None, size, false, true)?;
    let ctx = egui::Context::default();
    if let Some(input) = recording {
        super::replay::play(&mut host, &ctx, input, path)?;
    } else {
        world(&mut host, &ctx, day, path)?;
    }
    host.wait_frame()?;
    if path.is_some() {
        wait_shot(&mut host)?;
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

fn wait_shot(host: &mut Native) -> Result<(), String> {
    let start = Instant::now();
    loop {
        if let Some((_, result)) = host.take_shots().pop() {
            return result;
        }
        if start.elapsed() > Duration::from_secs(30) {
            return Err("未完成离屏截图".into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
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
    let location = env::var_os("MW_VISTA").map(std::path::PathBuf::from);
    let vista = if let Some(dir) = &location {
        let slug = dir.file_name().unwrap_or_default().to_string_lossy();
        Some(
            mw_play::Vista::ALL
                .into_iter()
                .find(|v| v.slug() == slug)
                .ok_or("找不到该景观的固定机位")?
                .view(),
        )
    } else {
        None
    };
    host.fixed_sky = vista.map(|v| mw_scene::voxel::mood::Mood {
        dust: v.mood[0],
        heaps: v.mood[1],
        veils: v.mood[2],
        moon: v.moon,
    });
    let (radius, detail) = env::var("MW_VIEW")
        .ok()
        .and_then(|s| {
            let (a, b) = s.split_once(',')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .unwrap_or_else(|| vista.map_or((5, 3), |v| (v.chunks.0, 6)));
    let cfg = mw_stream::StreamConfig {
        radius_h: radius,
        radius_v: vista.map_or(3, |v| v.chunks.1),
        lod: mw_stream::rings_for(radius, detail),
        ..Default::default()
    };
    let (models, _) = crate::voxel_pack::models();
    let mut w = match location.or_else(|| env::var_os("MW_NATIVE_WORLD").map(Into::into)) {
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
    let hour = env::var("MW_HOURS")
        .ok()
        .and_then(|v| v.parse::<f32>().ok());
    let clock = vista.filter(|_| env::var_os("MW_TIME").is_none());
    host.set_time_of_day(hour.map_or_else(|| clock.map_or(day, |v| v.hours / 24.), |h| h / 24.));
    host.fit_fog(radius);
    let start = Instant::now();
    let mut stable = 0;
    loop {
        if start.elapsed() > Duration::from_secs(if vista.is_some() { 900 } else { 100 }) {
            return Err("等待初始世界超时".into());
        }
        let mut out = w.frame(&mw_player::FrameInput::default(), DT);
        feed.upload(host, &mut w.game, &mut out, |_, _, _| {})?;
        let s = w.game.stats();
        let calm = s.generating + s.meshing + s.lighting == 0
            && (vista.is_some() || w.game.player().body.on_ground);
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
        let value = |name| {
            env::var(name)
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(0.)
        };
        let mut look = w.game.player().look;
        if let Some(v) = vista {
            look.yaw = v.yaw.to_radians();
            look.pitch = v.pitch.to_radians();
        }
        if env::var_os("MW_NATIVE_YAW").is_some() {
            look.yaw = value("MW_NATIVE_YAW").to_radians();
        }
        if env::var_os("MW_NATIVE_PITCH").is_some() {
            look.pitch = value("MW_NATIVE_PITCH").to_radians().clamp(-1.56, 1.56);
        }
        let eye = vista.map_or(out.camera.eye, |v| Vec3::from(v.eye).as_dvec3());
        let mut frame = Frame {
            eye: eye + DVec3::Y * f64::from(value("MW_LIFT")),
            forward: look.direction(),
            up: Vec3::Y,
            seconds: if env::var_os("MW_SECONDS").is_some() {
                value("MW_SECONDS")
            } else {
                vista.map_or(0., |v| v.clouds as f32)
            },
            landscape: &[],
            structures: &[],
            moving: &cubes,
            revision: 1,
            fov: value("MW_FOV"),
            far: vista.map_or(0., |_| radius as f32 * 24.),
        };
        frame.eye = super::camera::vector("MW_NATIVE_EYE", frame.eye)?;
        host.set_submerged(crate::voxel_view::Immersion::at(&w.game, frame.eye));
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
        // 只重绘同一份场景，预热历史和计时都不推进模拟或改变存档。
        let dynamic = host.draws.dynamic.clone();
        let marks = host.draws.marks.clone();
        let weather =
            super::camera::fixed_weather(vista.map(|v| if v.dry { "wet" } else { v.weather }));
        // 可选的固定时步镜头只推进视觉时间。导出连续帧时限制为一个在途的编码任务。
        let from = host.time_of_day();
        let shot = clip::Clip::read(from)?;
        let (dt, warmup, steps) = (shot.dt, shot.warmup, shot.steps);
        let start_eye = frame.eye;
        let pitch = look.pitch;
        let yaw = look.yaw;
        let seconds = frame.seconds;
        for i in 0..warmup + steps {
            let k = i.saturating_sub(warmup);
            let t = k as f32 / (steps - 1).max(1) as f32;
            host.set_time_of_day(from + (shot.until - from) * t);
            frame.seconds = seconds + k as f32 * dt;
            look.yaw = yaw + shot.turn * t;
            look.pitch = (pitch + shot.tilt * t).clamp(-1.56, 1.56);
            if shot.travel != DVec3::ZERO && k > 0 {
                frame.eye = start_eye + shot.travel * f64::from(t);
                host.set_submerged(crate::voxel_view::Immersion::at(&w.game, frame.eye));
            }
            frame.forward = look.direction();
            let file = shot
                .series
                .as_ref()
                .filter(|_| i >= warmup && k + 1 < steps)
                .map(|p| p.join(format!("{k:05}.png")));
            if i > 0 {
                host.draws.dynamic.clone_from(&dynamic);
                host.draws.marks.clone_from(&marks);
            }
            feed.weather = weather;
            feed.draw(
                host,
                &out,
                &frame,
                dt,
                WindowDraw {
                    ctx,
                    full: Default::default(),
                    shot: file
                        .as_deref()
                        .or(path.filter(|_| k + 1 == steps && i >= warmup)),
                    targets: None,
                },
            )?;
            if file.is_some() {
                wait_shot(host)?;
            }
        }
        return Ok(());
    }
}
