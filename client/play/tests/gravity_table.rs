//! 统一维度重力表（`mw_physics::GravityTable`）在客户端这一侧的回归测试：
//! - 改活动维度的重力，体素物理、车队与玩家用同一个 `g`；
//! - 换维度后活动维度的重力自动同步至各子系统。
//!
//! 沙子、掉落物在零重力和低重力下怎么动由服务端决定，见
//! `network/src/authority/state/gravity_tests.rs`。
mod kit;
use mw_physics::{GravityField, UniformGravity};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_world::{Chunk, ChunkPos};
use mw_worldgen::dimension::DimensionId;

fn assert_gravity(g: &VoxelGame, field: UniformGravity, accel: [f64; 3], player: f32) {
    assert_eq!(g.active_gravity(), field);
    assert_eq!(g.voxel_physics_gravity(), accel);
    assert!((g.player().cfg.gravity - player).abs() < 1e-6);
    assert_eq!(g.fleet_gravity_sample([0.0; 3], 0).unwrap().accel, accel);
}

#[test]
fn zero_gravity_reaches_every_client_subsystem_and_can_be_restored() {
    let mut g = kit::blank_remote(&Models::default());
    let main = DimensionId::main().as_str().to_owned();
    g.set_dimension_gravity(main.clone(), UniformGravity::zero());
    assert_gravity(&g, UniformGravity::zero(), [0.0, 0.0, 0.0], 0.0);

    g.set_dimension_gravity(main, UniformGravity::overworld());
    assert_eq!(g.voxel_physics_gravity(), [0.0, -20.0, 0.0]);
}

#[test]
fn low_gravity_dimension_shares_same_g_across_player_fleet_and_voxel_sim() {
    let mut g = kit::blank_remote(&Models::default());
    let low = UniformGravity::new(20.0, 0.25, [0.0, -1.0, 0.0]).unwrap();
    let expected = low.sample(DimensionId::main().as_str(), [0.0; 3], 0).accel;
    assert_eq!(expected, [0.0, -5.0, 0.0]);

    g.set_dimension_gravity(DimensionId::main().as_str(), low);
    assert_gravity(&g, low, expected, 5.0);

    // 检验玩家空中自由落体加速度同样匹配低重力 g = 5.0。
    g.apply_remote_spawn([8.0, 100.0, 8.0]);
    for x in -1..=1 {
        for y in 4..=7 {
            for z in -1..=1 {
                g.apply_remote_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    let dt = 1.0 / 60.0;
    g.frame(&FrameInput::default(), dt);
    assert!(g.remote_ready(), "落点区块应已装齐");
    let frames = 15;
    let expected_dv = -5.0 * (frames as f32 * dt);
    let vy0 = g.player().body.vel.y;
    for _ in 0..frames {
        g.frame(&FrameInput::default(), dt);
    }
    let player_dv = g.player().body.vel.y - vy0;
    assert!(
        (player_dv - expected_dv).abs() < 0.4,
        "玩家自由落体速度变化应匹配低重力 g=5.0：实得 {player_dv:.3}，期望 {expected_dv:.3}"
    );
}

#[test]
fn switching_dimensions_syncs_gravity_from_table() {
    let mut g = kit::blank_remote(&Models::default());
    let orbit = DimensionId::parse("base:orbit").unwrap();
    g.set_dimension_gravity(orbit.as_str(), UniformGravity::zero());
    assert_eq!(g.voxel_physics_gravity(), [0.0, -20.0, 0.0]);

    g.enter_remote_dimension(&orbit);
    assert_gravity(&g, UniformGravity::zero(), [0.0, 0.0, 0.0], 0.0);

    g.enter_remote_dimension(&DimensionId::main());
    assert_gravity(&g, UniformGravity::overworld(), [0.0, -20.0, 0.0], 20.0);
}
