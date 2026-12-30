//! 进程内直传时一次解码失败，不应丢失静止玩家的区块需求。

use super::*;
use mw_world::{BlockId, BlockRegistry};
use std::sync::atomic::{AtomicBool, Ordering};

const NEIGHBOR: ChunkPos = ChunkPos::new(1, 0, 0);
const MARKER: LocalPos = LocalPos { x: 4, y: 0, z: 4 };

struct FailDirtLookupOnce {
    blocks: Registry,
    failed: AtomicBool,
}

impl BlockRegistry for FailDirtLookupOnce {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        self.blocks.def(id)
    }

    fn lookup(&self, name: &str) -> Option<BlockId> {
        if name == "base:dirt" && !self.failed.swap(true, Ordering::Relaxed) {
            return None;
        }
        self.blocks.lookup(name)
    }

    fn len(&self) -> usize {
        self.blocks.len()
    }
}

#[test]
fn local_neighbor_is_retried_after_a_scene_decode_failure() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("world");
    let mut server_blocks = Registry::new();
    let stone = server_blocks
        .register(BlockDef::solid("base:stone", 1))
        .unwrap();
    let dirt = server_blocks
        .register(BlockDef::solid("base:dirt", 1))
        .unwrap();
    let mut store = DirStore::create(&dir, &server_blocks, WorldMeta::default()).unwrap();
    let mut floor = Chunk::default();
    floor.set(LocalPos::new(0, 0, 0), stone);
    store.put(HOME, &floor);
    let mut neighbor = Chunk::default();
    neighbor.set(MARKER, dirt);
    store.put(NEIGHBOR, &neighbor);
    store.flush().unwrap();
    drop(store);

    let mut grants = AuthorityGrants::new();
    for pos in [HOME, NEIGHBOR] {
        grants
            .grant(hash_ticket(&TICKET), PlayerId(1), 1, pos)
            .unwrap();
    }
    let service = AuthorityService::open(AuthorityConfig::new(dir, grants)).unwrap();

    // 石头沿用同一编号，只让邻块的泥土进入重映射路径。
    let mut client_blocks = Registry::new();
    client_blocks
        .register(BlockDef::solid("base:stone", 1))
        .unwrap();
    client_blocks
        .register(BlockDef::solid("base:sand", 1))
        .unwrap();
    let client_dirt = client_blocks
        .register(BlockDef::solid("base:dirt", 1))
        .unwrap();
    let blocks = Arc::new(FailDirtLookupOnce {
        blocks: client_blocks,
        failed: AtomicBool::new(false),
    });

    let (source, wanted) = RemoteChunkSource::pair();
    let session = NetSession::connect_local(
        LocalConfig {
            service,
            ticket: TICKET,
            expected_packs: PackRequirements::empty(ENGINE_VERSION),
        },
        blocks.clone(),
        source.clone(),
        wanted,
    );
    wait(&session, "落点", |event| {
        matches!(event, SessionEvent::Spawn { .. })
    });

    let start = Instant::now();
    while session.chunk_stats().since_entry.is_none() {
        assert!(start.elapsed() < Duration::from_secs(10), "下载任务未入场");
        std::thread::sleep(Duration::from_millis(5));
    }

    // 只请求这一次。既不移动玩家，也不靠下一帧重新报需求。
    source.try_generate(NEIGHBOR);
    wait(&session, "重试后交付邻块", |event| match event {
        SessionEvent::ChunkUpdated { pos, chunk, .. } if *pos == NEIGHBOR => {
            assert_eq!(chunk.get(MARKER), client_dirt);
            true
        }
        _ => false,
    });
    assert!(blocks.failed.load(Ordering::Relaxed));
    let stats = session.chunk_stats();
    assert_eq!((stats.asked, stats.failed, stats.received), (2, 1, 1));
}
