//! `MW_FAR=160,600,1500` 配 `MW_FORGE`：熔星炉搭好以后，玩家走到离炉心这么远的地方各拍一张，
//! 并打出每帧花的处理器时间和画出的三角形数。视距换成游戏的缺省值，远处的真方块会卸载。

use super::ring::Reel;
use crate::tool_world::ToolWorld;
use glam::Vec3;
use mw_graphics::Renderer;
use mw_player::FrameInput;
use std::time::{Duration, Instant};

/// 视距和细节距离，区块。
const VIEW: (i32, i32) = (12, 7);
/// 等区块最多多少帧，连续多少帧没活儿才算加载完。
const PATIENCE: (u32, u32) = (30_000, 200);
/// 量多少帧。
const TIMED: u32 = 300;
/// 到了新地方先让世界走这么多帧。
const FED: u32 = 600;
/// 镜头比炉心低多少，格。
const LOW: f32 = 40.;

pub fn run(
    world: &mut ToolWorld,
    gpu: &mut Renderer,
    reel: &mut Reel,
    core: Vec3,
    far: &str,
) -> Result<(), String> {
    world.game.set_view_distance(VIEW.0, VIEW.1);
    super::view::fit_fog(gpu, VIEW.0);
    world.command("/gamemode creative")?;
    for word in far.split(',') {
        let away: f32 = word.trim().parse().map_err(|_| "MW_FAR 要是数字")?;
        let eye = core + Vec3::new(0.45, 0., 0.89) * away - Vec3::Y * LOW;
        let feet = eye - Vec3::Y * 1.6;
        world.travel(feet)?;
        let body = &mut world.game.player_mut().body;
        (body.can_fly, body.flying) = (true, true);
        world.game.player_mut().teleport(feet);
        settle(world, gpu, reel)?;
        crate::far_view::ready(gpu, &world.game);
        let timed = Instant::now();
        let mut upload = Duration::ZERO;
        for _ in 0..TIMED {
            let mut out = world.frame(&FrameInput::default(), 1. / 60.);
            let start = Instant::now();
            super::view::upload(gpu, &mut world.game, &mut out);
            upload += start.elapsed();
        }
        let whole = timed.elapsed() / TIMED;
        let look = [eye, (core - Vec3::Y * 10. - eye).normalize(), Vec3::Y];
        reel.shoot(&mut world.game, gpu, look, &[])?;
        let (stats, prepare) = gpu.voxels().map_or_else(Default::default, |(v, _)| {
            (v.voxel_stats(), v.prepare_times().iter().sum::<Duration>())
        });
        eprintln!(
            "离炉心 {away} 格：每帧交网格 {:.3} 毫秒，选区块 {:.3} 毫秒，整帧推进 {:.2} 毫秒，{stats:?}",
            upload.as_secs_f64() * 1e3 / f64::from(TIMED),
            prepare.as_secs_f64() * 1e3,
            whole.as_secs_f64() * 1e3,
        );
    }
    Ok(())
}

/// 先让世界走一阵（大环和整机的远景要服务端走拍才下发），再停住等画面这边算完。
/// 世界一直走的话光照总有零星的活儿，等不到闲下来。
fn settle(world: &mut ToolWorld, gpu: &mut Renderer, reel: &mut Reel) -> Result<(), String> {
    for _ in 0..FED {
        let mut out = world.live_frame(&FrameInput::default(), 1. / 60.)?;
        reel.tick();
        super::view::upload(gpu, &mut world.game, &mut out);
    }
    let mut calm = 0;
    for _ in 0..PATIENCE.0 {
        let mut out = world.frame(&FrameInput::default(), 1. / 60.);
        reel.tick();
        let news = super::view::upload(gpu, &mut world.game, &mut out);
        let s = world.game.stats();
        let busy = news || s.generating + s.meshing + s.lighting > 0;
        calm = if busy { 0 } else { calm + 1 };
        if calm >= PATIENCE.1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}
