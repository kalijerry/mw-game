//! 本目录各集成测试共用的小工具：取景配置、材质包与空白联机端。
//! 每个测试只用其中几项。
#![allow(dead_code)]

use mw_play::VoxelGame;
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_stream::StreamConfig;

/// 两格水平视距、两个线程。
pub fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

/// 一格水平视距、单线程。
pub fn cfg_single() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    }
}

/// 读默认材质包的方块模型。
pub fn pack_models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let blocks = mw_pack_index::blocks_json(std::path::Path::new(dir)).unwrap();
    let mut models = Models::from_pack(&templates, &blocks, &mw_play::conduit_group).unwrap();
    // 透不透明决定栅栏和玻璃板连不连，和正式客户端一样登记。
    models.add_finishes(&blocks).unwrap();
    models
}

/// 一个区块都收不到的来源。
struct NoChunks;

impl mw_world::ChunkSource for NoChunks {
    fn generate(&self, _: mw_world::ChunkPos) -> mw_world::Chunk {
        unreachable!("联机端不在本机生成区块")
    }
    fn try_generate(&self, _: mw_world::ChunkPos) -> Option<mw_world::Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

/// 不开服务、收不到区块的联机端：只用来取方块表、物品表和画面数据。
pub fn blank_remote(models: &Models) -> VoxelGame {
    let source = std::sync::Arc::new(NoChunks);
    let packs = mw_play::PackConfig::default();
    VoxelGame::open_remote(models, source, glam::Vec3::ZERO, cfg_single(), packs).unwrap()
}
