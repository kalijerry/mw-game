//! 客户端模拟距离的默认值与收敛。超距生物、掉落物冻结与强制加载见服务端
//! `wildlife/tests_sim.rs`、`state/sim_range_tests.rs` 和掉落域 `motion.rs` 的测试。

use mw_play::{PackConfig, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

/// 永远不给区块的来源：这里只看设置值。
struct Nothing;

impl ChunkSource for Nothing {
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

#[test]
fn simulation_distance_defaults_clamps_and_respects_remote_cap() {
    let cfg = StreamConfig {
        radius_h: 12,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let source = Arc::new(Nothing);
    let packs = PackConfig::default();
    let mut g =
        VoxelGame::open_remote(&Models::default(), source, Default::default(), cfg, packs).unwrap();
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
