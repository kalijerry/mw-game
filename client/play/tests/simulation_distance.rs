//! 模拟距离设置：默认值、收敛范围与服务端上限。

#[allow(dead_code)]
mod common;
use common::cfg;
use glam::Vec3;
use mw_play::{PackConfig, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_world::{Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

/// 什么区块也不给的远端来源：这里只看设置项。
struct NoChunks;

impl ChunkSource for NoChunks {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

#[test]
fn simulation_distance_defaults_clamps_and_respects_remote_cap() {
    let mut c = cfg();
    c.radius_h = 12;
    let source = Arc::new(NoChunks);
    let mut g = VoxelGame::open_remote(
        &Models::default(),
        source,
        Vec3::ZERO,
        c,
        PackConfig::default(),
    )
    .unwrap();
    assert_eq!(g.simulation_distance(), 8);
    g.set_simulation_distance(20);
    assert_eq!(g.simulation_distance(), 12);
    g.set_simulation_distance(2);
    assert_eq!(g.simulation_distance(), 4);
    g.set_simulation_distance(10);
    g.set_remote_sim_cap(Some(5));
    assert_eq!(g.simulation_distance(), 5);
    g.set_remote_sim_cap(None);
    assert_eq!(g.simulation_distance(), 10);
    g.set_view_distance(3, 3);
    assert_eq!(g.simulation_distance(), 3);
}
