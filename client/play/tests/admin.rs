//! 命令用的游戏操作：传送到远处后等区块到齐，卡在方块里就往上抬。
#[allow(dead_code)]
mod common;
use common::cfg;
use glam::Vec3;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use std::time::{Duration, Instant};

fn settle(g: &mut VoxelGame) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let settled = |g: &VoxelGame| g.player().body.on_ground && !g.teleporting();
    while Instant::now() < deadline && !settled(g) {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn teleport_far_away_waits_for_chunks_then_stands_on_the_ground() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let target = Vec3::new(400.5, 60.0, -300.5);
    g.teleport(target);
    assert!(g.teleporting());
    settle(&mut g);
    let p = g.player().body.pos;
    assert!(!g.teleporting(), "传送应当完成");
    assert!((p.x as f32 - target.x).abs() < 0.01 && (p.z as f32 - target.z).abs() < 0.01);
    assert!(
        p.y.is_finite() && g.player().body.on_ground,
        "站在地上：{p:?}"
    );
}
