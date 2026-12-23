//! `set_block_checked` 的拒绝路径：坏目标和带状态的方块。成功写入见 hosted/mining_blocks。

use crate::game::VoxelGame;
use mw_player::CellVec;
use mw_world::{BlockPos, BlockRegistry, Chunk};

/// 区块由用例自己装，其余一律算没加载。
struct NoGen;

impl mw_world::ChunkSource for NoGen {
    fn generate(&self, _: mw_world::ChunkPos) -> Chunk {
        unreachable!("联机端不在本机生成区块")
    }
    fn try_generate(&self, _: mw_world::ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

/// 只装了 `at` 所在区块的一局。
fn loaded(at: CellVec) -> VoxelGame {
    let mut g = VoxelGame::open_remote(
        &Default::default(),
        std::sync::Arc::new(NoGen),
        glam::Vec3::ZERO,
        mw_stream::StreamConfig {
            threads: 1,
            radius_h: 1,
            radius_v: 1,
            ..Default::default()
        },
        crate::PackConfig::default(),
    )
    .unwrap();
    let pos = BlockPos::new(at.x, at.y, at.z);
    g.apply_remote_chunk(pos.chunk(), Chunk::default());
    assert!(g.block(pos).is_some());
    g
}

#[test]
fn rejects_bad_targets_with_a_reason() {
    let at = CellVec::new(2, 6, 3);
    let mut g = loaded(at);
    assert!(g
        .set_block_checked(at, "no_such_block")
        .unwrap_err()
        .contains("没有叫"));
    assert!(g
        .set_block_checked(CellVec::new(0, 100_000, 0), "stone")
        .unwrap_err()
        .contains("超出"));
    let far = CellVec::new(at.x + 10_000, at.y, at.z);
    assert!(g
        .set_block_checked(far, "stone")
        .unwrap_err()
        .contains("没有加载"));
}

#[test]
fn refuses_blocks_that_carry_player_state() {
    let at = CellVec::new(2, 6, 3);
    let mut g = loaded(at);
    let chest = "base:chest";
    assert!(g.registry().lookup(chest).is_some());
    assert!(g
        .set_block_checked(at, chest)
        .unwrap_err()
        .contains("内部状态"));
}
