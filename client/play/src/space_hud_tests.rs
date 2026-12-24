//! `VoxelGame::space_hud_view` 回归测试：普通地表零触发、轨道大环与失重维度遥测齐全。

use crate::space_hud::SpaceHudMode;
use crate::VoxelGame;
use mw_physics::UniformGravity;
use mw_stream::StreamConfig;

/// 联机局里一个区块都不给：只用方块表、物品表和配方，不开世界。
struct NoChunks;

impl mw_world::ChunkSource for NoChunks {
    fn generate(&self, _: mw_world::ChunkPos) -> mw_world::Chunk {
        unreachable!("不要区块")
    }
    fn try_generate(&self, _: mw_world::ChunkPos) -> Option<mw_world::Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

fn test_game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    VoxelGame::open_remote(
        &Default::default(),
        std::sync::Arc::new(NoChunks),
        glam::Vec3::ZERO,
        cfg,
        Default::default(),
    )
    .unwrap()
}

#[test]
fn normal_overworld_produces_no_space_hud() {
    let game = test_game();
    assert!(game.space_hud_view().is_none());
}

/// 轨道大环那一半在本地服务上核对：`client/glue/tests/hosted/logistics/space_hud.rs`。
#[test]
fn a_zero_g_dimension_emits_space_hud() {
    let mut space_game = test_game();
    let dim = space_game.active_dimension().as_str().to_owned();
    space_game.set_dimension_gravity(dim, UniformGravity::zero());
    let walk = space_game.space_hud_view().expect("in zero-g dimension");
    assert_eq!(walk.mode, SpaceHudMode::SpaceWalk);
    assert!(walk.zero_g);
    assert!(walk.vacuum);
}
