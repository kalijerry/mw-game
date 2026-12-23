//! 两格长的床：人站在被面上，不是整格高。放置、拆除和睡觉在 `client/glue/tests/hosted/beds.rs`。

mod kit;
use kit::{cfg, pack_models};
use mw_play::{PackConfig, VoxelGame};
use mw_world::walk::walk_boxes;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, World};
use std::sync::Arc;

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

#[test]
fn both_halves_are_low_and_the_mattress_tops_match() {
    let game = VoxelGame::open_remote(
        &pack_models(),
        Arc::new(Empty),
        glam::Vec3::ZERO,
        cfg(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    let reg = game.registry();
    let pos = BlockPos::new(4, 4, 4);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    for name in mw_sandbox::bed::names() {
        world.set_block(pos, reg.lookup(&name).unwrap());
        let boxes = walk_boxes(&world, reg, pos).unwrap();
        // 床中间那一点只会踩到 9/16 高的被面。
        let top = boxes
            .iter()
            .filter(|b| b.min[0] <= 16 && b.max[0] >= 16 && b.min[2] <= 16 && b.max[2] >= 16)
            .map(|b| b.max[1])
            .max();
        assert_eq!(top, Some(mw_sandbox::bed::BED_HEIGHT), "{name}");
        assert!(boxes.iter().all(|b| b.max[1] < 32), "{name}");
    }
}
