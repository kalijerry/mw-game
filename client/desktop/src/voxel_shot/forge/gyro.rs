//! 三轴天仪：全貌、从平台仰视、贴近看三道环，再绕着它按秒连拍，可以合成录像。

use super::stage::{Site, Stage};
use super::FPS;
use glam::{Quat, Vec3};
use mw_graphics::voxel::pack::Tier;
use mw_player::FrameInput;
use mw_scene::voxel::energy;
use std::path::Path;

/// 三轴天仪，与蓝图一致。
const GYRO: Site = Site {
    controller: "base:gyro_forge_controller",
    core: [0, 67, -43],
    reach: 64,
    top: 105,
    energy: energy::gyro_forge,
    ready: |g| g.megabuild_remaining() == 0,
};

/// 平台面离炉心多低。
const FLOOR: f32 = -67.0;

pub fn run(path: &Path, rest: &str, compat: bool, tier: Tier, time: f32) -> Result<(), String> {
    let mut words = rest.split(',').skip(1).map(str::trim);
    let mut number = |or: u32| words.next().and_then(|w| w.parse().ok()).unwrap_or(or);
    let (seconds, rate) = (number(0), number(1).clamp(1, FPS));
    let mut stage = Stage::open(path, compat, tier, time, &GYRO)?;
    // 三道环从互相垂直开始转，等它们错开。
    for _ in 0..FPS * 24 {
        stage.step(&FrameInput::default());
    }
    let people = [
        (Vec3::new(4.5, FLOOR, 43.5), 0.3),
        (Vec3::new(-3.0, FLOOR, 38.0), 0.5),
        (Vec3::new(9.0, FLOOR, 30.0), -0.6),
    ];
    let whole = [Vec3::new(18., -46., 158.), Vec3::new(0., 6., 0.)];
    for [from, to] in [
        whole,
        [Vec3::new(-1., FLOOR + 1.7, 39.), Vec3::new(0., -10., 0.)],
        [Vec3::new(-6., 30., 74.), Vec3::new(0., -4., 0.)],
        [
            Vec3::new(-4., FLOOR + 3.5, 49.),
            Vec3::new(2., FLOOR + 1., 38.),
        ],
    ] {
        stage.look(from, to, Vec3::Y, &people)?;
    }
    for frame in 0..seconds * FPS {
        if frame.is_multiple_of(FPS / rate) {
            // 录像里镜头慢慢绕过去，每秒 1.5 度。
            let turn = Quat::from_rotation_y((frame as f32 / FPS as f32 * 1.5).to_radians());
            stage.look(turn * whole[0], whole[1], Vec3::Y, &people)?;
        }
        stage.step(&FrameInput::default());
    }
    Ok(())
}
