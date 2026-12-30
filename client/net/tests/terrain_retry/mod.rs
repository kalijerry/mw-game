//! 进程内会话应保留静止玩家已经发出的区块需求。

mod reconnect;
mod unreadable;

use super::*;
use mw_net::{ChunkStats, PlayerPose};
use mw_network::authority::{create_world_with, NewWorldSpec, OWNER};
use mw_play::{pack_config_from_requirements, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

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

    wait_for_stats(&session, "下载任务入场", |stats| {
        stats.since_entry.is_some()
    });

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

#[test]
fn local_neighbor_requested_before_connect_is_delivered_after_spawn() {
    let rig = rig_with(&[NEIGHBOR]);
    let (source, wanted) = RemoteChunkSource::pair();
    source.try_generate(NEIGHBOR);
    let session = NetSession::connect_local(
        LocalConfig {
            service: rig.auth.clone(),
            ticket: TICKET,
            expected_packs: PackRequirements::empty(ENGINE_VERSION),
        },
        rig.blocks.clone(),
        source,
        wanted,
    );

    let mut spawned = false;
    wait(&session, "入场后交付预先请求的邻块", |event| match event {
        SessionEvent::Spawn { .. } => {
            spawned = true;
            false
        }
        SessionEvent::ChunkUpdated { pos, .. } if *pos == NEIGHBOR => {
            assert!(spawned, "邻块应在落点之后交付");
            true
        }
        _ => false,
    });
    let stats = session.chunk_stats();
    assert_eq!((stats.asked, stats.received), (1, 1));
}

#[test]
fn local_neighbor_temporarily_rejected_is_retried_without_movement() {
    let rig = rig_with(&[NEIGHBOR]);
    let session = join(&rig, TICKET);
    wait(&session, "落点", |event| {
        matches!(event, SessionEvent::Spawn { .. })
    });
    wait_for_stats(&session, "下载任务入场", |stats| {
        stats.since_entry.is_some()
    });

    let player = PlayerId(1);
    rig.grants.set_visible(player, NEIGHBOR, false).unwrap();
    session.chunk_source().try_generate(NEIGHBOR);
    let denied = wait_for_stats(&session, "邻块被拒绝", |stats| stats.rejected > 0);
    assert_eq!((denied.received, denied.unreadable), (0, 0));

    rig.grants.set_visible(player, NEIGHBOR, true).unwrap();
    wait(
        &session,
        "恢复授权后交付邻块",
        |event| matches!(event, SessionEvent::ChunkUpdated { pos, .. } if *pos == NEIGHBOR),
    );
    assert_eq!(session.chunk_stats().unreadable, 0);
}

fn wait_for_stats(
    session: &NetSession,
    what: &str,
    done: impl Fn(&ChunkStats) -> bool,
) -> ChunkStats {
    let start = Instant::now();
    loop {
        let stats = session.chunk_stats();
        if done(&stats) {
            return stats;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "没等到{what}：{stats:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn open_saved_world(dir: &Path, spec: &NewWorldSpec, cheats: bool) -> (NetSession, VoxelGame) {
    let [x, y, z] = create_world_with(dir, spec).unwrap().map(|v| v as Coord);
    let near = [-1, 0, 2].map(|dy| BlockPos::new(x, y + dy, z).chunk());
    let grants = AuthorityGrants::for_owner(&TICKET, "player", near.into()).unwrap();
    grants.set_owner_view([32, 6]);
    grants.set_host(OWNER, cheats);
    let service = AuthorityService::open(AuthorityConfig::from_saved(dir, grants)).unwrap();
    let requirements = service.requirements().clone();
    let (source, wanted) = RemoteChunkSource::pair();
    let game = VoxelGame::open_remote(
        &Models::default(),
        source.clone(),
        glam::Vec3::ZERO,
        StreamConfig {
            radius_h: 32,
            threads: 1,
            ..StreamConfig::default()
        },
        pack_config_from_requirements(&requirements).unwrap(),
    )
    .unwrap();
    let session = NetSession::connect_local(
        LocalConfig {
            service,
            ticket: TICKET,
            expected_packs: requirements,
        },
        game.registry_arc(),
        source,
        wanted,
    );
    (session, game)
}

fn report_pose(session: &NetSession, feet: [f64; 3]) {
    session.set_pose(Some(PlayerPose {
        feet,
        ..PlayerPose::default()
    }));
    wait(session, "服务端确认脚底", |event| {
        matches!(event, SessionEvent::Presence { own, settled, .. }
            if own.feet == feet && settled.0 > 0)
    });
}

fn cell(at: [f64; 3]) -> BlockPos {
    let [x, y, z] = at.map(|v| v.floor() as Coord);
    BlockPos::new(x, y, z)
}
