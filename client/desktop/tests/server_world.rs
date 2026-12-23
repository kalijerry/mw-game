//! 独立服务端新建的世界要认得客户端登记的全部方块，并启用同样的玩法包；
//! 客户端加了新方块而服务端没跟上时，这里会列出缺了哪些。
#![cfg(all(feature = "factory", feature = "vault"))]

use mw_play::{PackConfig, VoxelGame};
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockRegistry, Chunk, ChunkPos, ChunkSource};
use std::collections::BTreeSet;
use std::sync::Arc;

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

#[test]
fn server_world_knows_every_block_a_client_does() {
    let root = tempfile::tempdir().unwrap();
    let server_dir = root.path().join("server");
    mw_network::authority::create_world(&server_dir, 7).unwrap();
    let client = VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Empty),
        glam::Vec3::ZERO,
        StreamConfig::default(),
        PackConfig::default(),
    )
    .unwrap();
    let server = mw_save::read_world_meta(&server_dir).unwrap();
    let known: BTreeSet<&str> = server.names.names().iter().map(String::as_str).collect();
    let reg = client.registry();
    let missing: Vec<_> = (0..reg.len())
        .filter_map(|i| reg.def(BlockId(u32::try_from(i).unwrap())))
        .map(|def| def.name.to_string())
        .filter(|name| !known.contains(name.as_str()))
        .collect();
    assert!(missing.is_empty(), "server world lacks {missing:?}");
    let active = mw_runtime::SavedPacks::decode_text(&server.records["packs.active"]).unwrap();
    assert_eq!(
        active.version_of("claims"),
        Some(mw_runtime::ENGINE_VERSION)
    );
    assert_eq!(
        active.version_of("waypoints"),
        Some(mw_runtime::ENGINE_VERSION)
    );
    assert_eq!(active.version_of("diet"), Some(mw_runtime::ENGINE_VERSION));
    let profile = mw_play::WorldProfile::decode(&server.records["profile"]).unwrap();
    assert!(profile.packs.contains("claims"));
    assert!(profile.packs.contains("waypoints"));
    assert!(profile.packs.contains("diet"));
}
