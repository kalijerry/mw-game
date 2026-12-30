//! 成批网格派发与替换的回归覆盖。

use super::*;
use crate::StreamConfig;
use mw_world::{BlockDef, BlockId, Chunk, ChunkSource, FaceCullMesher, LocalPos, Registry};

struct Deferred;
impl ChunkSource for Deferred {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!()
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

#[test]
fn large_batch_dispatches_within_snapshot_budget_without_dropping_chunks() {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let cfg = StreamConfig {
        threads: 1,
        radius_h: 4,
        radius_v: 2,
        max_snapshots: 2,
        ..StreamConfig::default()
    };
    let mut s = ChunkStreamer::new(
        Arc::new(Deferred),
        Arc::new(reg),
        Arc::new(FaceCullMesher),
        cfg,
    );
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(1, 1, 1), BlockId(1));
    let positions: Vec<_> = (0..10).map(|x| ChunkPos::new(x, 0, 0)).collect();
    for &p in &positions {
        s.world_mut().insert_chunk(p, chunk.clone());
    }
    s.swap_together();
    s.open_batch();
    let mut batch = s.groups.open.take().expect("batch opened");
    let mut slices = 0usize;
    while batch.cursor < batch.chunks.len() {
        let cap = s.depth.batch(
            s.cfg.max_snapshots,
            s.cfg.threads,
            s.max_meshing(),
            s.meshing,
        );
        let before = batch.asked.len();
        s.send_batch(&mut batch);
        let added = batch.asked.len() - before;
        assert!(
            (1..=cap).contains(&added),
            "单帧派发量 {added} 超出上限 {cap}"
        );
        slices += 1;
    }
    assert!(slices >= 3, "10 个非空区块应分多帧派发，实际 {slices} 帧");
    assert_eq!(batch.asked.len(), positions.len());
    assert!(positions.iter().all(|p| batch.asked.contains_key(p)));
}

#[test]
fn an_ordinary_empty_chunk_removes_a_group_mesh_committed_in_the_same_frame() {
    let mut s = ChunkStreamer::new(
        Arc::new(Deferred),
        Arc::new(Registry::new()),
        Arc::new(FaceCullMesher),
        StreamConfig {
            threads: 1,
            ..StreamConfig::default()
        },
    );
    let pos = ChunkPos::new(0, 0, 0);
    s.world.insert_chunk(pos, Chunk::filled(BlockId(1)));
    s.swap_together();
    s.open_batch();
    let serial = 1;
    s.serial = serial;
    s.latest.insert(pos, serial);
    let batch = s.groups.open.as_mut().unwrap();
    batch.sent = true;
    batch.cursor = batch.chunks.len();
    batch.asked.insert(pos, serial);
    assert!(s.groups.answers(pos, serial));
    s.groups.keep(
        pos,
        serial,
        Some(ChunkMesh {
            revision: serial,
            ..ChunkMesh::default()
        }),
    );
    assert_eq!(s.groups.requested(&pos), Some(&serial));
    s.world.insert_chunk(pos, Chunk::default());

    let mut out = StreamUpdate::default();
    assert!(s.step_group(&mut out));
    assert_eq!(out.meshes.len(), 1);
    s.request_meshes(&mut out);
    assert!(out.meshes.is_empty());
    assert_eq!(out.removed, [[0, 0, 0]]);
    assert!(!s.live.contains(&pos));
}
