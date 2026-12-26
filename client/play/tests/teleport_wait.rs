//! 传送到新位置后，头顶那格的区块没到之前玩家原地等着（原单机用例，#3351）。
use glam::{DVec3, Vec3};
use mw_play::{PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockRegistry, Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

struct Pending;
impl ChunkSource for Pending {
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

fn pending_game() -> VoxelGame {
    let cfg = StreamConfig {
        threads: 1,
        radius_h: 1,
        radius_v: 1,
        ..Default::default()
    };
    VoxelGame::open_remote(
        &Models::default(),
        Arc::new(Pending),
        Vec3::ZERO,
        cfg,
        PackConfig::default(),
    )
    .unwrap()
}

#[test]
fn teleport_waits_when_upper_head_cell_is_unloaded() {
    let mut g = pending_game();
    // 脚在下面区块的最高一格，头在上面的区块里。
    let target = [2.5, 15.0, 3.5];
    g.apply_remote_spawn(target);
    g.apply_remote_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    g.frame(&FrameInput::default(), 0.0);
    assert!(!g.remote_ready(), "头顶格未加载时不应提前结束传送");
    assert_eq!(g.player().body.pos, DVec3::from_array(target));
    g.apply_remote_chunk(ChunkPos::new(0, 1, 0), Chunk::default());
    assert!(g.remote_ready());
}

#[test]
fn clearing_a_scene_freezes_the_old_position_and_releases_meshes_before_spawn() {
    let mut g = pending_game();
    let high = [8.5, 1010.0, 8.5];
    let feet = ChunkPos::new(0, 63, 0);
    let beside = ChunkPos::new(1, 63, 0);
    let stone = g.registry().lookup("base:stone").unwrap();
    g.apply_remote_spawn(high);
    g.apply_remote_scene(feet, 1, Chunk::default(), []);
    g.apply_remote_scene(beside, 1, Chunk::filled(stone), []);
    assert!(g.remote_ready());
    let input = FrameInput::default();
    let key = [beside.x, beside.y, beside.z];
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !g.frame(&input, 0.0).meshes.iter().any(|m| m.key == key) {
        assert!(std::time::Instant::now() < deadline, "旧场景没有出网格");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    // 第一批只撤掉身旁的区块，玩家脚下尚在，不能继续移动，也不能等到新落点才撤网格。
    g.suspend_remote();
    g.reset_remote_life();
    g.revoke_remote_scene(beside);
    let frame = g.frame(&input, 0.1);
    assert!(!g.remote_ready());
    assert_eq!(g.player().body.pos, DVec3::from_array(high));
    assert!(frame.removed.contains(&key));
    assert!(g.block(feet.origin()).is_some());
    g.revoke_remote_scene(feet);
    assert!(!g.frame(&input, 0.1).removed.contains(&key));

    g.apply_remote_spawn([8.5, 66.0, 8.5]);
    assert!(!g.remote_ready());
    g.apply_remote_scene(ChunkPos::new(0, 4, 0), 1, Chunk::default(), []);
    assert!(g.remote_ready());
}
