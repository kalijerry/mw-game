use super::*;

#[test]
fn mining_time_reads_naturally() {
    assert_eq!(mining_line(0), "瞬间破坏");
    assert_eq!(mining_line(1500), "挖掘 1.5 秒");
    assert_eq!(mining_line(mw_world::UNBREAKABLE), "无法破坏");
}

/// 只借登记好的方块和物品表；区块由用例自己装。
#[cfg(feature = "factory")]
fn remote_game() -> VoxelGame {
    struct NoGen;
    impl mw_world::ChunkSource for NoGen {
        fn generate(&self, _: mw_world::ChunkPos) -> mw_world::Chunk {
            mw_world::Chunk::default()
        }
        fn try_generate(&self, _: mw_world::ChunkPos) -> Option<mw_world::Chunk> {
            None
        }
        fn deferred(&self) -> bool {
            true
        }
    }
    VoxelGame::open_remote(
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
    .unwrap()
}

#[cfg(feature = "factory")]
#[test]
fn look_info_does_not_panic_when_machine_module_is_disabled() {
    let mut g = remote_game();
    // 远程局本地没有机器模块在跑，和停用后走同一条分支。
    assert!(g
        .dim
        .simulation
        .revision(mw_mod_machine::MACHINE_ID)
        .is_none());
    let f = mw_player::cell_at(g.player().body.pos);
    let at = BlockPos::new(f.x, f.y, f.z);
    let mut chunk = mw_world::Chunk::default();
    chunk.set(at.local(), g.registry().lookup("base:stone").unwrap());
    g.apply_remote_chunk(at.chunk(), chunk);
    let hit = Hit {
        cell: f,
        normal: mw_player::CellVec::Y,
        distance: 1.0,
    };
    let info = g.look_info(Some(hit), true).unwrap();
    assert_eq!(info.lines[1], "base:stone · 来源 base");
    // 石头要镐：空手时提示缺工具，拿着镐则满足。
    let need = g
        .registry()
        .harvest(g.registry().lookup("base:stone").unwrap());
    let need = need.expect("石头有采集门槛");
    let tool = |tier| mw_world::MiningTool {
        kind: need.kind,
        tier,
        speed_pct: 100,
    };
    let bare = g.look_info_held(Some(hit), true, None).unwrap();
    assert!(bare.lines.iter().any(|l| l.contains("当前没拿工具")));
    let armed = g
        .look_info_held(Some(hit), true, Some(tool(need.min_tier)))
        .unwrap();
    assert!(armed.lines.iter().any(|l| l.contains("采集：已满足")));
}
