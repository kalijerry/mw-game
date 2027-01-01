//! 校验普通网格队列的分帧、优先顺序与区块替换。

use super::*;
use mw_world::{BlockId, FaceCullMesher, Registry};

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn stream() -> ChunkStreamer {
    ChunkStreamer::new(
        Arc::new(Empty),
        Arc::new(Registry::new()),
        Arc::new(FaceCullMesher),
        StreamConfig {
            threads: 1,
            ..StreamConfig::default()
        },
    )
}

fn queue(s: &mut ChunkStreamer, pos: ChunkPos, revision: u64, interactive: bool, bytes: usize) {
    s.world.insert_chunk(pos, Chunk::filled(BlockId(1)));
    s.latest.insert(pos, revision);
    let source = Arc::downgrade(&s.world.share_chunk(pos).unwrap().chunk);
    let mesh = ChunkMesh {
        revision,
        key: [pos.x, pos.y, pos.z],
        ..ChunkMesh::default()
    };
    s.queue_upload(pos, revision, interactive, source, Some(mesh));
    s.uploads.pending.get_mut(&pos).unwrap().bytes = bytes;
    s.uploads.bytes += bytes;
}

fn previous_order(queue: &UploadQueue, priority: motion::ViewPriority) -> Vec<ChunkPos> {
    let oldest = queue
        .oldest_due()
        .then(|| queue.pending.values().map(|entry| entry.revision).min())
        .flatten();
    let mut order: Vec<_> = queue.pending.keys().copied().collect();
    order.sort_unstable_by_key(|pos| {
        let entry = &queue.pending[pos];
        (
            Some(entry.revision) != oldest,
            !entry.interactive,
            priority.distance(*pos),
            entry.revision,
        )
    });
    order
}

#[test]
fn cached_upload_order_matches_previous_sort_during_flight_and_fairness() {
    let center = ChunkPos::new(-4_000_000_000, 3, 2_000_000_000);
    let mut order = Vec::new();
    for count in [0, 1, 2, MESHES_PER_FRAME, MAX_PENDING, 1] {
        let mut queue = UploadQueue::default();
        for i in 0..count {
            let n = Coord::try_from(i).unwrap();
            let pos = ChunkPos::new(
                center.x + n % 11 - 5,
                center.y + n / 11 % 3 - 1,
                center.z + n / 33 - 2,
            );
            queue.push(
                pos,
                u64::try_from(count - i).unwrap(),
                i % 7 == 0,
                Weak::new(),
                None,
            );
        }
        for lead in [[0; 3], [6, 0, 3], [-3, -2, -5]] {
            let priority = motion::ViewPriority::new(center, lead);
            for frame in [0, OLDEST_EVERY - 1] {
                queue.frames = frame;
                let expected = previous_order(&queue, priority);
                let capacity = order.capacity();
                let single = queue.prepare_order(priority, &mut order);
                assert!(
                    single
                        .into_iter()
                        .chain(order.drain(..).map(|(_, pos)| pos))
                        .eq(expected),
                    "候选数 {count}，前瞻 {lead:?}，轮次 {frame}"
                );
                if count <= capacity.max(1) {
                    assert_eq!(order.capacity(), capacity);
                }
            }
        }
    }
}

#[test]
fn caps_bursts_and_prefers_edits_then_distance_to_current_center() {
    let mut s = stream();
    let base = ChunkPos::new(-4_000_000_000, 3, 0);
    for i in 0..20 {
        let pos = base.offset([i, 0, 0]);
        queue(&mut s, pos, u64::try_from(i + 1).unwrap(), i == 0, 1);
    }
    s.center = base.offset([19, 0, 0]);
    assert_eq!(s.chunk_stage_at(base).stage, StreamChunkStage::WaitUpload);
    assert!(!s.draws(base) && !s.is_chunk_meshed(base));

    let mut out = StreamUpdate::default();
    s.send_uploads(&mut out, false);
    assert_eq!(out.meshes.len(), MESHES_PER_FRAME);
    assert_eq!(out.meshes[0].revision, 1);
    assert_eq!(out.meshes[1].revision, 20);
    assert!(s.draws(base) && s.is_chunk_meshed(base));
    assert_eq!(s.stats().waiting_to_upload, 4);
    assert!(s.uploads.full(MAX_PENDING - 4));
}

#[test]
fn group_charges_its_budget_and_oldest_oversized_mesh_gets_a_turn() {
    let mut s = stream();
    let near = ChunkPos::new(0, 0, 0);
    let far = ChunkPos::new(50, 0, 0);
    queue(&mut s, far, 1, false, BYTES_PER_FRAME + 1);
    queue(&mut s, near, 2, true, BYTES_PER_FRAME);
    let mut group = StreamUpdate::default();
    group.meshes.resize(MESHES_PER_FRAME, ChunkMesh::default());
    s.send_uploads(&mut group, true);
    assert_eq!(group.meshes.len(), MESHES_PER_FRAME);
    for _ in 1..OLDEST_EVERY - 1 {
        let mut out = StreamUpdate::default();
        s.send_uploads(&mut out, false);
        assert_eq!(out.meshes.len(), 1);
        assert_ne!(out.meshes[0].revision, 1);
        queue(&mut s, near, 3, true, BYTES_PER_FRAME);
    }
    assert!(s.uploads.oldest_due());
    let mut out = StreamUpdate::default();
    s.send_uploads(&mut out, false);
    assert_eq!(out.meshes.len(), 1);
    assert_eq!(out.meshes[0].revision, 1);
}

#[test]
fn a_replaced_or_revoked_chunk_cannot_emit_its_queued_mesh() {
    let mut s = stream();
    let replaced = ChunkPos::new(0, 0, 0);
    let revoked = ChunkPos::new(1, 0, 0);
    queue(&mut s, replaced, 1, false, 1);
    queue(&mut s, revoked, 2, false, 1);
    s.world_mut()
        .insert_chunk(replaced, Chunk::filled(BlockId(2)));
    s.revoke(revoked);

    let mut out = StreamUpdate::default();
    s.send_uploads(&mut out, false);
    assert!(out.meshes.is_empty());
    assert!(s.uploads.is_empty());
    assert!(s.wanting_mesh.contains(&replaced));
}
