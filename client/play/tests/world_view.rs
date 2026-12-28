//! 纯底座联机局的只读查询随权威区块到达、替换、撤权而变化。
use mw_play::{unpack_light, LightLevels, PackConfig, VoxelGame};
use mw_player::CellVec;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, AIR, CHUNK_VOLUME};
use std::sync::Arc;

struct Empty;

impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

#[test]
fn remote_chunk_lifetime_is_visible_through_game_queries() {
    let mut game = VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Empty),
        glam::Vec3::ZERO,
        StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 1,
            ..StreamConfig::default()
        },
        PackConfig::sandbox_only(),
    )
    .unwrap();
    let at = BlockPos::new(-1, 0, -1);
    let cell = CellVec::new(at.x, at.y, at.z);
    let eye = glam::DVec3::new(-0.5, 0.25, -0.5);
    let water = game.registry().lookup("base:water").unwrap();
    let mut chunk = Chunk::default();
    chunk.set(at.local(), water);
    game.apply_remote_chunk(at.chunk(), chunk);
    assert!(game.has_blocks(at.chunk()));
    assert_eq!(game.liquid_top(cell.to_array()), Some(0.875));
    assert!(!game.head_in_lava(eye));
    let mut count = 0;
    assert!(game.each_cell(at.chunk(), |i, block, byte| {
        if i == at.local().index() {
            assert_eq!(block, water);
            let levels: LightLevels = unpack_light(byte);
            assert_eq!(
                levels,
                game.light_at(cell)
                    .unwrap_or(LightLevels { sky: 15, block: 0 })
            );
        } else {
            assert_eq!(block, AIR);
        }
        count += 1;
    }));
    assert_eq!(count, CHUNK_VOLUME);

    game.apply_remote_chunk(at.chunk(), Chunk::default());
    assert!(!game.has_blocks(at.chunk()));
    assert_eq!(game.liquid_top(cell.to_array()), None);
    assert_eq!(game.submerged_at(eye), None);
    assert!(game.each_cell(at.chunk(), |_, block, _| assert_eq!(block, AIR)));

    game.forget_remote_chunk(at.chunk());
    assert!(!game.each_cell(at.chunk(), |_, _, _| unreachable!()));
    assert_eq!(game.light_at(cell), None);
    assert_eq!(game.links(at), 0);
    assert!(game.lit_ground(cell, 0, 15).is_empty());
}
