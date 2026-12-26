//! 批量卸载与逐块卸载的交还顺序、共享快照和留存邻区光照。

use std::collections::BTreeSet;

use crate::{BlockId, Chunk, ChunkPos, World, WorldEvent, CHUNK_VOLUME};

fn settled(positions: impl IntoIterator<Item = ChunkPos>) -> World {
    let mut world = World::new();
    for (id, pos) in (1..).zip(positions) {
        world.insert_chunk(pos, Chunk::filled(BlockId(id)));
        world.set_light_chunk(pos, Box::new([0xb3; CHUNK_VOLUME]));
        world.refresh_lit(pos, true);
    }
    world.take_light_dirty();
    world.take_dirty();
    world.drain_events();
    world
}

#[test]
fn batch_matches_single_removals_and_preserves_shared_contents() {
    let a = ChunkPos::new(-4, 2, 3);
    let b = a.offset([1, 0, 0]);
    let far = ChunkPos::new(4_000_000_000, -8, -3_000_000_000);
    let kept = far.offset([0, 0, 1]);
    let missing = a.offset([0, -1, 0]);
    let edit = a.origin().offset([3, 4, 5]);
    let prepare = || {
        let mut world = settled([a, b, far, kept, a.offset([0, 1, 0])]);
        world.set_block(edit, BlockId(9));
        world.set_block(far.origin(), BlockId(8));
        world.set_block(kept.origin(), BlockId(7));
        world
    };
    let mut single = prepare();
    let mut batch = prepare();
    let snapshot = World::from_shared(batch.share_around(a, 0));
    let positions = [missing, far, a, far, b, missing, a];
    let mut expected = Vec::new();
    for pos in positions {
        let modified = single.is_modified(pos);
        if let Some(chunk) = single.remove_chunk(pos) {
            expected.push((pos, chunk, modified));
        }
    }

    let mut removed = batch.remove_chunks(&positions);
    assert_eq!(removed, expected);
    let flags: Vec<_> = removed.iter().map(|(p, _, flag)| (*p, *flag)).collect();
    assert_eq!(flags, [(far, true), (a, true), (b, false)]);
    assert_eq!(batch.pending_events(), single.pending_events());
    assert_eq!(batch.chunks, single.chunks);
    assert_eq!(batch.modified, BTreeSet::from([kept]));
    assert_eq!(batch.dirty, single.dirty);
    assert_eq!(batch.light_dirty, single.light_dirty);
    assert_eq!(batch.light, single.light);
    assert_eq!(batch.light_rev, single.light_rev);
    assert_eq!(batch.lit, single.lit);
    for pos in [a, b, far] {
        assert!(!batch.is_loaded(pos));
        assert!(batch.light_chunk(pos).is_none());
        assert_eq!(batch.light_revision(pos), 0);
        assert!(!batch.light_settled(pos));
    }

    assert_eq!(removed[1].1.set(edit.local(), BlockId(6)), BlockId(9));
    assert_eq!(snapshot.block_or_air(edit), BlockId(9));
    assert_eq!(snapshot.light_chunk(a).unwrap()[0], 0xb3);
    assert_eq!(snapshot.lit_chunk(a).unwrap().get(edit.local()), BlockId(1));
}

#[test]
fn only_surviving_face_neighbors_lose_their_light_baseline() {
    let a = ChunkPos::new(-9, 1, -2);
    let b = a.offset([1, 0, 0]);
    let face = a.offset([0, 1, 0]);
    let edge = a.offset([-1, 1, 0]);
    let corner = a.offset([-1, -1, -1]);
    let missing = corner.offset([-1, 0, 0]);
    let mut world = settled(a.neighbors26().into_iter().chain([a]));
    let corner_edit = corner.origin().offset([2, 3, 4]);
    let old = world.block_or_air(corner_edit);
    world.set_block(corner_edit, BlockId(50));
    world.set_block(face.origin().offset([2, 3, 4]), BlockId(51));
    world.mark_mesh_dirty(edge);
    world.mark_mesh_dirty(b);
    let mut events = world.pending_events().to_vec();
    let revision = world.light_revision(face);

    assert!(world.remove_chunks(&[]).is_empty());
    assert!(world.remove_chunks(&[missing]).is_empty());
    assert!(world.light_settled(corner));
    assert!(world.light_settled(face));
    world.remove_chunks(&[b, missing, a, b]);
    events.extend([WorldEvent::ChunkUnloaded(b), WorldEvent::ChunkUnloaded(a)]);
    assert_eq!(world.drain_events(), events);
    assert_eq!(world.loaded_count(), 25);
    assert_eq!(world.dirty, BTreeSet::from([edge, face, corner]));
    assert_eq!(world.modified, BTreeSet::from([face, corner]));

    // 面邻块即使已有待算编辑也要丢弃基线。棱角处的编辑仍能增量算光。
    let mut dirty = BTreeSet::from([corner]);
    for pos in a.neighbors26().into_iter().filter(|&pos| pos != b) {
        let touches = pos.dist_sq(a) == 1 || pos.dist_sq(b) == 1;
        if touches {
            dirty.insert(pos);
        }
        assert_eq!(world.light_settled(pos), !touches, "{pos:?}");
    }
    assert_eq!(world.light_dirty, dirty);
    assert_eq!(world.light_revision(face), revision);
    assert_eq!(world.light_chunk(face).unwrap()[0], 0xb3);
    let baseline = world.lit_chunk(corner).unwrap();
    assert_eq!(baseline.get(corner_edit.local()), old);
    assert_eq!(world.block_or_air(corner_edit), BlockId(50));
}
