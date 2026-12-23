//! 只收区块的联机客户端：地形由测试摆，不在本机跑规则。

use mw_play::{PackConfig, VoxelGame};
use mw_stream::StreamConfig;
use mw_world::{BlockId, Chunk, ChunkPos, ChunkSource, Coord};
use std::{ops::RangeInclusive, sync::Arc};

/// 区块只由测试装进来。
struct Sent;

impl ChunkSource for Sent {
    fn generate(&self, _: ChunkPos) -> Chunk {
        panic!("不能生成空气占位")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

pub fn client() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open_remote(
        &mw_scene::voxel::models::Models::default(),
        Arc::new(Sent),
        glam::Vec3::ZERO,
        cfg,
        PackConfig::default(),
    )
    .unwrap()
}

/// 把玩家放到 `feet`，装入 `side` 见方、`layers` 层的整块填充区块。
pub fn arrive(
    game: &mut VoxelGame,
    feet: [f64; 3],
    side: RangeInclusive<Coord>,
    layers: RangeInclusive<Coord>,
    fill: impl Fn(Coord) -> BlockId,
) {
    game.apply_remote_spawn(feet);
    for x in side.clone() {
        for y in layers.clone() {
            for z in side.clone() {
                game.apply_remote_chunk(ChunkPos::new(x, y, z), Chunk::filled(fill(y)));
            }
        }
    }
    assert!(game.remote_ready(), "脚下区块应已装好");
}
