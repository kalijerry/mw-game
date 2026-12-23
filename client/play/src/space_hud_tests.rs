//! `VoxelGame::space_hud_view` 回归测试：普通地表零触发、轨道大环与失重维度遥测齐全。

use crate::space_hud::SpaceHudMode;
use crate::spaces::RingSpinMode;
use crate::VoxelGame;
use mw_physics::UniformGravity;
use mw_stream::StreamConfig;

fn test_game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    VoxelGame::open(None, 42, cfg).unwrap()
}

#[test]
fn normal_overworld_produces_no_space_hud() {
    let game = test_game();
    assert!(game.space_hud_view().is_none());
}

#[test]
fn orbital_ring_and_zero_g_dimension_emit_space_hud() {
    let mut game = test_game();
    let (key, _) = game
        .spawn_habitat_test_ring(RingSpinMode::Forward { lap_seconds: 30.0 })
        .unwrap();
    game.return_to_ring_entrance(key).unwrap();
    let view = game.space_hud_view().expect("on orbital ring");
    assert_eq!(view.mode, SpaceHudMode::OrbitalRing);
    assert!(view.vacuum);
    assert!(view.ring_u.is_some());

    let mut space_game = test_game();
    let dim = space_game.active_dimension().as_str().to_owned();
    space_game.set_dimension_gravity(dim, UniformGravity::zero());
    let walk = space_game.space_hud_view().expect("in zero-g dimension");
    assert_eq!(walk.mode, SpaceHudMode::SpaceWalk);
    assert!(walk.zero_g);
    assert!(walk.vacuum);
}
