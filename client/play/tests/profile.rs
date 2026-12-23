mod kit;
use kit::cfg_single as cfg;
use mw_play::VoxelGame;
use mw_runtime::profile::WorldProfile;
use mw_scene::voxel::models::Models;

fn assert_profile(game: &VoxelGame, mut expected: WorldProfile) {
    expected.packs = mw_pack_host::profile_packs(game.pack_plan());
    assert_eq!(game.profile, expected);
}

#[test]
fn remote_uses_chunk_budget_without_creating_a_local_simulation_pool() {
    use mw_play::{PackConfig, ThreadBudget};
    use mw_world::{Chunk, ChunkPos, ChunkSource};
    use std::sync::Arc;

    struct Empty;
    impl ChunkSource for Empty {
        fn generate(&self, _: ChunkPos) -> Chunk {
            Chunk::default()
        }
    }

    let requested = ThreadBudget {
        sim: 8,
        chunks: 3,
        reserved: 2,
    };
    let game = VoxelGame::open_remote_with_budget(
        &Models::default(),
        Arc::new(Empty),
        glam::Vec3::ZERO,
        cfg(),
        PackConfig::default(),
        requested,
    )
    .unwrap();
    assert_profile(&game, WorldProfile::stable());
    assert_eq!(
        game.thread_budget(),
        ThreadBudget {
            sim: 1,
            ..requested
        }
    );
}
