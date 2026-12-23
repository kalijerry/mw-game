//! 测试用的联机局：没有本地模拟，区块和容器内容由测试按服务端下发的样子装进来。

use crate::voxel_pack;
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, LocalPos};
use std::sync::Arc;

struct Pending;
impl ChunkSource for Pending {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!("区块由测试装入")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

/// 还没收到任何区块的局。
pub(crate) fn empty() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    VoxelGame::open_remote(
        &voxel_pack::models().0,
        Arc::new(Pending),
        glam::Vec3::ZERO,
        cfg,
        Default::default(),
    )
    .unwrap()
}

/// 人站在石头地面上（脚在 y=1），只装了原点区块。
pub(crate) fn standing() -> VoxelGame {
    let mut game = empty();
    let stone = game.registry().lookup("base:stone").unwrap();
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 0, z), stone);
        }
    }
    game.apply_remote_spawn([8.5, 1.0, 8.5]);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), floor);
    assert!(game.remote_ready());
    game
}

/// 在 `at` 放一个箱子，并装入服务端下发的空内容。
pub(crate) fn place_chest(game: &mut VoxelGame, at: BlockPos) {
    let chest = game.registry().lookup("base:chest").unwrap();
    game.set_block(at, chest).unwrap();
    // `chests` v4：版本、记录数、坐标、格数、容量字，每个空槽是长度为零的键。
    let mut data = record(4, at);
    data.extend(27u32.to_le_bytes());
    data.extend(0u32.to_le_bytes());
    data.extend([0; 27 * 2]);
    game.install_remote_chest(at, &data).unwrap();
}

/// 在 `at` 放一个熔炉，并装入服务端下发的空内容。
pub(crate) fn place_furnace(game: &mut VoxelGame, at: BlockPos) {
    let furnace = game.registry().lookup("base:furnace").unwrap();
    game.set_block(at, furnace).unwrap();
    // `furnaces` v2：版本、记录数、坐标、四个时钟、空配方名、四个空槽。
    let mut data = record(2, at);
    data.extend([0; 4 * 8 + 2 + 4 * 2]);
    game.install_remote_furnace(at, &data).unwrap();
}

/// 只有一条记录的容器编码开头。坐标是之字形变长写法，这里只支持单字节的小正数。
fn record(version: u8, at: BlockPos) -> Vec<u8> {
    let mut data = vec![version];
    data.extend(1u32.to_le_bytes());
    for v in [at.x, at.y, at.z] {
        assert!((0..64).contains(&v), "坐标超出单字节写法：{v}");
        data.push(u8::try_from(v * 2).unwrap());
    }
    data
}
