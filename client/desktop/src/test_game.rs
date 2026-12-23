//! 测试用：不开服务、收不到区块的联机端，只用来取方块表、物品表和画面数据。

use mw_play::{PackConfig, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

struct NoChunks;

impl ChunkSource for NoChunks {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!("联机端不在本机生成区块")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

pub(crate) fn blank(models: &Models) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    let spawn = glam::Vec3::ZERO;
    VoxelGame::open_remote(
        models,
        Arc::new(NoChunks),
        spawn,
        cfg,
        PackConfig::default(),
    )
    .unwrap()
}
